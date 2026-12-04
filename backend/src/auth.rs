use crate::models::{AppState, ErrorResponse};
use actix_web::{
    HttpRequest, HttpResponse, Responder,
    cookie::{Cookie, SameSite, time::Duration},
    web,
};
use chrono::{Duration as ChronoDuration, Utc};
use jsonwebtoken::{EncodingKey, Header, encode};
use log::error;
use oauth2::{AuthorizationCode, CsrfToken, Scope, TokenResponse};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct AuthRequest {
    code: String,
    #[allow(dead_code)]
    state: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String, // discord user id
    pub role: Option<String>,
    pub exp: usize,
}

#[derive(Deserialize)]
struct DiscordUser {
    id: String,
    username: String,
    avatar: Option<String>,
    global_name: Option<String>,
    #[allow(dead_code)]
    discriminator: String,
}

#[derive(Deserialize)]
struct UserMetadata {
    #[serde(default)]
    admin: bool,
    nickname: Option<String>,
    #[serde(rename = "linkedPlayers", default)]
    linked_players: Vec<String>,
    #[serde(rename = "linkedCrPlayers", default)]
    linked_cr_players: Vec<String>,
    #[serde(rename = "highestRole")]
    highest_role: Option<String>,
}

pub fn get_role_priority(role: &str) -> i32 {
    // LOST Manager (CoC) und lostcrmanager melden LEADER / COLEADER / ELDER,
    // der lostbsmanager dieselben Ränge als PRESIDENT / COPRESIDENT / SENIOR
    // (und NOTINCLUB statt NOTINCLAN). Ohne die Club-Namen fiel hier jeder
    // auf 0, der nur in Brawl Stars Anführer oder Vize ist.
    match role.to_uppercase().as_str() {
        "ADMIN" => 1000,
        "LEADER" | "PRESIDENT" => 100,
        "COLEADER" | "COPRESIDENT" => 80,
        "ELDER" | "SENIOR" => 50,
        "MEMBER" => 10,
        "NOTINCLAN" | "NOTINCLUB" | "NOTMEMBER" => 0,
        _ => 0,
    }
}

pub fn has_required_role(user_role: Option<&str>, required_role: &str) -> bool {
    let user_priority = user_role.map(get_role_priority).unwrap_or(0);
    let required_priority = get_role_priority(required_role);
    user_priority >= required_priority
}

pub async fn discord_login(data: web::Data<AppState>) -> impl Responder {
    let (auth_url, _csrf_token): (reqwest::Url, CsrfToken) = data
        .oauth_client
        .authorize_url(CsrfToken::new_random)
        .add_scope(Scope::new("identify".to_string()))
        .url();

    HttpResponse::Found()
        .append_header(("Location", auth_url.to_string()))
        .finish()
}

