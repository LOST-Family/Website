//! Gemeinsames Gerüst der Website-Tests: eine echte Postgres mit einem
//! Wegwerf-Schema je Test, Bot-Attrappen auf freien lokalen Ports, selbst
//! ausgestellte Anmeldekekse und die echte Routentabelle aus `main.rs`.
//!
//! Datenbank: `WEBTESTS_DATABASE_URL` (z. B. eine Wegwerf-Postgres in Docker).
//! **Nie die Produktionsdatenbank** — jeder Test legt zwar sein eigenes Schema
//! an und räumt es weg, aber die Tests dürfen gar nicht erst in die Nähe der
//! echten `users`-Tabelle kommen. Fehlt die Variable, überspringen sich die
//! Tests, die eine Datenbank brauchen, mit einem Hinweis auf stderr — ein
//! grüner Lauf ohne die Variable sagt also wenig.

use crate::models::AppState;
use actix_web::{
    App,
    body::MessageBody,
    cookie::Cookie,
    dev::{Service, ServiceResponse},
    http::StatusCode,
    test as probe, web,
};
use jsonwebtoken::{EncodingKey, Header, encode};
use oauth2::{AuthUrl, ClientId, ClientSecret, RedirectUrl, TokenUrl, basic::BasicClient};
use serde_json::Value;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{ConnectOptions, PgPool};
use std::collections::HashMap;
use std::str::FromStr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Once};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

pub const GEHEIMNIS: &str = "probe-geheimnis";
/// Ein Port, auf dem garantiert niemand lauscht: Anfragen dorthin scheitern
/// sofort mit „Verbindung abgelehnt“.
pub const TOT: &str = "http://127.0.0.1:9";

static SUPERCELL_UMLEITEN: Once = Once::new();

/// Discord für alle Tests: ein Prozess-weiter Dienst auf eigenem Thread (die
/// Laufzeit eines einzelnen Tests endet mit ihm). `GET /users/@me` antwortet je
/// Zugangstoken mit dem hinterlegten Nutzer, sonst 401.
pub struct DiscordAttrappe {
    pub url: String,
    nutzer: Arc<Mutex<HashMap<String, String>>>,
}

impl DiscordAttrappe {
    /// Nutzer zu einem Zugangstoken hinterlegen.
    pub fn nutzer(&self, zugang: &str, json: &Value) {
        self.nutzer.lock().unwrap().insert(zugang.to_string(), json.to_string());
    }
}

pub fn discord() -> &'static DiscordAttrappe {
    static D: std::sync::OnceLock<DiscordAttrappe> = std::sync::OnceLock::new();
    D.get_or_init(|| {
        let lauscher = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        lauscher.set_nonblocking(true).unwrap();
        let url = format!("http://{}", lauscher.local_addr().unwrap());
        let nutzer: Arc<Mutex<HashMap<String, String>>> = Arc::default();
        let tabelle = nutzer.clone();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
            rt.block_on(async move {
                let lauscher = TcpListener::from_std(lauscher).unwrap();
                loop {
                    let Ok((mut s, _)) = lauscher.accept().await else { continue };
                    let tabelle = tabelle.clone();
                    tokio::spawn(async move {
                        let mut puffer = Vec::new();
                        let mut stueck = [0u8; 4096];
                        while !puffer.windows(4).any(|w| w == b"\r\n\r\n") {
                            let n = s.read(&mut stueck).await.unwrap_or(0);
                            if n == 0 { return; }
                            puffer.extend_from_slice(&stueck[..n]);
                        }
                        let kopf = String::from_utf8_lossy(&puffer).to_string();
                        let zugang = kopf
                            .split("\r\n")
                            .filter_map(|z| z.split_once(':'))
                            .find(|(k, _)| k.trim().eq_ignore_ascii_case("authorization"))
                            .and_then(|(_, v)| v.trim().strip_prefix("Bearer ").map(str::to_string))
                            .unwrap_or_default();
                        let treffer = kopf.starts_with("GET /users/@me ")
                            .then(|| tabelle.lock().unwrap().get(&zugang).cloned())
                            .flatten();
                        let (status, rumpf) = match treffer {
                            Some(j) => (200, j),
                            None => (401, r#"{"message":"401: Unauthorized"}"#.to_string()),
                        };
                        let a = format!(
                            "HTTP/1.1 {status} Probe\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{rumpf}",
                            rumpf.len()
                        );
                        let _ = s.write_all(a.as_bytes()).await;
                        let _ = s.shutdown().await;
                    });
                }
            });
        });
        DiscordAttrappe { url, nutzer }
    })
}

