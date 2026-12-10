use crate::models::{AppState, ErrorResponse};
use actix_web::{
    HttpRequest, HttpResponse, Responder,
    cookie::{Cookie, SameSite, time::Duration},
    web,
};
use chrono::{Duration as ChronoDuration, Utc};
use jsonwebtoken::{EncodingKey, Header, encode};
use log::{error, warn};
use oauth2::{AuthorizationCode, CsrfToken, Scope, TokenResponse};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct AuthRequest {
    code: String,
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

// Der OAuth-state gegen Login-CSRF: ohne Prüfung könnte eine fremde Seite den
// Besucher mit ihrem eigenen Discord-Code durch den Callback schicken und ihn
// so unbemerkt in ein fremdes Konto einloggen. Der state wird beim Start der
// Anmeldung in einem kurzlebigen Keks gemerkt und im Callback verglichen.
const STATE_KEKS: &str = "oauth_state";
// Login und Callback liegen beide unter /auth/discord/ (nginx reicht /auth/
// unter der Adresse der Website durch); woanders braucht den Keks niemand.
const STATE_KEKS_PFAD: &str = "/auth/discord";
const STATE_KEKS_MINUTEN: i64 = 10;

/// Der state-Keks. Ohne Domain, also nur für den Host, der ihn gesetzt hat —
/// das ist derselbe, zu dem Discord zurückleitet. SameSite=Lax muss sein: der
/// Rückweg von discord.com ist ein Seitenwechsel von außen, bei Strict käme
/// der Keks dort nicht mit. Zum Löschen dieselben Angaben mit `dauer` 0.
fn state_keks(wert: String, ueber_https: bool, dauer: Duration) -> Cookie<'static> {
    Cookie::build(STATE_KEKS, wert)
        .path(STATE_KEKS_PFAD)
        .secure(ueber_https)
        .http_only(true)
        .same_site(SameSite::Lax)
        .max_age(dauer)
        .finish()
}

/// Passt der state aus der Rückleitung zu dem, den dieser Browser beim Start
/// der Anmeldung bekommen hat? Fehlender oder leerer Keks heißt nein.
fn state_stimmt(keks: Option<&str>, aus_rueckleitung: &str) -> bool {
    matches!(keks, Some(k) if !k.is_empty() && k == aus_rueckleitung)
}

pub async fn discord_login(data: web::Data<AppState>) -> impl Responder {
    let (auth_url, csrf_token): (reqwest::Url, CsrfToken) = data
        .oauth_client
        .authorize_url(CsrfToken::new_random)
        .add_scope(Scope::new("identify".to_string()))
        .url();

    let ueber_https = data.frontend_url.starts_with("https://");
    HttpResponse::Found()
        .append_header(("Location", auth_url.to_string()))
        // Die Antwort gilt nur für diesen einen Browser — kein Zwischenspeicher
        // (Cloudflare, Browser) darf sie für einen zweiten aufheben.
        .append_header(("Cache-Control", "no-store"))
        .cookie(state_keks(
            csrf_token.secret().clone(),
            ueber_https,
            Duration::minutes(STATE_KEKS_MINUTEN),
        ))
        .finish()
}

pub async fn discord_callback(
    req: HttpRequest,
    data: web::Data<AppState>,
    query: web::Query<AuthRequest>,
) -> HttpResponse {
    let keks = req.cookie(STATE_KEKS);
    let mut antwort = if state_stimmt(keks.as_ref().map(|k| k.value()), &query.state) {
        anmeldung_abschliessen(data.clone(), query).await
    } else {
        warn!(
            "OAuth-Callback abgewiesen: state {}",
            if keks.is_some() { "weicht ab" } else { "fehlt (kein Keks)" }
        );
        HttpResponse::BadRequest().json(ErrorResponse {
            error: "Anmeldung abgelaufen oder ungültig – bitte neu anmelden".into(),
        })
    };

    // Der state gilt genau einmal: Keks in jedem Fall wieder wegnehmen.
    let ueber_https = data.frontend_url.starts_with("https://");
    if let Err(e) = antwort.add_cookie(&state_keks(String::new(), ueber_https, Duration::seconds(0))) {
        error!("state-Keks konnte nicht gelöscht werden: {:?}", e);
    }
    antwort
}

