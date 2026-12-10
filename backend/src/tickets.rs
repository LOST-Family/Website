//! Dashboard fuer das Ticketsystem.
//!
//! Reicht Anfragen an den LOST Ticket-Bot durch. Der Bot entscheidet, WAS der
//! Anfragende sehen darf — diese Datei entscheidet nur, WER er ist.
//!
//! Das ist die ganze Sicherheitsannahme dieses Moduls und der Grund, warum die
//! Discord-ID hier aus dem verifizierten JWT kommt und niemals aus einem
//! Header oder Query-Parameter des Browsers: sonst koennte sich jeder
//! eingeloggte Nutzer als die Orga ausgeben und die Beschwerden ueber die
//! Anfuehrer mitlesen.
//!
//! Anders als die Clan-Endpunkte wird hier NICHT gecacht. Die Antwort haengt am
//! Fragenden; ein gemeinsamer Cache wuerde die Antwort fuer die Orga an den
//! naechsten Bewerber ausliefern.

use crate::auth::AuthenticatedUser;
use crate::models::{AppState, ErrorResponse};
use actix_web::{HttpRequest, HttpResponse, Responder, web};
use log::error;

/// Baut die Zieladresse und holt die Antwort (nur lesend).
async fn durchreichen(
    data: &AppState,
    user: &AuthenticatedUser,
    pfad: &str,
    query: &str,
) -> HttpResponse {
    weiterleiten(data, user, pfad, query, None, false).await
}

/// Der eigentliche Weg zum Ticket-Bot, lesend (GET) oder schreibend (POST).
///
/// `admin_mitsenden` nur für die Verwaltung: dort zählt ein Website-Admin wie
/// jemand mit „Server verwalten“. Bei den Ticket-Lesepfaden geht die Kopfzeile
/// bewusst NICHT mit — wer welche Tickets lesen darf, entscheidet allein der
/// Bot anhand der Discord-Rollen (Orga-Tickets).
async fn weiterleiten(
    data: &AppState,
    user: &AuthenticatedUser,
    pfad: &str,
    query: &str,
    koerper: Option<String>,
    admin_mitsenden: bool,
) -> HttpResponse {
    let (basis, token) = match (&data.upstream_ticket_url, &data.ticket_api_token) {
        (Some(b), Some(t)) if !b.is_empty() => (b, t),
        _ => {
            return HttpResponse::ServiceUnavailable().json(ErrorResponse {
                error: "Ticket-Dashboard ist auf diesem Server nicht eingerichtet".into(),
            });
        }
    };

    let url = ziel_url(basis, pfad, query);

    let anfrage = match &koerper {
        Some(k) => data
            .client
            .post(&url)
            .header("Content-Type", "application/json")
            .body(k.clone()),
        None => data.client.get(&url),
    };
    let mut anfrage = anfrage
        .header("Authorization", format!("Bearer {}", token))
        // Die einzige Stelle, an der die Identitaet gesetzt wird — aus den
        // signierten Claims, nicht aus der Anfrage des Browsers.
        .header("X-Discord-User", user.claims.sub.clone());
    if admin_mitsenden && user.is_admin {
        anfrage = anfrage.header("X-Website-Admin", "1");
    }
    let antwort = anfrage.send().await;

    match antwort {
        Ok(res) => {
            let status = actix_web::http::StatusCode::from_u16(res.status().as_u16())
                .unwrap_or(actix_web::http::StatusCode::BAD_GATEWAY);
            match res.bytes().await {
                Ok(body) => HttpResponse::build(status)
                    .content_type("application/json; charset=utf-8")
                    .body(body),
                Err(e) => {
                    error!("Ticket-API: Antwort nicht lesbar: {:?}", e);
                    HttpResponse::BadGateway().json(ErrorResponse {
                        error: "Ticket-Bot antwortet nicht verwertbar".into(),
                    })
                }
            }
        }
        Err(e) => {
            error!("Ticket-API nicht erreichbar ({}): {:?}", url, e);
            HttpResponse::BadGateway().json(ErrorResponse {
                error: "Ticket-Bot ist nicht erreichbar".into(),
            })
        }
    }
}