/// Die Supercell-Adressen stehen in einem `OnceLock` aus der Umgebung. Vor dem
/// ersten Abruf auf den toten Port biegen, damit kein Test je die echte API
/// anfragt (und das gemeinsame Kontingent des LOST Managers anknabbert).
pub fn supercell_abklemmen() {
    SUPERCELL_UMLEITEN.call_once(|| {
        // SAFETY: einmalig, bevor irgendein Test die Variablen liest.
        let discord_url = discord().url.clone();
        unsafe {
            std::env::set_var("DISCORD_API_BASE_URL", discord_url);
            std::env::set_var("COC_API_BASE_URL", TOT);
            std::env::set_var("CR_API_BASE_URL", TOT);
            std::env::set_var("BS_API_BASE_URL", TOT);
        }
    });
    assert_eq!(
        crate::utils::get_supercell_api_url(crate::models::GameType::ClashOfClans),
        TOT,
        "Supercell-Adresse wurde schon vorher gelesen — Tests würden die echte API rufen"
    );
    assert_eq!(
        crate::auth::discord_api(),
        discord().url,
        "Discord-Adresse wurde schon vorher gelesen — Tests würden Discord rufen"
    );
}

static ZAEHLER: AtomicU64 = AtomicU64::new(0);

/// Eindeutig über Tests und Läufe hinweg, nur Kleinbuchstaben und Ziffern.
pub fn eindeutig() -> String {
    let n = ZAEHLER.fetch_add(1, Ordering::SeqCst);
    let zeit = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("{}{}{}", std::process::id(), zeit % 1_000_000_000, n)
}

/// Ein frisches Schema mit den echten Tabellen, oder `None`, wenn keine
/// Testdatenbank eingerichtet ist.
pub async fn frische_db(testname: &str) -> Option<PgPool> {
    let Ok(url) = std::env::var("WEBTESTS_DATABASE_URL") else {
        eprintln!("ÜBERSPRUNGEN {testname}: WEBTESTS_DATABASE_URL fehlt");
        return None;
    };
    let schema = format!("t_{}", eindeutig());
    let grund = PgConnectOptions::from_str(&url)
        .expect("WEBTESTS_DATABASE_URL unlesbar")
        .disable_statement_logging();
    let mut verbindung = grund.connect().await.expect("Testdatenbank nicht erreichbar");
    sqlx::query(&format!("CREATE SCHEMA {schema}"))
        .execute(&mut verbindung)
        .await
        .unwrap();
    let pool = PgPoolOptions::new()
        .max_connections(4)
        .connect_with(grund.options([("search_path", schema.as_str())]))
        .await
        .unwrap();
    crate::tabellen_anlegen(&pool).await;
    Some(pool)
}

/// Ein Pool auf eine Datenbank, die es nicht gibt — für die Fehlerpfade
/// „Datenbank weg“. Wird nie verbunden, bis jemand ihn benutzt.
pub fn tote_db() -> PgPool {
    PgPoolOptions::new()
        .acquire_timeout(std::time::Duration::from_secs(2))
        .connect_lazy("postgres://probe@127.0.0.1:9/probe")
        .unwrap()
}

// ---------------------------------------------------------------------------
// Bot-Attrappe
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Gesehen {
    pub methode: String,
    pub pfad: String,
    pub koepfe: Vec<(String, String)>,
    pub koerper: String,
}

impl Gesehen {
    pub fn kopf(&self, name: &str) -> Option<String> {
        self.koepfe
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.clone())
    }
}

pub type Mitschrift = Arc<Mutex<Vec<Gesehen>>>;

/// Ein Bot auf einem freien Port. Antwortet je Pfad (ohne Query) mit dem
/// hinterlegten Status und Körper, sonst 404 `{}`; schreibt jede Anfrage mit.
pub struct Attrappe {
    pub url: String,
    pub mitschrift: Mitschrift,
}