pub async fn discord_callback(
    data: web::Data<AppState>,
    query: web::Query<AuthRequest>,
) -> impl Responder {
    let code = AuthorizationCode::new(query.code.clone());
    let token: oauth2::basic::BasicTokenResponse = match data
        .oauth_client
        .exchange_code(code)
        .request_async(&data.client)
        .await
    {
        Ok(token) => token,
        Err(e) => {
            error!("Token exchange error: {:?}", e);
            return HttpResponse::BadRequest().json(ErrorResponse {
                error: "Failed to exchange token".into(),
            });
        }
    };

    let client = reqwest::Client::new();
    let user_info: DiscordUser = match client
        .get("https://discord.com/api/users/@me")
        .header(
            "Authorization",
            format!("Bearer {}", token.access_token().secret()),
        )
        .send()
        .await
    {
        Ok(res) => match res.json().await {
            Ok(user) => user,
            Err(e) => {
                error!("User info parse error: {:?}", e);
                return HttpResponse::InternalServerError().finish();
            }
        },
        Err(e) => {
            error!("User info fetch error: {:?}", e);
            return HttpResponse::InternalServerError().finish();
        }
    };

    // Fetch extra metadata from internal APIs
    let mut final_is_admin = false;
    let mut final_highest_role = "NOTINCLAN".to_string();
    // Ein Bot hat nicht oder unbrauchbar geantwortet (404 zählt nicht dazu:
    // das heißt "kennt den Nutzer nicht").
    let mut bot_ausfall = false;
    let mut final_nickname = None;
    let mut coc_linked = Vec::new();
    let mut cr_linked = Vec::new();
    let mut bs_linked = Vec::new();

    // 1. Fetch from CoC Upstream
    match client
        .get(format!(
            "{}/api/users/{}",
            data.upstream_coc_url, user_info.id
        ))
        .header("Authorization", format!("Bearer {}", data.coc_api_token))
        .send()
        .await
    {
        Ok(res) if res.status().is_success() => {
            if let Ok(m) = res.json::<UserMetadata>().await {
                final_is_admin = m.admin;
                final_highest_role = m.highest_role.unwrap_or_else(|| "NOTINCLAN".to_string());
                final_nickname = m.nickname;
                coc_linked = m.linked_players;
                cr_linked = m.linked_cr_players;
            } else {
                error!("CoC metadata parse error");
                bot_ausfall = true;
            }
        }
        Ok(res) if res.status() == 404 => {
            // Not in CoC clan, handled by default values
        }
        Ok(res) => {
            error!("CoC metadata fetch failed: {}", res.status());
            bot_ausfall = true;
        }
        Err(e) => {
            error!("CoC metadata request error: {:?}", e);
            bot_ausfall = true;
        }
    }

    // 2. Fetch from CR Upstream
    match client
        .get(format!(
            "{}/api/users/{}",
            data.upstream_cr_url, user_info.id
        ))
        .header("Authorization", format!("Bearer {}", data.cr_api_token))
        .send()
        .await
    {
        Ok(res) if res.status().is_success() => {
            if let Ok(m) = res.json::<UserMetadata>().await {
                if m.admin {
                    final_is_admin = true;
                }

                let cr_role = m.highest_role.unwrap_or_else(|| "NOTINCLAN".to_string());
                if get_role_priority(&cr_role) > get_role_priority(&final_highest_role) {
                    final_highest_role = cr_role;
                }

                if final_nickname.is_none() {
                    final_nickname = m.nickname;
                }

                // In the CR bot, "linkedPlayers" and "linkedCrPlayers" are both CR accounts
                for tag in m.linked_players {
                    if !cr_linked.contains(&tag) {
                        cr_linked.push(tag);
                    }
                }
                for tag in m.linked_cr_players {
                    if !cr_linked.contains(&tag) {
                        cr_linked.push(tag);
                    }
                }
            } else {
                error!("CR metadata parse error");
                bot_ausfall = true;
            }
        }
        Ok(res) if res.status() == 404 => {
            // Not in CR clan
        }
        Ok(res) => {
            error!("CR metadata fetch failed: {}", res.status());
            bot_ausfall = true;
        }
        Err(e) => {
            error!("CR metadata request error: {:?}", e);
            bot_ausfall = true;
        }
    }

    // 3. Fetch from BS Upstream (nur wenn der Bot konfiguriert ist)
    if let (Some(bs_url), Some(bs_token)) = (&data.upstream_bs_url, &data.bs_api_token) {
        match client
            .get(format!("{}/api/users/{}", bs_url, user_info.id))
            .header("Authorization", format!("Bearer {}", bs_token))
            .send()
            .await
        {
            Ok(res) if res.status().is_success() => {
                if let Ok(m) = res.json::<UserMetadata>().await {
                    if m.admin {
                        final_is_admin = true;
                    }

                    let bs_role = m.highest_role.unwrap_or_else(|| "NOTINCLAN".to_string());
                    if get_role_priority(&bs_role) > get_role_priority(&final_highest_role) {
                        final_highest_role = bs_role;
                    }

                    if final_nickname.is_none() {
                        final_nickname = m.nickname;
                    }

                    // Der BS-Bot kennt nur "linkedPlayers", und das sind BS-Konten.
                    for tag in m.linked_players {
                        if !bs_linked.contains(&tag) {
                            bs_linked.push(tag);
                        }
                    }
                } else {
                    error!("BS metadata parse error");
                    bot_ausfall = true;
                }
            }
            Ok(res) if res.status() == 404 => {
                // Not in BS club
            }
            Ok(res) => {
                error!("BS metadata fetch failed: {}", res.status());
                bot_ausfall = true;
            }
            Err(e) => {
                error!("BS metadata request error: {:?}", e);
                bot_ausfall = true;
            }
        }
    }

    // Bot-Ausfall: den bisherigen Rang nicht mit NOTINCLAN überschreiben.
    if bot_ausfall {
        let alter_stand = match sqlx::query_as::<_, (Option<String>, bool)>(
            "SELECT highest_role, is_admin FROM users WHERE discord_id = $1",
        )
        .bind(&user_info.id)
        .fetch_optional(&data.db_pool)
        .await
        {
            Ok(stand) => stand,
            Err(e) => {
                error!("Database error reading previous role: {:?}", e);
                None
            }
        };
        (final_highest_role, final_is_admin) =
            rang_bei_bot_ausfall(final_highest_role, final_is_admin, bot_ausfall, alter_stand);
    }

    // Elevation: if user is admin, guarantee they have ADMIN role in token
    if final_is_admin {
        final_highest_role = "ADMIN".to_string();
    }

    let linked_players_json =
        serde_json::to_string(&coc_linked).unwrap_or_else(|_| "[]".to_string());
    let linked_cr_players_json =
        serde_json::to_string(&cr_linked).unwrap_or_else(|_| "[]".to_string());
    let linked_bs_players_json =
        serde_json::to_string(&bs_linked).unwrap_or_else(|_| "[]".to_string());

    // Construct avatar URL
    let avatar_url = match &user_info.avatar {
        Some(hash) => format!(
            "https://cdn.discordapp.com/avatars/{}/{}.png",
            user_info.id, hash
        ),
        None => {
            let index = (user_info.id.parse::<u64>().unwrap_or(0) >> 22) % 6;
            format!("https://cdn.discordapp.com/embed/avatars/{}.png", index)
        }
    };

    // Save user to DB
    let db_res = sqlx::query(
        "INSERT INTO users (discord_id, username, global_name, nickname, avatar, highest_role, is_admin, linked_players, linked_cr_players, linked_bs_players, updated_at) 
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         ON CONFLICT(discord_id) DO UPDATE SET
            username = EXCLUDED.username,
            global_name = EXCLUDED.global_name,
            nickname = EXCLUDED.nickname,
            avatar = EXCLUDED.avatar,
            highest_role = EXCLUDED.highest_role,
            is_admin = EXCLUDED.is_admin,
            linked_players = EXCLUDED.linked_players,
            linked_cr_players = EXCLUDED.linked_cr_players,
            linked_bs_players = EXCLUDED.linked_bs_players,
            updated_at = EXCLUDED.updated_at",
    )
    .bind(&user_info.id)
    .bind(&user_info.username)
    .bind(&user_info.global_name)
    .bind(&final_nickname)
    .bind(&avatar_url)
    .bind(&final_highest_role)
    .bind(final_is_admin)
    .bind(&linked_players_json)
    .bind(&linked_cr_players_json)
    .bind(&linked_bs_players_json)
    .bind(Utc::now().timestamp())
    .execute(&data.db_pool)
    .await;

    if let Err(e) = db_res {
        error!("Database error saving user: {:?}", e);
    }

    // Create JWT
    let expiration = Utc::now()
        .checked_add_signed(ChronoDuration::days(7))
        .expect("valid timestamp")
        .timestamp();

    let claims = Claims {
        sub: user_info.id.clone(),
        role: Some(final_highest_role.clone()),
        exp: expiration as usize,
    };

    // Seit jsonwebtoken 12 lehnt from_secret ein leeres Geheimnis ab (Result).
    let token_str = match EncodingKey::from_secret(data.jwt_secret.as_bytes())
        .and_then(|key| encode(&Header::default(), &claims, &key))
    {
        Ok(t) => t,
        Err(_) => return HttpResponse::InternalServerError().finish(),
    };

    // secure hängt an der Adresse der Website: in Produktion läuft sie über
    // HTTPS, lokal nicht — ein fest gesetztes secure würde die Anmeldung in der
    // Entwicklung unmöglich machen, ein fest ausgeschaltetes den Keks im Betrieb
    // auch über HTTP preisgeben. SameSite=Lax hält ihn aus Anfragen fremder
    // Seiten heraus, lässt aber den gewöhnlichen Klick von außen auf die Seite
    // (etwa aus Discord heraus) angemeldet — Strict würde dort abmelden.
    let ueber_https = data.frontend_url.starts_with("https://");
    let cookie = Cookie::build("auth_token", token_str)
        .path("/")
        .secure(ueber_https)
        .http_only(true)
        .same_site(SameSite::Lax)
        .max_age(Duration::days(7))
        .finish();

    HttpResponse::Found()
        .append_header(("Location", data.frontend_url.clone()))
        .cookie(cookie)
        .finish()
}