/// Setzt die Zieladresse zusammen.
///
/// Eigene Funktion, weil sie die einzige Stelle ist, an der etwas vom Browser
/// Kommendes in die Adresse einfliesst — und damit die einzige, die sich ohne
/// laufenden Bot pruefen laesst.
fn ziel_url(basis: &str, pfad: &str, query: &str) -> String {
    let basis = basis.trim_end_matches('/');
    if query.is_empty() {
        format!("{}{}", basis, pfad)
    } else {
        format!("{}{}?{}", basis, pfad, query)
    }
}

pub async fn get_ticket_guilds(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
) -> impl Responder {
    durchreichen(&data, &user, "/api/guilds", "").await
}

pub async fn get_ticket_stats(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    req: HttpRequest,
) -> impl Responder {
    durchreichen(&data, &user, "/api/stats", req.query_string()).await
}

pub async fn get_ticket_panels(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    req: HttpRequest,
) -> impl Responder {
    durchreichen(&data, &user, "/api/panels", req.query_string()).await
}

pub async fn get_ticket_list(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    req: HttpRequest,
) -> impl Responder {
    durchreichen(&data, &user, "/api/tickets", req.query_string()).await
}

pub async fn get_ticket_detail(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    id: web::Path<i64>,
    req: HttpRequest,
) -> impl Responder {
    durchreichen(
        &data,
        &user,
        &format!("/api/tickets/{}", id.into_inner()),
        req.query_string(),
    )
    .await
}

pub async fn get_ticket_legacy(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    req: HttpRequest,
) -> impl Responder {
    durchreichen(&data, &user, "/api/legacy", req.query_string()).await
}

// ---------------------------------------------------------------------------
// Verwaltung: Panels, Menüs, Rollen, Fragen
// ---------------------------------------------------------------------------

/// Schreibaktionen, die über die Website erreichbar sind — eine Positivliste.
/// Was hier nicht steht, kommt gar nicht erst beim Bot an.
const VERWALTUNG_AKTIONEN: &[&str] = &[
    "panel/erstellen",
    "panel/setzen",
    "panel/rolle",
    "panel/fragen",
    "menu/erstellen",
    "menu/text",
    "menu/stil",
    "menu/kanal",
    "menu/eintrag",
    "menu/eintrag-entfernen",
    "menu/reihenfolge",
    "menu/posten",
    "menu/loeschen",
    "menus/abgleichen",
    "config/limit",
    "sperre/hinzufuegen",
    "sperre/entfernen",
];

fn verwaltung_erlaubt(aktion: &str) -> bool {
    VERWALTUNG_AKTIONEN.contains(&aktion)
}

pub async fn get_verwaltung_guilds(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
) -> impl Responder {
    weiterleiten(&data, &user, "/api/verwaltung/guilds", "", None, true).await
}

pub async fn get_verwaltung(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    req: HttpRequest,
) -> impl Responder {
    weiterleiten(&data, &user, "/api/verwaltung", req.query_string(), None, true).await
}