impl Attrappe {
    pub async fn starten(antworten: &[(&str, u16, &str)]) -> Attrappe {
        let tabelle: HashMap<String, (u16, String)> = antworten
            .iter()
            .map(|(p, s, k)| (p.to_string(), (*s, k.to_string())))
            .collect();
        let lauscher = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", lauscher.local_addr().unwrap());
        let mitschrift: Mitschrift = Arc::new(Mutex::new(Vec::new()));
        let schreiber = mitschrift.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = lauscher.accept().await else {
                    return;
                };
                let mut puffer = Vec::new();
                let mut stueck = [0u8; 8192];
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
                let erste = zeilen.next().unwrap_or_default().to_string();
                let mut teile = erste.split(' ');
                let methode = teile.next().unwrap_or_default().to_string();
                let ziel = teile.next().unwrap_or_default().to_string();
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
                let pfad = ziel.split('?').next().unwrap_or_default().to_string();
                schreiber.lock().unwrap().push(Gesehen {
                    methode,
                    pfad: ziel.clone(),
                    koepfe,
                    koerper: String::from_utf8_lossy(&koerper).to_string(),
                });
                let (status, antwort) = tabelle
                    .get(&pfad)
                    .cloned()
                    .unwrap_or((404, "{}".to_string()));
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
        Attrappe { url, mitschrift }
    }

    pub fn anfragen(&self) -> Vec<Gesehen> {
        self.mitschrift.lock().unwrap().clone()
    }
}

// ---------------------------------------------------------------------------
// Zustand und App
// ---------------------------------------------------------------------------

pub struct Aufbau {
    pub pool: PgPool,
    pub coc_bot: String,
    pub cr_bot: String,
    pub bs_bot: Option<String>,
    pub ticket_bot: Option<String>,
    pub geschlossene: Vec<String>,
    pub log_webhook: Option<String>,
    /// OAuth-Token-Endpunkt (Code gegen Zugangstoken)
    pub oauth_token: String,
}

impl Aufbau {
    pub fn neu(pool: PgPool) -> Aufbau {
        supercell_abklemmen();
        Aufbau {
            pool,
            coc_bot: TOT.into(),
            cr_bot: TOT.into(),
            bs_bot: Some(TOT.into()),
            ticket_bot: None,
            geschlossene: vec![],
            log_webhook: None,
            oauth_token: format!("{TOT}/token"),
        }
    }

    pub fn zustand(&self) -> web::Data<AppState> {
        let oauth_client = BasicClient::new(ClientId::new("probe".into()))
            .set_client_secret(ClientSecret::new("probe".into()))
            .set_auth_uri(AuthUrl::new("https://discord.com/api/oauth2/authorize".into()).unwrap())
            .set_token_uri(TokenUrl::new(self.oauth_token.clone()).unwrap())
            .set_redirect_uri(RedirectUrl::new(format!("{TOT}/auth/discord/callback")).unwrap());
        web::Data::new(AppState {
            client: oauth2::reqwest::Client::new(),
            upstream_coc_url: self.coc_bot.clone(),
            coc_api_token: "coc-bot-token".into(),
            upstream_cr_url: self.cr_bot.clone(),
            cr_api_token: "cr-bot-token".into(),
            upstream_bs_url: self.bs_bot.clone(),
            bs_api_token: self.bs_bot.as_ref().map(|_| "bs-bot-token".into()),
            clash_of_clans_api_token: String::new(),
            clash_royale_api_token: String::new(),
            brawl_stars_api_token: String::new(),
            upstream_ticket_url: self.ticket_bot.clone(),
            ticket_api_token: self.ticket_bot.as_ref().map(|_| "ticket-token".into()),
            db_pool: self.pool.clone(),
            geschlossene_clans: self
                .geschlossene
                .iter()
                .map(|t| crate::utils::clan_tag_normalisiert(t))
                .collect(),
            oauth_client,
            jwt_secret: GEHEIMNIS.into(),
            frontend_url: "https://lost-family.example".into(),
            background_refresh_interval: 10,
            log_webhook: self.log_webhook.clone(),
        })
    }
}

/// Die App mit der echten Routentabelle.
pub async fn app(
    zustand: web::Data<AppState>,
) -> impl Service<actix_http::Request, Response = ServiceResponse<impl MessageBody>, Error = actix_web::Error>
{
    probe::init_service(App::new().app_data(zustand).configure(crate::routen)).await
}