/// Rang und Admin-Marke, die bei der Anmeldung gespeichert werden.
///
/// Hat ein Bot nicht geantwortet (Fehler, kein 404 — etwa mitten in seinem
/// Neustart), fehlt sein Anteil am Rang. Früher wurde dann NOTINCLAN
/// gespeichert und blieb bis zur nächsten Anmeldung stehen. Jetzt gilt in dem
/// Fall der bisherige Stand aus `users` weiter, soweit er höher ist; was die
/// erreichbaren Bots melden, zählt trotzdem. Antworten alle Bots, zählt allein
/// ihre Antwort — auch eine Herabstufung.
fn rang_bei_bot_ausfall(
    neue_rolle: String,
    neu_admin: bool,
    bot_ausfall: bool,
    alter_stand: Option<(Option<String>, bool)>,
) -> (String, bool) {
    if !bot_ausfall {
        return (neue_rolle, neu_admin);
    }
    let Some((alte_rolle, alt_admin)) = alter_stand else {
        return (neue_rolle, neu_admin);
    };
    let rolle = match alte_rolle {
        Some(alt) if get_role_priority(&alt) > get_role_priority(&neue_rolle) => alt,
        _ => neue_rolle,
    };
    (rolle, neu_admin || alt_admin)
}

#[cfg(test)]
mod bot_ausfall_tests {
    use super::rang_bei_bot_ausfall;

