//! Verknüpfte Spielerkonten: `users.linked_*` entscheiden mit, was jemand
//! sieht (eigener Eintrag ungefiltert, Kickpunkte im eigenen Clan). Sie
//! werden bei der Anmeldung und bei jedem Aufruf von `/api/me/accounts` aus
//! den Bots nachgezogen.
//!
//! Die Bots antworten auf `/api/users/{id}` mit **404, wenn der Nutzer keine
//! verknüpften Konten (mehr) hat** (LOST Manager `UserHandler`). Das ist eine
//! Antwort, kein Ausfall.

use super::umgebung::*;
use actix_web::http::StatusCode;
use serde_json::json;

async fn konten_in_users(pool: &sqlx::PgPool, id: &str) -> (Vec<String>, Vec<String>, Vec<String>) {
    let (a, b, c): (String, String, String) = sqlx::query_as(
        "SELECT linked_players, linked_cr_players, linked_bs_players FROM users WHERE discord_id = $1",
    )
    .bind(id)
    .fetch_one(pool)
    .await
    .unwrap();
    (
        serde_json::from_str(&a).unwrap(),
        serde_json::from_str(&b).unwrap(),
        serde_json::from_str(&c).unwrap(),
    )
}

const KEIN_KONTO: &str = r#"{"error":"User not found or has no linked accounts"}"#;

/// Letztes Konto im Bot entknüpft → der Bot sagt 404 → in `users` darf das
/// alte Konto nicht stehen bleiben (und nicht aus dem alten Speicherstand
/// zurückkommen, nachdem die Anmeldung es schon entfernt hatte).
#[actix_web::test]
async fn entknuepftes_konto_kommt_nicht_aus_dem_speicher_zurueck() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "7001", rolle: Some("MEMBER"), coc: &["#ALT"], cr: &["#CRALT"], bs: &["#BSALT"], ..Default::default() }).await;
    // Alter Stand aus der Zeit, als die Konten noch verknüpft waren
    let alt = jetzt() - 3600;
    ablegen_mit(&pool, "coc:upstream:/api/users/7001", &json!({"linkedPlayers": ["#ALT"], "linkedCrPlayers": ["#CRALT"], "highestRole": "MEMBER"}), 200, alt).await;
    ablegen_mit(&pool, "cr:upstream:/api/users/7001", &json!({"linkedPlayers": ["#CRALT"]}), 200, alt).await;
    ablegen_mit(&pool, "bs:upstream:/api/users/7001", &json!({"linkedPlayers": ["#BSALT"]}), 200, alt).await;
    let bot = Attrappe::starten(&[("/api/users/7001", 404, KEIN_KONTO)]).await;
    let mut a = Aufbau::neu(pool.clone());
    a.coc_bot = bot.url.clone();
    a.cr_bot = bot.url.clone();
    a.bs_bot = Some(bot.url.clone());
    let app = app(a.zustand()).await;

    let r = senden(&app, get("/api/me/accounts", Some(&keks("7001")))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json(), json!({"coc": [], "cr": [], "bs": []}), "{}", r.text);
    assert_eq!(konten_in_users(&pool, "7001").await, (vec![], vec![], vec![]));
    assert_eq!(bot.anfragen().len(), 3, "jeder Bot wird frisch gefragt");

    // Auch das Profil (für Vize) zeigt die alten Konten nicht mehr.
    person_anlegen(&pool, Person { id: "7002", rolle: Some("COLEADER"), ..Default::default() }).await;
    let r = senden(&app, get("/api/users/7001", Some(&keks("7002")))).await;
    assert!(!r.text.contains("#ALT"), "{} {}", r.status, r.text);
}

/// Ausfall ist etwas anderes: Bot weg → der bisherige Stand bleibt.
#[actix_web::test]
async fn bot_weg_behaelt_die_konten() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "7101", rolle: Some("MEMBER"), coc: &["#A"], cr: &["#C"], bs: &["#B"], ..Default::default() }).await;
    let kaputt = Attrappe::starten(&[("/api/users/7101", 500, "{}")]).await;
    for bot in [TOT.to_string(), kaputt.url.clone()] {
        let mut a = Aufbau::neu(pool.clone());
        a.coc_bot = bot.clone();
        a.cr_bot = bot.clone();
        a.bs_bot = Some(bot.clone());
        let app = app(a.zustand()).await;
        let r = senden(&app, get("/api/me/accounts", Some(&keks("7101")))).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text);
        assert_eq!(
            konten_in_users(&pool, "7101").await,
            (vec!["#A".to_string()], vec!["#C".to_string()], vec!["#B".to_string()]),
            "{bot}"
        );
    }
}

/// Neue Konten aus den Bots kommen an; CR-Konten sind die Vereinigung aus
/// LOST Manager und CR-Bot.
#[actix_web::test]
async fn neue_konten_und_cr_vereinigung() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "7201", rolle: Some("MEMBER"), coc: &["#ALT"], ..Default::default() }).await;
    let coc = Attrappe::starten(&[("/api/users/7201", 200, r##"{"linkedPlayers":["#NEU"],"linkedCrPlayers":["#C1"]}"##)]).await;
    let cr = Attrappe::starten(&[("/api/users/7201", 200, r##"{"linkedPlayers":["#C2","#C1"]}"##)]).await;
    let bs = Attrappe::starten(&[("/api/users/7201", 200, r##"{"linkedPlayers":["#B1"]}"##)]).await;
    let mut a = Aufbau::neu(pool.clone());
    a.coc_bot = coc.url.clone();
    a.cr_bot = cr.url.clone();
    a.bs_bot = Some(bs.url.clone());
    let app = app(a.zustand()).await;
    let r = senden(&app, get("/api/me/accounts", Some(&keks("7201")))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let (c, r_, b) = konten_in_users(&pool, "7201").await;
    assert_eq!(c, vec!["#NEU"]);
    assert_eq!(r_, vec!["#C1", "#C2"]);
    assert_eq!(b, vec!["#B1"]);
    // Die Rechte folgen sofort: der neue Eintrag ist jetzt „der eigene“.
    ablegen(&pool, "coc:upstream:/api/clans/%23AAA/members", &json!([{"tag": "#NEU", "userId": "7201", "totalKickpoints": 1}])).await;
    let r = senden(&app, get("/api/coc/clans/%23AAA/members-lite", Some(&keks("7201")))).await;
    assert_eq!(r.json()[0]["userId"], "7201", "{}", r.text);
}

/// Admin-Sicht auf fremde Konten: dieselbe Abgleichlogik.
#[actix_web::test]
async fn admin_sieht_konten_anderer_und_404_ohne_konten() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "7301", rolle: Some("ADMIN"), admin: true, ..Default::default() }).await;
    let bot = Attrappe::starten(&[("/api/users/7399", 404, KEIN_KONTO)]).await;
    let mut a = Aufbau::neu(pool);
    a.coc_bot = bot.url.clone();
    a.cr_bot = bot.url.clone();
    a.bs_bot = Some(bot.url.clone());
    let app = app(a.zustand()).await;
    let r = senden(&app, get("/api/users/7399/accounts", Some(&keks("7301")))).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text);
}