// ---------------------------------------------------------------------------
// Anmeldung
// ---------------------------------------------------------------------------

pub fn jetzt() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Ein Anmeldekeks wie aus dem Callback, mit beliebigem Inhalt.
pub fn keks_mit(sub: &str, rolle: Option<&str>, exp: i64, geheimnis: &str) -> String {
    let claims = crate::auth::Claims {
        sub: sub.into(),
        role: rolle.map(Into::into),
        exp: exp as usize,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(geheimnis.as_bytes()).unwrap(),
    )
    .unwrap()
}

/// Gültiger Keks für eine Stunde. Die Rolle im Token ist absichtlich
/// `NOTINCLAN`: was zählt, soll aus der Datenbank kommen.
pub fn keks(sub: &str) -> String {
    keks_mit(sub, Some("NOTINCLAN"), jetzt() + 3600, GEHEIMNIS)
}

#[derive(Default)]
pub struct Person<'a> {
    pub id: &'a str,
    pub rolle: Option<&'a str>,
    pub admin: bool,
    pub coc: &'a [&'a str],
    pub cr: &'a [&'a str],
    pub bs: &'a [&'a str],
}

pub async fn person_anlegen(pool: &PgPool, p: Person<'_>) {
    let liste = |t: &[&str]| serde_json::to_string(t).unwrap();
    sqlx::query(
        "INSERT INTO users (discord_id, username, highest_role, is_admin, linked_players, linked_cr_players, linked_bs_players, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(p.id)
    .bind(format!("probe-{}", p.id))
    .bind(p.rolle)
    .bind(p.admin)
    .bind(liste(p.coc))
    .bind(liste(p.cr))
    .bind(liste(p.bs))
    .bind(jetzt())
    .execute(pool)
    .await
    .unwrap();
}

/// Einen Eintrag frisch in den Zwischenspeicher legen, so wie ihn der
/// Hintergrundlauf ablegt.
pub async fn ablegen(pool: &PgPool, schluessel: &str, koerper: &Value) {
    ablegen_mit(pool, schluessel, koerper, 200, jetzt()).await
}

pub async fn ablegen_mit(pool: &PgPool, schluessel: &str, koerper: &Value, status: i32, zeit: i64) {
    sqlx::query(
        "INSERT INTO cache (key, body, status, updated_at) VALUES ($1, $2, $3, $4)
         ON CONFLICT (key) DO UPDATE SET body = EXCLUDED.body, status = EXCLUDED.status, updated_at = EXCLUDED.updated_at",
    )
    .bind(schluessel)
    .bind(serde_json::to_vec(koerper).unwrap())
    .bind(status)
    .bind(zeit)
    .execute(pool)
    .await
    .unwrap();
}

// ---------------------------------------------------------------------------
// Anfragen
// ---------------------------------------------------------------------------

pub struct Antwort {
    pub status: StatusCode,
    pub text: String,
    pub koepfe: actix_web::http::header::HeaderMap,
}

impl Antwort {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.text)
            .unwrap_or_else(|_| panic!("kein JSON ({}): {}", self.status, self.text))
    }
}

pub async fn senden<S, B>(app: &S, anfrage: probe::TestRequest) -> Antwort
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let res = probe::call_service(app, anfrage.to_request()).await;
    let status = res.status();
    let koepfe = res.headers().clone();
    let koerper = probe::read_body(res).await;
    Antwort {
        status,
        text: String::from_utf8_lossy(&koerper).to_string(),
        koepfe,
    }
}

pub fn get(pfad: &str, wer: Option<&str>) -> probe::TestRequest {
    let a = probe::TestRequest::get().uri(pfad);
    match wer {
        Some(k) => a.cookie(Cookie::new("auth_token", k.to_string())),
        None => a,
    }
}

pub fn post_json(pfad: &str, wer: Option<&str>, koerper: &Value) -> probe::TestRequest {
    let a = probe::TestRequest::post()
        .uri(pfad)
        .insert_header(("Content-Type", "application/json"))
        .set_payload(koerper.to_string());
    match wer {
        Some(k) => a.cookie(Cookie::new("auth_token", k.to_string())),
        None => a,
    }
}