    fn alt(rolle: &str, admin: bool) -> Option<(Option<String>, bool)> {
        Some((Some(rolle.to_string()), admin))
    }

    #[test]
    fn ohne_ausfall_zaehlt_nur_die_antwort_der_bots() {
        // Auch eine Herabstufung: der alte Stand darf sie nicht aufhalten.
        assert_eq!(
            rang_bei_bot_ausfall("NOTINCLAN".into(), false, false, alt("COLEADER", true)),
            ("NOTINCLAN".to_string(), false)
        );
    }

    #[test]
    fn ausfall_behaelt_den_alten_rang() {
        assert_eq!(
            rang_bei_bot_ausfall("NOTINCLAN".into(), false, true, alt("COLEADER", false)),
            ("COLEADER".to_string(), false)
        );
    }

    #[test]
    fn ausfall_behaelt_die_admin_marke() {
        assert_eq!(
            rang_bei_bot_ausfall("NOTINCLAN".into(), false, true, alt("ADMIN", true)),
            ("ADMIN".to_string(), true)
        );
    }

    #[test]
    fn ausfall_eines_bots_laesst_hoeheren_rang_der_anderen_gelten() {
        // CoC-Bot weg, der CR-Bot meldet inzwischen Vize: das Höhere zählt.
        assert_eq!(
            rang_bei_bot_ausfall("COLEADER".into(), false, true, alt("MEMBER", false)),
            ("COLEADER".to_string(), false)
        );
        // Umgekehrt: CR meldet Mitglied, der Vize-Rang kam vom fehlenden CoC-Bot.
        assert_eq!(
            rang_bei_bot_ausfall("MEMBER".into(), false, true, alt("COLEADER", false)),
            ("COLEADER".to_string(), false)
        );
    }

    #[test]
    fn ausfall_bei_erster_anmeldung_bleibt_beim_gemeldeten() {
        assert_eq!(
            rang_bei_bot_ausfall("NOTINCLAN".into(), false, true, None),
            ("NOTINCLAN".to_string(), false)
        );
        // Zeile vorhanden, Rang aber nie gesetzt.
        assert_eq!(
            rang_bei_bot_ausfall("MEMBER".into(), false, true, Some((None, false))),
            ("MEMBER".to_string(), false)
        );
    }
}