/// Eine Änderung an den Bot weiterreichen. Wer handelt, setzt der Bot aus
/// `X-Discord-User` — ein Feld im Körper hat dafür keine Bedeutung. Das
/// Protokoll in `💻┋ticket-bot-log` schreibt der Bot selbst.
pub async fn post_verwaltung(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
    aktion: web::Path<String>,
    koerper: web::Json<serde_json::Value>,
) -> impl Responder {
    let aktion = aktion.into_inner();
    if !verwaltung_erlaubt(&aktion) {
        return HttpResponse::NotFound().json(ErrorResponse {
            error: "Diese Aktion gibt es nicht".into(),
        });
    }
    if !koerper.is_object() {
        return HttpResponse::BadRequest().json(ErrorResponse {
            error: "Der Anfragekörper muss ein JSON-Objekt sein".into(),
        });
    }
    log::info!("Ticket-Verwaltung: {} → {}", user.claims.sub, aktion);
    weiterleiten(
        &data,
        &user,
        &format!("/api/verwaltung/{}", aktion),
        "",
        Some(koerper.into_inner().to_string()),
        true,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::{verwaltung_erlaubt, ziel_url};

    #[test]
    fn verwaltung_positivliste() {
        assert!(verwaltung_erlaubt("panel/setzen"));
        assert!(verwaltung_erlaubt("menu/posten"));
        assert!(!verwaltung_erlaubt("panel/loeschen"));
        assert!(!verwaltung_erlaubt("../tickets"));
        assert!(!verwaltung_erlaubt("guilds"));
        assert!(!verwaltung_erlaubt(""));
    }

    #[test]
    fn schraegstrich_am_ende_verdoppelt_sich_nicht() {
        assert_eq!(
            ziel_url("http://127.0.0.1:7099/", "/api/stats", ""),
            "http://127.0.0.1:7099/api/stats"
        );
        assert_eq!(
            ziel_url("http://127.0.0.1:7099", "/api/stats", ""),
            "http://127.0.0.1:7099/api/stats"
        );
    }

    #[test]
    fn query_wird_durchgereicht() {
        assert_eq!(
            ziel_url("http://b", "/api/tickets", "guild=1&status=open"),
            "http://b/api/tickets?guild=1&status=open"
        );
    }

    #[test]
    fn leere_query_haengt_kein_fragezeichen_an() {
        assert!(!ziel_url("http://b", "/api/guilds", "").contains('?'));
    }
}

/// Der Weg zum Ticket-Bot, gegen einen mitschreibenden Bot auf einem freien
/// lokalen Port: wer welche Kopfzeilen bekommt, was gar nicht erst beim Bot
/// ankommt, und dass seine Antwort samt Status unverändert zurückgeht.
///
/// Die Kernannahme der Ticket-Verwaltung steht hier: die Identität kommt nur
/// aus den signierten Claims, `X-Website-Admin` nur auf den Verwaltungswegen
/// und nur für Website-Admins — auf den Ticket-Lesepfaden nie, auch nicht für
/// Admins (Orga-Tickets entscheidet allein der Bot über Discord-Rollen).
#[cfg(test)]
mod weg_zum_bot {
    use super::*;
    use crate::auth::{AuthenticatedUser, Claims};
    use actix_web::{body::to_bytes, http::StatusCode, test as probe};
    use oauth2::{AuthUrl, ClientId, ClientSecret, RedirectUrl, TokenUrl, basic::BasicClient};
    use serde_json::json;
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    const TOKEN: &str = "probe-token";

    #[derive(Debug, Clone)]
    struct Gesehen {
        zeile: String,
        koepfe: Vec<(String, String)>,
        koerper: String,
    }

    impl Gesehen {
        fn kopf(&self, name: &str) -> Option<String> {
            self.koepfe
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.clone())
        }
    }

    type Mitschrift = Arc<Mutex<Vec<Gesehen>>>;

    /// Ein Bot zum Mitschreiben: merkt sich jede Anfrage und antwortet immer
    /// mit `status` und `antwort`.
    async fn attrappe_bot(status: u16, antwort: &'static str) -> (String, Mitschrift) {
        let lauscher = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let adresse = format!("http://{}", lauscher.local_addr().unwrap());
        let mitschrift: Mitschrift = Arc::new(Mutex::new(Vec::new()));
        let schreiber = mitschrift.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = lauscher.accept().await else {
                    return;
                };
                let mut puffer = Vec::new();
                let mut stueck = [0u8; 4096];
                let kopf_ende = loop {
                    let n = s.read(&mut stueck).await.unwrap_or(0);
                    if n == 0 {
                        break None;
                    }
                    puffer.extend_from_slice(&stueck[..n]);
                    if let Some(i) = puffer.windows(4).position(|w| w == b"\r\n\r\n") {
                        break Some(i);
                    }
                };
                let Some(i) = kopf_ende else { continue };
                let kopf = String::from_utf8_lossy(&puffer[..i]).to_string();
                let mut zeilen = kopf.split("\r\n");
                let zeile = zeilen.next().unwrap_or_default().to_string();
                let koepfe: Vec<(String, String)> = zeilen
                    .filter_map(|z| z.split_once(':'))
                    .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
                    .collect();
                let laenge: usize = koepfe
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
                    .and_then(|(_, v)| v.parse().ok())
                    .unwrap_or(0);
                let mut koerper = puffer[i + 4..].to_vec();
                while koerper.len() < laenge {
                    let n = s.read(&mut stueck).await.unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    koerper.extend_from_slice(&stueck[..n]);
                }
                schreiber.lock().unwrap().push(Gesehen {
                    zeile,
                    koepfe,
                    koerper: String::from_utf8_lossy(&koerper).to_string(),
                });
                let a = format!(
                    "HTTP/1.1 {} Probe\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    status,
                    antwort.len(),
                    antwort
                );
                let _ = s.write_all(a.as_bytes()).await;
                let _ = s.shutdown().await;
            }
        });
        (adresse, mitschrift)
    }

    fn zustand(bot: Option<&str>, token: Option<&str>) -> web::Data<AppState> {
        let oauth_client = BasicClient::new(ClientId::new("probe".into()))
            .set_client_secret(ClientSecret::new("probe".into()))
            .set_auth_uri(AuthUrl::new("https://discord.com/api/oauth2/authorize".into()).unwrap())
            .set_token_uri(TokenUrl::new("http://127.0.0.1:9/token".into()).unwrap())
            .set_redirect_uri(
                RedirectUrl::new("http://127.0.0.1:9/auth/discord/callback".into()).unwrap(),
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
            upstream_ticket_url: bot.map(Into::into),
            ticket_api_token: token.map(Into::into),
            db_pool: sqlx::postgres::PgPoolOptions::new()
                .connect_lazy("postgres://probe@127.0.0.1:9/probe")
                .unwrap(),
            geschlossene_clans: vec![],
            oauth_client,
            jwt_secret: "probe-geheimnis".into(),
            frontend_url: "http://127.0.0.1:9".into(),
            background_refresh_interval: 10,
            log_webhook: None,
        })
    }

    fn nutzer(id: &str, admin: bool) -> AuthenticatedUser {
        AuthenticatedUser {
            claims: Claims {
                sub: id.into(),
                role: None,
                exp: 0,
            },
            is_admin: admin,
            linked_players: vec![],
            linked_cr_players: vec![],
            linked_bs_players: vec![],
        }
    }

    async fn antwort(r: impl Responder) -> (StatusCode, String) {
        let req = probe::TestRequest::default().to_http_request();
        let res = r.respond_to(&req).map_into_boxed_body();
        let status = res.status();
        let koerper = to_bytes(res.into_body()).await.ok().unwrap_or_default();
        (status, String::from_utf8_lossy(&koerper).to_string())
    }

    async fn verwalten(
        data: web::Data<AppState>,
        wer: AuthenticatedUser,
        aktion: &str,
        koerper: serde_json::Value,
    ) -> (StatusCode, String) {
        antwort(
            post_verwaltung(
                data,
                wer,
                web::Path::from(aktion.to_string()),
                web::Json(koerper),
            )
            .await,
        )
        .await
    }

    fn anfrage(pfad: &str) -> HttpRequest {
        probe::TestRequest::get().uri(pfad).to_http_request()
    }

    #[actix_web::test]
    async fn verwaltung_bringt_identitaet_token_und_admin_mit() {
        let (bot, gesehen) = attrappe_bot(200, r#"{"ok":true,"meldung":"gesetzt"}"#).await;
        let koerper = json!({"guild": "1283191994767642715", "panel": 7, "felder": {"ZAEHLER": 3}});
        let (status, text) = verwalten(
            zustand(Some(&bot), Some(TOKEN)),
            nutzer("111111111111111111", true),
            "panel/setzen",
            koerper.clone(),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(text, r#"{"ok":true,"meldung":"gesetzt"}"#);

        let g = gesehen.lock().unwrap().clone();
        assert_eq!(g.len(), 1);
        assert!(g[0].zeile.starts_with("POST /api/verwaltung/panel/setzen "), "{}", g[0].zeile);
        assert_eq!(g[0].kopf("authorization").as_deref(), Some("Bearer probe-token"));
        assert_eq!(g[0].kopf("x-discord-user").as_deref(), Some("111111111111111111"));
        assert_eq!(g[0].kopf("x-website-admin").as_deref(), Some("1"));
        assert_eq!(
            g[0].kopf("content-type").as_deref(),
            Some("application/json")
        );
        let angekommen: serde_json::Value = serde_json::from_str(&g[0].koerper).unwrap();
        assert_eq!(angekommen, koerper, "der Körper geht unverändert an den Bot");
    }

    #[actix_web::test]
    async fn ohne_admin_keine_admin_kopfzeile() {
        let (bot, gesehen) = attrappe_bot(200, "{}").await;
        let data = zustand(Some(&bot), Some(TOKEN));
        verwalten(data.clone(), nutzer("222", false), "config/limit", json!({"guild": "1", "anzahl": 0})).await;
        antwort(get_verwaltung_guilds(data.clone(), nutzer("222", false)).await).await;
        antwort(get_verwaltung(data, nutzer("222", false), anfrage("/x?guild=1")).await).await;
        let g = gesehen.lock().unwrap().clone();
        assert_eq!(g.len(), 3);
        for a in &g {
            assert_eq!(a.kopf("x-website-admin"), None, "{}", a.zeile);
            assert_eq!(a.kopf("x-discord-user").as_deref(), Some("222"));
        }
    }

    #[actix_web::test]
    async fn verwaltung_lesen_mit_admin_kopfzeile_und_query() {
        let (bot, gesehen) = attrappe_bot(200, "{}").await;
        let data = zustand(Some(&bot), Some(TOKEN));
        antwort(get_verwaltung_guilds(data.clone(), nutzer("333", true)).await).await;
        antwort(get_verwaltung(data, nutzer("333", true), anfrage("/api/tickets/verwaltung?guild=42")).await).await;
        let g = gesehen.lock().unwrap().clone();
        assert!(g[0].zeile.starts_with("GET /api/verwaltung/guilds "), "{}", g[0].zeile);
        assert!(g[1].zeile.starts_with("GET /api/verwaltung?guild=42 "), "{}", g[1].zeile);
        assert!(g.iter().all(|a| a.kopf("x-website-admin").as_deref() == Some("1")));
    }

    /// Wer welche Tickets lesen darf, entscheidet allein der Bot anhand der
    /// Discord-Rollen. Ein Website-Admin ist dort niemand Besonderes — sonst
    /// läse er die Orga-Beschwerden über Anführer mit.
    #[actix_web::test]
    async fn ticket_lesepfade_nie_mit_admin_kopfzeile() {
        let (bot, gesehen) = attrappe_bot(200, "{}").await;
        let data = zustand(Some(&bot), Some(TOKEN));
        let admin = || nutzer("444", true);
        antwort(get_ticket_guilds(data.clone(), admin()).await).await;
        antwort(get_ticket_stats(data.clone(), admin(), anfrage("/x?guild=1")).await).await;
        antwort(get_ticket_panels(data.clone(), admin(), anfrage("/x?guild=1")).await).await;
        antwort(get_ticket_list(data.clone(), admin(), anfrage("/x?guild=1&status=open")).await).await;
        antwort(get_ticket_detail(data.clone(), admin(), web::Path::from(5_i64), anfrage("/x")).await).await;
        antwort(get_ticket_legacy(data, admin(), anfrage("/x?guild=1")).await).await;

        let g = gesehen.lock().unwrap().clone();
        let zeilen: Vec<&str> = g.iter().map(|a| a.zeile.as_str()).collect();
        assert_eq!(g.len(), 6, "{:?}", zeilen);
        for a in &g {
            assert_eq!(a.kopf("x-website-admin"), None, "Admin-Kopf auf Lesepfad: {}", a.zeile);
            assert_eq!(a.kopf("x-discord-user").as_deref(), Some("444"));
            assert!(a.zeile.starts_with("GET "), "{}", a.zeile);
        }
        assert!(zeilen[3].starts_with("GET /api/tickets?guild=1&status=open "));
        assert!(zeilen[4].starts_with("GET /api/tickets/5 "));
    }

    /// Ein Feld im Körper ist kein Weg zu einer anderen Identität — die
    /// Kopfzeile kommt allein aus den Claims.
    #[actix_web::test]
    async fn koerper_kann_identitaet_nicht_ueberschreiben() {
        let (bot, gesehen) = attrappe_bot(200, "{}").await;
        verwalten(
            zustand(Some(&bot), Some(TOKEN)),
            nutzer("555", false),
            "sperre/hinzufuegen",
            json!({"guild": "1", "wer": "9", "X-Discord-User": "999", "X-Website-Admin": "1", "added_by": "999"}),
        )
        .await;
        let g = gesehen.lock().unwrap().clone();
        assert_eq!(g[0].kopf("x-discord-user").as_deref(), Some("555"));
        assert_eq!(g[0].kopf("x-website-admin"), None);
    }

    #[actix_web::test]
    async fn unbekannte_aktion_erreicht_den_bot_nicht() {
        let (bot, gesehen) = attrappe_bot(200, "{}").await;
        let data = zustand(Some(&bot), Some(TOKEN));
        for aktion in [
            "panel/loeschen",
            "../tickets",
            "panel/setzen/../../tickets",
            "/panel/setzen",
            "panel/setzen/",
            "PANEL/SETZEN",
            "panel/setzen?guild=1",
            "guilds",
            "",
        ] {
            let (status, _) = verwalten(data.clone(), nutzer("666", true), aktion, json!({"guild": "1"})).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{aktion:?}");
        }
        assert!(gesehen.lock().unwrap().is_empty(), "eine nicht gelistete Aktion kam beim Bot an");
    }

    #[actix_web::test]
    async fn kein_json_objekt_erreicht_den_bot_nicht() {
        let (bot, gesehen) = attrappe_bot(200, "{}").await;
        let data = zustand(Some(&bot), Some(TOKEN));
        for koerper in [json!([1, 2]), json!("text"), json!(null), json!(5)] {
            let (status, text) = verwalten(data.clone(), nutzer("777", true), "panel/erstellen", koerper.clone()).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{koerper}");
            assert!(text.contains("JSON-Objekt"), "{text}");
        }
        assert!(gesehen.lock().unwrap().is_empty());
    }

    /// 400/403 des Bots tragen den Satz für den Nutzer — sie müssen samt
    /// Status unverändert ankommen, sonst zeigt die Seite „Fehler“ ohne Grund.
    #[actix_web::test]
    async fn fehler_des_bots_kommen_unveraendert_an() {
        for (code, koerper) in [
            (403, r#"{"error":"Für die Ticket-Verwaltung brauchst du „Server verwalten“."}"#),
            (400, r#"{"error":"Kein Panel mit der ID 9 auf diesem Server."}"#),
            (500, r#"{"error":"Interner Fehler"}"#),
        ] {
            let (bot, _) = attrappe_bot(code, koerper).await;
            let (status, text) = verwalten(
                zustand(Some(&bot), Some(TOKEN)),
                nutzer("888", false),
                "panel/erstellen",
                json!({"guild": "1", "name": "x"}),
            )
            .await;
            assert_eq!(status.as_u16(), code);
            assert_eq!(text, koerper);
        }
    }

    #[actix_web::test]
    async fn ohne_einrichtung_503() {
        for data in [
            zustand(None, Some(TOKEN)),
            zustand(Some("http://127.0.0.1:9"), None),
            zustand(Some(""), Some(TOKEN)),
        ] {
            let (status, _) = verwalten(data.clone(), nutzer("1", true), "menus/abgleichen", json!({})).await;
            assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
            let (status, _) = antwort(get_ticket_guilds(data, nutzer("1", false)).await).await;
            assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        }
    }

    #[actix_web::test]
    async fn bot_nicht_erreichbar_502() {
        // Port 9 (discard) lauscht hier nicht: die Verbindung wird abgewiesen.
        let data = zustand(Some("http://127.0.0.1:9"), Some(TOKEN));
        let (status, text) = verwalten(data.clone(), nutzer("1", true), "menus/abgleichen", json!({})).await;
        assert_eq!(status, StatusCode::BAD_GATEWAY);
        assert!(text.contains("nicht erreichbar"), "{text}");
        assert!(!text.contains("127.0.0.1"), "die interne Adresse gehört nicht in die Antwort: {text}");
    }

    /// Die Positivliste: keine Doppelten, nur „bereich/aktion“ aus
    /// Kleinbuchstaben und Bindestrich — nichts, was in der Adresse beim Bot
    /// etwas anderes bedeuten könnte als eine Aktion.
    #[test]
    fn positivliste_ist_sauber() {
        let mut gesehen = std::collections::HashSet::new();
        for a in VERWALTUNG_AKTIONEN {
            assert!(gesehen.insert(*a), "doppelt: {a}");
            let (bereich, aktion) = a.split_once('/').expect("bereich/aktion");
            for teil in [bereich, aktion] {
                assert!(!teil.is_empty(), "{a}");
                assert!(teil.chars().all(|c| c.is_ascii_lowercase() || c == '-'), "{a}");
            }
        }
        assert_eq!(VERWALTUNG_AKTIONEN.len(), 17, "neue Aktion? Dann auch im Bot (VerwaltungEndpoints.schreiben)");
    }
}