/// Basisadresse der Discord-API. Nur für die Tests umbiegbar
/// (`DISCORD_API_BASE_URL`), damit der ganze Anmeldeweg ohne Discord prüfbar ist.
pub(crate) fn discord_api() -> &'static str {
    static ADRESSE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ADRESSE.get_or_init(|| {
        std::env::var("DISCORD_API_BASE_URL").unwrap_or_else(|_| "https://discord.com/api".to_string())
    })
}

async fn anmeldung_abschliessen(
    data: web::Data<AppState>,
    query: web::Query<AuthRequest>,
) -> HttpResponse {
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
        .get(format!("{}/users/@me", discord_api()))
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

    let BotStand {
        highest_role: mut final_highest_role,
        is_admin: mut final_is_admin,
        bot_ausfall,
        nickname: final_nickname,
        coc_linked,
        cr_linked,
        bs_linked,
    } = stand_von_bots(&data, &client, &user_info.id).await;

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

/// Was die Bots (CoC, CR, BS) über einen Discord-Nutzer wissen. Gebraucht bei
/// der Anmeldung und beim regelmäßigen Nachprüfen der Ränge (`raenge_auffrischen`).
pub(crate) struct BotStand {
    pub highest_role: String,
    pub is_admin: bool,
    /// Ein Bot hat nicht oder unbrauchbar geantwortet (404 zählt nicht dazu:
    /// das heißt "kennt den Nutzer nicht").
    pub bot_ausfall: bool,
    pub nickname: Option<String>,
    pub coc_linked: Vec<String>,
    pub cr_linked: Vec<String>,
    pub bs_linked: Vec<String>,
}

pub(crate) async fn stand_von_bots(
    data: &AppState,
    client: &reqwest::Client,
    discord_id: &str,
) -> BotStand {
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
            data.upstream_coc_url, discord_id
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
            data.upstream_cr_url, discord_id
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
            .get(format!("{}/api/users/{}", bs_url, discord_id))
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

    BotStand {
        highest_role: final_highest_role,
        is_admin: final_is_admin,
        bot_ausfall,
        nickname: final_nickname,
        coc_linked,
        cr_linked,
        bs_linked,
    }
}

/// Neuer Stand eines schon gespeicherten Nutzers aus dem, was die Bots melden —
/// dieselben Regeln wie bei der Anmeldung (Bot-Ausfall hält den alten Rang,
/// Admin heißt ADMIN). `None`, wenn sich nichts ändert.
fn neuer_rang(
    stand: &BotStand,
    alte_rolle: Option<String>,
    alt_admin: bool,
) -> Option<(String, bool)> {
    let (mut rolle, admin) = rang_bei_bot_ausfall(
        stand.highest_role.clone(),
        stand.is_admin,
        stand.bot_ausfall,
        Some((alte_rolle.clone(), alt_admin)),
    );
    if admin {
        rolle = "ADMIN".to_string();
    }
    if alte_rolle.as_deref() == Some(rolle.as_str()) && alt_admin == admin {
        None
    } else {
        Some((rolle, admin))
    }
}

/// Ränge mit Rechten (Vize und höher, Website-Admin) regelmäßig bei den Bots
/// nachprüfen.
///
/// Warum: `users` wurde bis 10.12.2026 nur bei der Anmeldung geschrieben, das
/// Anmeldetoken gilt sieben Tage. Wer in der Zwischenzeit seinen Vize-Rang
/// oder die Admin-Marke verlor, behielt sie auf der Website bis zur nächsten
/// Anmeldung — samt `X-Website-Admin` für die Ticket-Verwaltung. Geprüft werden
/// nur Nutzer mit Rechten; für alle anderen ändert eine Herabstufung nichts,
/// was sie sehen dürften.
pub(crate) async fn raenge_auffrischen(data: &AppState) {
    let zeilen = match sqlx::query_as::<_, (String, Option<String>, bool)>(
        "SELECT discord_id, highest_role, COALESCE(is_admin, FALSE) FROM users
         WHERE is_admin OR UPPER(COALESCE(highest_role, '')) IN
               ('ADMIN', 'LEADER', 'PRESIDENT', 'COLEADER', 'COPRESIDENT')",
    )
    .fetch_all(&data.db_pool)
    .await
    {
        Ok(z) => z,
        Err(e) => {
            error!("Ränge nachprüfen: Datenbank nicht lesbar: {:?}", e);
            return;
        }
    };
    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            error!("Ränge nachprüfen: kein HTTP-Client: {:?}", e);
            return;
        }
    };
    for (discord_id, alte_rolle, alt_admin) in zeilen {
        let stand = stand_von_bots(data, &client, &discord_id).await;
        let Some((rolle, admin)) = neuer_rang(&stand, alte_rolle.clone(), alt_admin) else {
            continue;
        };
        warn!(
            "Ränge nachprüfen: {} {} / admin {} → {} / admin {}",
            discord_id,
            alte_rolle.as_deref().unwrap_or("-"),
            alt_admin,
            rolle,
            admin
        );
        if let Err(e) = sqlx::query(
            "UPDATE users SET highest_role = $1, is_admin = $2 WHERE discord_id = $3",
        )
        .bind(&rolle)
        .bind(admin)
        .bind(&discord_id)
        .execute(&data.db_pool)
        .await
        {
            error!("Ränge nachprüfen: {} nicht gespeichert: {:?}", discord_id, e);
        }
    }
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
mod nachpruef_tests {
    use super::{BotStand, neuer_rang};