pub async fn get_me(data: web::Data<AppState>, user: AuthenticatedUser) -> impl Responder {
    let user_db = sqlx::query_as::<_, (String, String, Option<String>, Option<String>, Option<String>, Option<String>, bool, String, String, String)>(
        "SELECT discord_id, username, global_name, nickname, avatar, highest_role, is_admin, COALESCE(linked_players, '[]'), COALESCE(linked_cr_players, '[]'), COALESCE(linked_bs_players, '[]') FROM users WHERE discord_id = $1",
    )
    .bind(&user.claims.sub)
    .fetch_one(&data.db_pool)
    .await;

    match user_db {
        Ok(u) => {
            let linked_players: Vec<String> = serde_json::from_str(&u.7).unwrap_or_default();
            let linked_cr_players: Vec<String> = serde_json::from_str(&u.8).unwrap_or_default();
            let linked_bs_players: Vec<String> = serde_json::from_str(&u.9).unwrap_or_default();
            HttpResponse::Ok().json(serde_json::json!({
                "discord_id": u.0,
                "username": u.1,
                "global_name": u.2,
                "nickname": u.3,
                "avatar": u.4,
                "highest_role": u.5,
                "is_admin": u.6,
                "linked_players": linked_players,
                "linked_cr_players": linked_cr_players,
                "linked_bs_players": linked_bs_players,
            }))
        }
        Err(_) => HttpResponse::NotFound().finish(),
    }
}

pub async fn logout(data: web::Data<AppState>) -> impl Responder {
    // Zum Löschen müssen Pfad, secure und SameSite mit dem gesetzten Keks
    // übereinstimmen — sonst legt der Browser einen zweiten daneben und der
    // alte bleibt gültig.
    let ueber_https = data.frontend_url.starts_with("https://");
    let cookie = Cookie::build("auth_token", "")
        .path("/")
        .secure(ueber_https)
        .http_only(true)
        .same_site(SameSite::Lax)
        .max_age(Duration::seconds(0))
        .finish();

    HttpResponse::Ok().cookie(cookie).finish()
}

use actix_web::FromRequest;
use futures_util::future::LocalBoxFuture;
use std::future::ready;

pub struct AuthenticatedUser {
    pub claims: Claims,
    /// Website-Admin laut Datenbank, bei jeder Anfrage frisch gelesen — nicht
    /// aus dem Token, das bis zu seinem Ablauf einen alten Stand trüge.
    pub is_admin: bool,
    pub linked_players: Vec<String>,
    pub linked_cr_players: Vec<String>,
    pub linked_bs_players: Vec<String>,
}

impl FromRequest for AuthenticatedUser {
    type Error = actix_web::Error;
    type Future = LocalBoxFuture<'static, Result<Self, Self::Error>>;

    fn from_request(req: &HttpRequest, _payload: &mut actix_web::dev::Payload) -> Self::Future {
        let data = req
            .app_data::<web::Data<AppState>>()
            .expect("AppState not found")
            .clone();

        let token = match req.cookie("auth_token") {
            Some(c) => c.value().to_string(),
            None => {
                return Box::pin(ready(Err(actix_web::error::ErrorUnauthorized(
                    "No auth token",
                ))));
            }
        };

        Box::pin(async move {
            let validation = jsonwebtoken::Validation::default();

            match jsonwebtoken::DecodingKey::from_secret(data.jwt_secret.as_bytes())
                .and_then(|key| jsonwebtoken::decode::<Claims>(&token, &key, &validation))
            {
                Ok(c) => {
                    let user_id = c.claims.sub.clone();
                    // Fetch linked players and state from DB to ensure real-time permissions
                    let user_db = sqlx::query_as::<_, (String, String, String, Option<String>, bool)>(
                        "SELECT COALESCE(linked_players, '[]'), COALESCE(linked_cr_players, '[]'), COALESCE(linked_bs_players, '[]'), highest_role, is_admin FROM users WHERE discord_id = $1",
                    )
                    .bind(&user_id)
                    .fetch_one(&data.db_pool)
                    .await;

                    let (linked_players, linked_cr_players, linked_bs_players, db_role, is_admin) =
                        match user_db {
                            Ok((lp_json, cr_json, bs_json, role, admin)) => (
                                serde_json::from_str(&lp_json).unwrap_or_default(),
                                serde_json::from_str(&cr_json).unwrap_or_default(),
                                serde_json::from_str(&bs_json).unwrap_or_default(),
                                role,
                                admin,
                            ),
                            Err(_) => (vec![], vec![], vec![], None, false),
                        };

                    let mut claims = c.claims;
                    if is_admin {
                        claims.role = Some("ADMIN".to_string());
                    } else if db_role.is_some() {
                        claims.role = db_role;
                    }

                    Ok(AuthenticatedUser {
                        claims,
                        is_admin,
                        linked_players,
                        linked_cr_players,
                        linked_bs_players,
                    })
                }
                Err(_) => Err(actix_web::error::ErrorUnauthorized("Invalid token")),
            }
        })
    }
}

pub struct OptionalAuthenticatedUser {
    pub user: Option<AuthenticatedUser>,
}

impl FromRequest for OptionalAuthenticatedUser {
    type Error = actix_web::Error;
    type Future = LocalBoxFuture<'static, Result<Self, Self::Error>>;

    fn from_request(req: &HttpRequest, _payload: &mut actix_web::dev::Payload) -> Self::Future {
        let data = req
            .app_data::<web::Data<AppState>>()
            .expect("AppState not found")
            .clone();

        let token = match req.cookie("auth_token") {
            Some(c) => c.value().to_string(),
            None => return Box::pin(ready(Ok(OptionalAuthenticatedUser { user: None }))),
        };

        Box::pin(async move {
            let validation = jsonwebtoken::Validation::default();

            match jsonwebtoken::DecodingKey::from_secret(data.jwt_secret.as_bytes())
                .and_then(|key| jsonwebtoken::decode::<Claims>(&token, &key, &validation))
            {
                Ok(c) => {
                    let user_id = c.claims.sub.clone();
                    // Fetch linked players and state from DB to ensure real-time permissions
                    let user_db = sqlx::query_as::<_, (String, String, String, Option<String>, bool)>(
                        "SELECT COALESCE(linked_players, '[]'), COALESCE(linked_cr_players, '[]'), COALESCE(linked_bs_players, '[]'), highest_role, is_admin FROM users WHERE discord_id = $1",
                    )
                    .bind(&user_id)
                    .fetch_one(&data.db_pool)
                    .await;

                    let (linked_players, linked_cr_players, linked_bs_players, db_role, is_admin) =
                        match user_db {
                            Ok((lp_json, cr_json, bs_json, role, admin)) => (
                                serde_json::from_str(&lp_json).unwrap_or_default(),
                                serde_json::from_str(&cr_json).unwrap_or_default(),
                                serde_json::from_str(&bs_json).unwrap_or_default(),
                                role,
                                admin,
                            ),
                            Err(_) => (vec![], vec![], vec![], None, false),
                        };

                    let mut claims = c.claims;
                    if is_admin {
                        claims.role = Some("ADMIN".to_string());
                    } else if db_role.is_some() {
                        claims.role = db_role;
                    }

                    Ok(OptionalAuthenticatedUser {
                        user: Some(AuthenticatedUser {
                            claims,
                            is_admin,
                            linked_players,
                            linked_cr_players,
                            linked_bs_players,
                        }),
                    })
                }
                Err(_) => Ok(OptionalAuthenticatedUser { user: None }),
            }
        })
    }
}