    fn stand(rolle: &str, admin: bool, ausfall: bool) -> BotStand {
        BotStand {
            highest_role: rolle.into(),
            is_admin: admin,
            bot_ausfall: ausfall,
            nickname: None,
            coc_linked: vec![],
            cr_linked: vec![],
            bs_linked: vec![],
        }
    }

    #[test]
    fn entzogener_admin_wird_herabgestuft() {
        assert_eq!(
            neuer_rang(&stand("MEMBER", false, false), Some("ADMIN".into()), true),
            Some(("MEMBER".to_string(), false))
        );
    }

    #[test]
    fn entzogener_vize_wird_herabgestuft() {
        assert_eq!(
            neuer_rang(&stand("NOTINCLAN", false, false), Some("COLEADER".into()), false),
            Some(("NOTINCLAN".to_string(), false))
        );
    }

    #[test]
    fn unveraendert_schreibt_nichts() {
        assert_eq!(neuer_rang(&stand("COLEADER", false, false), Some("COLEADER".into()), false), None);
        assert_eq!(neuer_rang(&stand("MEMBER", true, false), Some("ADMIN".into()), true), None);
    }

    #[test]
    fn bei_bot_ausfall_bleibt_der_alte_stand() {
        // Ein Bot im Neustart darf niemanden herabstufen.
        assert_eq!(neuer_rang(&stand("NOTINCLAN", false, true), Some("ADMIN".into()), true), None);
        assert_eq!(neuer_rang(&stand("NOTINCLAN", false, true), Some("COLEADER".into()), false), None);
    }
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

/// Die Rolle, mit der eine Anfrage geprüft wird.
///
/// Maßgeblich ist die Zeile in `users`, nicht das Token: das trägt den Stand
/// der Anmeldung bis zu sieben Tage weiter. Fehlt die Zeile (gelöscht, oder die
/// Datenbank antwortet nicht), galt bis 10.12.2026 die Rolle aus dem Token —
/// ein Admin, dessen Zeile man zum Entzug löscht, blieb so bis zum Ablauf
/// Admin. Jetzt heißt "keine Zeile" "keine Rolle" (angemeldet, aber ohne Rang).
fn rolle_fuer_anfrage(
    token_rolle: Option<String>,
    zeile_da: bool,
    db_rolle: Option<String>,
    db_admin: bool,
) -> Option<String> {
    if !zeile_da {
        return None;
    }
    if db_admin {
        return Some("ADMIN".to_string());
    }
    db_rolle.or(token_rolle)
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

                    let zeile_da = user_db.is_ok();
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
                    claims.role = rolle_fuer_anfrage(claims.role.take(), zeile_da, db_role, is_admin);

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

                    let zeile_da = user_db.is_ok();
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
                    claims.role = rolle_fuer_anfrage(claims.role.take(), zeile_da, db_role, is_admin);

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
mod state_tests {
    use super::*;
    use actix_web::{App, http::StatusCode, test as probe};
    use oauth2::{AuthUrl, ClientId, ClientSecret, RedirectUrl, TokenUrl, basic::BasicClient};

    #[test]
    fn nur_gleicher_state_stimmt() {
        assert!(state_stimmt(Some("abc"), "abc"));
        assert!(!state_stimmt(Some("abc"), "abd"));
        assert!(!state_stimmt(None, "abc"));
        // Leerer Keks gegen leeren Parameter darf nicht als gleich durchgehen.
        assert!(!state_stimmt(Some(""), ""));
    }

    #[test]
    fn state_keks_ist_kurzlebig_und_eng() {
        let k = state_keks("abc".into(), true, Duration::minutes(STATE_KEKS_MINUTEN));
        assert_eq!(k.name(), "oauth_state");
        assert_eq!(k.path(), Some("/auth/discord"));
        assert_eq!(k.http_only(), Some(true));
        assert_eq!(k.secure(), Some(true));
        // Lax, nicht Strict: der Rückweg von discord.com muss ihn mitbringen.
        assert_eq!(k.same_site(), Some(SameSite::Lax));
        assert_eq!(k.max_age(), Some(Duration::minutes(10)));
        // Ohne Domain: gilt nur für den Host, der ihn gesetzt hat.
        assert_eq!(k.domain(), None);
        // Lokal über HTTP darf secure nicht gesetzt sein, sonst käme er nie zurück.
        let lokal = state_keks("abc".into(), false, Duration::minutes(10));
        assert_eq!(lokal.secure(), Some(false));
    }

    // AppState ohne Außenwelt: die Datenbank wird nie angefasst (connect_lazy),
    // der Token-Endpunkt zeigt auf einen geschlossenen lokalen Port — kommt ein
    // Callback an der state-Prüfung vorbei, scheitert er dort sofort.
    fn probe_state(frontend_url: &str) -> web::Data<AppState> {
        let oauth_client = BasicClient::new(ClientId::new("probe".into()))
            .set_client_secret(ClientSecret::new("probe".into()))
            .set_auth_uri(AuthUrl::new("https://discord.com/api/oauth2/authorize".into()).unwrap())
            .set_token_uri(TokenUrl::new("http://127.0.0.1:9/token".into()).unwrap())
            .set_redirect_uri(
                RedirectUrl::new(format!("{}/auth/discord/callback", frontend_url)).unwrap(),
            );
        web::Data::new(AppState {
            client: oauth2::reqwest::Client::new(),
            upstream_coc_url: "http://127.0.0.1:9".into(),
            coc_api_token: String::new(),
            upstream_cr_url: "http://127.0.0.1:9".into(),
            cr_api_token: String::new(),
            upstream_bs_url: None,
            bs_api_token: None,
            clash_of_clans_api_token: String::new(),
            clash_royale_api_token: String::new(),
            brawl_stars_api_token: String::new(),
            upstream_ticket_url: None,
            ticket_api_token: None,
            db_pool: sqlx::postgres::PgPoolOptions::new()
                .connect_lazy("postgres://probe@127.0.0.1:9/probe")
                .unwrap(),
            geschlossene_clans: vec![],
            oauth_client,
            jwt_secret: "probe-geheimnis".into(),
            frontend_url: frontend_url.into(),
            background_refresh_interval: 10,
            log_webhook: None,
        })
    }

    macro_rules! probe_app {
        ($frontend:expr) => {
            probe::init_service(
                App::new()
                    .app_data(probe_state($frontend))
                    .route("/auth/discord/login", web::get().to(discord_login))
                    .route("/auth/discord/callback", web::get().to(discord_callback)),
            )
            .await
        };
    }

    fn gesetzter_keks<B>(antwort: &actix_web::dev::ServiceResponse<B>) -> Cookie<'static> {
        antwort
            .response()
            .cookies()
            .find(|k| k.name() == STATE_KEKS)
            .expect("state-Keks fehlt in der Antwort")
            .into_owned()
    }

    async fn fehlertext<B: actix_web::body::MessageBody>(
        antwort: actix_web::dev::ServiceResponse<B>,
    ) -> String {
        let v: serde_json::Value = probe::read_body_json(antwort).await;
        v["error"].as_str().unwrap_or_default().to_string()
    }

    #[actix_web::test]
    async fn login_merkt_den_state_im_keks() {
        let app = probe_app!("https://lost-family.de");
        let antwort =
            probe::call_service(&app, probe::TestRequest::get().uri("/auth/discord/login").to_request())
                .await;
        assert_eq!(antwort.status(), StatusCode::FOUND);

        let ziel = antwort.headers().get("Location").unwrap().to_str().unwrap().to_string();
        let ziel = reqwest::Url::parse(&ziel).unwrap();
        let state = ziel
            .query_pairs()
            .find(|(k, _)| k == "state")
            .map(|(_, v)| v.into_owned())
            .expect("state fehlt in der Discord-Adresse");
        assert!(state.len() >= 16, "state zu kurz: {}", state.len());

        let keks = gesetzter_keks(&antwort);
        assert_eq!(keks.value(), state);
        assert_eq!(keks.secure(), Some(true));
        assert_eq!(keks.http_only(), Some(true));
        assert_eq!(keks.same_site(), Some(SameSite::Lax));
        assert_eq!(keks.path(), Some("/auth/discord"));
        assert_eq!(antwort.headers().get("Cache-Control").unwrap(), "no-store");
    }

    #[actix_web::test]
    async fn zwei_logins_bekommen_verschiedene_states() {
        let app = probe_app!("https://lost-family.de");
        let a = probe::call_service(&app, probe::TestRequest::get().uri("/auth/discord/login").to_request()).await;
        let b = probe::call_service(&app, probe::TestRequest::get().uri("/auth/discord/login").to_request()).await;
        assert_ne!(gesetzter_keks(&a).value(), gesetzter_keks(&b).value());
    }

    #[actix_web::test]
    async fn callback_ohne_keks_wird_abgewiesen() {
        let app = probe_app!("https://lost-family.de");
        let antwort = probe::call_service(
            &app,
            probe::TestRequest::get().uri("/auth/discord/callback?code=x&state=abc").to_request(),
        )
        .await;
        assert_eq!(antwort.status(), StatusCode::BAD_REQUEST);
        assert!(fehlertext(antwort).await.contains("neu anmelden"));
    }

    #[actix_web::test]
    async fn callback_mit_fremdem_state_wird_abgewiesen_und_keks_geloescht() {
        let app = probe_app!("https://lost-family.de");
        let antwort = probe::call_service(
            &app,
            probe::TestRequest::get()
                .uri("/auth/discord/callback?code=x&state=vom-angreifer")
                .cookie(Cookie::new(STATE_KEKS, "vom-opfer"))
                .to_request(),
        )
        .await;
        assert_eq!(antwort.status(), StatusCode::BAD_REQUEST);
        let keks = gesetzter_keks(&antwort);
        assert_eq!(keks.value(), "");
        assert_eq!(keks.max_age(), Some(Duration::seconds(0)));
        // Gelöscht wird nur, was in Pfad und secure zum gesetzten Keks passt.
        assert_eq!(keks.path(), Some("/auth/discord"));
        assert_eq!(keks.secure(), Some(true));
        assert!(fehlertext(antwort).await.contains("neu anmelden"));
    }

    #[actix_web::test]
    async fn callback_mit_passendem_state_kommt_bis_zum_token_tausch() {
        let app = probe_app!("http://localhost:5173");
        let antwort = probe::call_service(
            &app,
            probe::TestRequest::get()
                .uri("/auth/discord/callback?code=x&state=abc")
                .cookie(Cookie::new(STATE_KEKS, "abc"))
                .to_request(),
        )
        .await;
        // Die state-Prüfung ist bestanden; gescheitert wird erst am (hier
        // absichtlich unerreichbaren) Token-Endpunkt. Der Keks ist trotzdem weg.
        assert_eq!(antwort.status(), StatusCode::BAD_REQUEST);
        let keks = gesetzter_keks(&antwort);
        assert_eq!(keks.max_age(), Some(Duration::seconds(0)));
        // Lokal (http) ohne Secure — aus der Kopfzeile gelesen heißt das "nicht gesetzt".
        assert_ne!(keks.secure(), Some(true));
        assert_eq!(fehlertext(antwort).await, "Failed to exchange token");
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
    use super::{get_role_priority, has_required_role, rolle_fuer_anfrage};

    #[test]
    fn ohne_zeile_in_users_gilt_die_rolle_aus_dem_token_nicht() {
        assert_eq!(rolle_fuer_anfrage(Some("ADMIN".into()), false, None, false), None);
        assert_eq!(rolle_fuer_anfrage(Some("COLEADER".into()), false, None, false), None);
    }

    #[test]
    fn die_zeile_in_users_schlaegt_das_token() {
        // Herabgestuft seit der Anmeldung: die Datenbank zählt.
        assert_eq!(
            rolle_fuer_anfrage(Some("ADMIN".into()), true, Some("MEMBER".into()), false).as_deref(),
            Some("MEMBER")
        );
        assert_eq!(
            rolle_fuer_anfrage(Some("MEMBER".into()), true, Some("MEMBER".into()), true).as_deref(),
            Some("ADMIN")
        );
        // Zeile da, Rang nie gesetzt: wie bisher der Stand aus dem Token.
        assert_eq!(
            rolle_fuer_anfrage(Some("ELDER".into()), true, None, false).as_deref(),
            Some("ELDER")
        );
    }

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