#[cfg(test)]
mod jwt_tests {
    // Dieselben Aufrufe wie beim Anmelden (encode) und in den Extraktoren (decode).
    // Sie sichern Wechsel der jsonwebtoken-Hauptversion ab: ausgegebene Kekse
    // müssen danach weiter gelten, falsche weiter scheitern.
    use super::Claims;
    use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};

    const GEHEIM: &[u8] = b"probe-geheimnis";

    fn pruefen(token: &str, geheim: &[u8]) -> Option<Claims> {
        DecodingKey::from_secret(geheim)
            .and_then(|key| decode::<Claims>(token, &key, &Validation::default()))
            .ok()
            .map(|d| d.claims)
    }

    fn ausstellen(exp: i64) -> String {
        let c = Claims { sub: "123".into(), role: Some("ADMIN".into()), exp: exp as usize };
        encode(&Header::default(), &c, &EncodingKey::from_secret(GEHEIM).unwrap()).unwrap()
    }

    #[test]
    fn leeres_geheimnis_wird_abgelehnt() {
        // Mit leerem Geheimnis könnte jeder Kekse signieren; seit jsonwebtoken 12
        // scheitert schon der Schlüssel, main.rs bricht deshalb beim Start ab.
        assert!(EncodingKey::from_secret(b"").is_err());
        let t = ausstellen(chrono::Utc::now().timestamp() + 3600);
        assert!(pruefen(&t, b"").is_none());
    }

    #[test]
    fn ausgestellter_keks_gilt() {
        let t = ausstellen(chrono::Utc::now().timestamp() + 3600);
        let c = pruefen(&t, GEHEIM).expect("frischer Keks muss gelten");
        assert_eq!(c.sub, "123");
        assert_eq!(c.role.as_deref(), Some("ADMIN"));
    }

    #[test]
    fn von_hand_signierter_keks_gilt() {
        // HS256 per HMAC unabhängig von der Bibliothek gebaut (exp 2100-01-01):
        // so sieht ein Keks aus, den eine frühere Fassung ausgestellt hat.
        let t = "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjMiLCJyb2xlIjoiQURNSU4iLCJleHAiOjQxMDI0NDQ4MDB9.9Vj7oY-4UXujSmKqix0R2zeIHoAO3vG-wz6YSO7ogxY";
        assert_eq!(pruefen(t, GEHEIM).expect("muss gelten").sub, "123");
    }

    #[test]
    fn abgelaufener_keks_scheitert() {
        let t = ausstellen(chrono::Utc::now().timestamp() - 3600);
        assert!(pruefen(&t, GEHEIM).is_none());
    }

    #[test]
    fn falsches_geheimnis_scheitert() {
        let t = ausstellen(chrono::Utc::now().timestamp() + 3600);
        assert!(pruefen(&t, b"anderes-geheimnis").is_none());
    }

    #[test]
    fn veraenderter_inhalt_scheitert() {
        let t = ausstellen(chrono::Utc::now().timestamp() + 3600);
        let teile: Vec<&str> = t.split('.').collect();
        // Rolle auf ADMIN gesetzt, Signatur der alten Fassung behalten.
        let falsch = "eyJzdWIiOiI5OTkiLCJyb2xlIjoiQURNSU4iLCJleHAiOjQxMDI0NDQ4MDB9";
        assert!(pruefen(&format!("{}.{}.{}", teile[0], falsch, teile[2]), GEHEIM).is_none());
    }

    #[test]
    fn alg_none_scheitert() {
        // {"alg":"none","typ":"JWT"} ohne Signatur
        let t = "eyJhbGciOiJub25lIiwidHlwIjoiSldUIn0.eyJzdWIiOiIxMjMiLCJyb2xlIjoiQURNSU4iLCJleHAiOjQxMDI0NDQ4MDB9.";
        assert!(pruefen(t, GEHEIM).is_none());
    }
}

#[cfg(test)]
mod rollen_tests {
    use super::{get_role_priority, has_required_role};

    #[test]
    fn club_raenge_zaehlen_wie_clan_raenge() {
        // So meldet sie der lostbsmanager (Player.RoleType).
        assert_eq!(get_role_priority("PRESIDENT"), get_role_priority("LEADER"));
        assert_eq!(get_role_priority("COPRESIDENT"), get_role_priority("COLEADER"));
        assert_eq!(get_role_priority("SENIOR"), get_role_priority("ELDER"));
        assert_eq!(get_role_priority("PRESIDENT"), 100);
        assert_eq!(get_role_priority("COPRESIDENT"), 80);
        assert_eq!(get_role_priority("SENIOR"), 50);
    }

    #[test]
    fn club_vize_besteht_die_vize_pruefung() {
        assert!(has_required_role(Some("PRESIDENT"), "COLEADER"));
        assert!(has_required_role(Some("COPRESIDENT"), "COLEADER"));
        assert!(!has_required_role(Some("SENIOR"), "COLEADER"));
        assert!(!has_required_role(Some("MEMBER"), "COLEADER"));
    }

    #[test]
    fn nicht_im_club_und_unbekanntes_bleiben_null() {
        assert_eq!(get_role_priority("NOTINCLUB"), 0);
        assert_eq!(get_role_priority("NOTINCLAN"), 0);
        assert_eq!(get_role_priority("irgendwas"), 0);
        assert!(!has_required_role(Some("NOTINCLUB"), "MEMBER"));
        assert!(!has_required_role(None, "MEMBER"));
    }

    #[test]
    fn gross_und_kleinschreibung_egal() {
        assert_eq!(get_role_priority("copresident"), 80);
    }
}
