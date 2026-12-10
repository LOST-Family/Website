//! Der Schreibweg `/api/{spiel}/manage/{aktion}` über die echte Route: wer
//! handelt, was beim Bot ankommt, was nie ankommt, und was zurückgeht.

use super::umgebung::*;
use actix_web::http::StatusCode;
use serde_json::{Value, json};

async fn aufbau_mit_bots(pool: sqlx::PgPool, bot: &Attrappe, log: Option<&Attrappe>) -> Aufbau {
    let mut a = Aufbau::neu(pool);
    a.coc_bot = bot.url.clone();
    a.cr_bot = bot.url.clone();
    a.bs_bot = Some(bot.url.clone());
    a.log_webhook = log.map(|l| format!("{}/webhook", l.url));
    a
}

/// Die Identität kommt allein aus dem Keks. Ein mitgeschicktes
/// `discordUserId` wird überschrieben, der Rest geht unverändert hinaus — mit
/// dem Token des richtigen Bots, BS-`clanconfig` als `clubconfig`.
#[actix_web::test]
async fn identitaet_aus_dem_keks_und_richtiger_bot() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "5001", rolle: Some("COLEADER"), ..Default::default() }).await;
    let bot = Attrappe::starten(&[
        ("/api/manage/members/add", 200, r#"{"ok":true}"#),
        ("/api/manage/clubconfig", 200, r#"{"ok":"club"}"#),
        ("/api/manage/clanconfig", 200, r#"{"ok":"clan"}"#),
    ])
    .await;
    let app = app(aufbau_mit_bots(pool, &bot, None).await.zustand()).await;
    let k = keks("5001");
    let koerper = json!({"clanTag": "#AAA", "playerTag": "#P", "discordUserId": "999999", "nested": {"discordUserId": "x"}});

    let r = senden(&app, post_json("/api/coc/manage/members/add", Some(&k), &koerper)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.text, r#"{"ok":true}"#);
    let r = senden(&app, post_json("/api/bs/manage/clanconfig", Some(&k), &json!({"clanTag": "#B"}))).await;
    assert_eq!(r.text, r#"{"ok":"club"}"#);
    let r = senden(&app, post_json("/api/cr/manage/clanconfig", Some(&k), &json!({"clanTag": "#C"}))).await;
    assert_eq!(r.text, r#"{"ok":"clan"}"#);

    let g = bot.anfragen();
    assert_eq!(g.len(), 3);
    assert_eq!(g[0].methode, "POST");
    assert_eq!(g[0].pfad, "/api/manage/members/add");
    assert_eq!(g[0].kopf("authorization").as_deref(), Some("Bearer coc-bot-token"));
    let angekommen: Value = serde_json::from_str(&g[0].koerper).unwrap();
    let mut erwartet = koerper.clone();
    erwartet["discordUserId"] = json!("5001");
    assert_eq!(angekommen, erwartet);
    assert_eq!(g[1].kopf("authorization").as_deref(), Some("Bearer bs-bot-token"));
    assert_eq!(g[2].kopf("authorization").as_deref(), Some("Bearer cr-bot-token"));
    assert!(g.iter().all(|a| serde_json::from_str::<Value>(&a.koerper).unwrap()["discordUserId"] == "5001"));
}

/// Die Website entscheidet nichts über Rechte — auch ein Angemeldeter ohne
/// Clan kommt bis zum Bot, und dessen 403 samt Begründung geht unverändert
/// zurück.
#[actix_web::test]
async fn bot_entscheidet_und_seine_antwort_geht_unveraendert_zurueck() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "5101", rolle: Some("NOTINCLAN"), ..Default::default() }).await;
    let bot = Attrappe::starten(&[
        ("/api/manage/kickpoints/add", 403, r#"{"error":"Du bist in LOST 3 kein Vize"}"#),
        ("/api/manage/roster/eintragen", 409, r#"{"error":"Stand veraltet"}"#),
        ("/api/manage/members/remove", 500, r#"{"error":"kaputt"}"#),
    ])
    .await;
    let app = app(aufbau_mit_bots(pool, &bot, None).await.zustand()).await;
    let k = keks("5101");
    for (aktion, status, text) in [
        ("kickpoints/add", StatusCode::FORBIDDEN, r#"{"error":"Du bist in LOST 3 kein Vize"}"#),
        ("roster/eintragen", StatusCode::CONFLICT, r#"{"error":"Stand veraltet"}"#),
        ("members/remove", StatusCode::INTERNAL_SERVER_ERROR, r#"{"error":"kaputt"}"#),
    ] {
        let r = senden(&app, post_json(&format!("/api/coc/manage/{aktion}"), Some(&k), &json!({}))).await;
        assert_eq!(r.status, status, "{aktion}");
        assert_eq!(r.text, text);
        assert_eq!(r.koepfe.get("content-type").unwrap(), "application/json");
    }
}

/// Was nicht auf der Positivliste steht, erreicht den Bot nie — auch nicht
/// über Umwege in der Schreibweise.
#[actix_web::test]
async fn nicht_freigegebenes_kommt_nie_beim_bot_an() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "5201", rolle: Some("LEADER"), admin: true, ..Default::default() }).await;
    let bot = Attrappe::starten(&[]).await;
    let app = app(aufbau_mit_bots(pool, &bot, None).await.zustand()).await;
    let k = keks("5201");
    for aktion in [
        "restart",
        "verify",
        "MEMBERS/ADD",
        "members/add/",
        "members/add/../../restart",
        "..%2Frestart",
        "members",
        "kickpoints",
        "members/add%00",
    ] {
        let r = senden(&app, post_json(&format!("/api/coc/manage/{aktion}"), Some(&k), &json!({}))).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{aktion}: {}", r.text);
    }
    // Aufstellung gibt es nur bei CoC
    for spiel in ["cr", "bs"] {
        for aktion in ["roster/eintragen", "f2pcwl/hinzufuegen", "spieler/suche"] {
            let r = senden(&app, post_json(&format!("/api/{spiel}/manage/{aktion}"), Some(&k), &json!({}))).await;
            assert_eq!(r.status, StatusCode::NOT_FOUND, "{spiel}/{aktion}");
        }
    }
    // Unbekanntes Spiel
    let r = senden(&app, post_json("/api/xyz/manage/members/add", Some(&k), &json!({}))).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert!(bot.anfragen().is_empty(), "{:?}", bot.anfragen());

    // Prozentkodierter Schrägstrich: actix dekodiert vor dem Vergleich, es
    // kommt also genau die freigegebene Aktion an — nichts anderes.
    let r = senden(&app, post_json("/api/coc/manage/members%2Fadd", Some(&k), &json!({}))).await;
    let g = bot.anfragen();
    assert!(g.is_empty() || (g.len() == 1 && g[0].pfad == "/api/manage/members/add"), "{} {g:?}", r.status);
}

/// Nur JSON-Objekte. Ein Formular einer fremden Seite (text/plain,
/// x-www-form-urlencoded) kommt nicht durch — das ist neben SameSite=Lax der
/// CSRF-Schutz des Schreibwegs.
#[actix_web::test]
async fn nur_json_objekte_kommen_durch() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "5301", rolle: Some("LEADER"), ..Default::default() }).await;
    let bot = Attrappe::starten(&[]).await;
    let app = app(aufbau_mit_bots(pool, &bot, None).await.zustand()).await;
    let k = keks("5301");
    for koerper in [json!([1, 2]), json!("text"), json!(3), json!(null)] {
        let r = senden(&app, post_json("/api/coc/manage/members/add", Some(&k), &koerper)).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{koerper}");
    }
    for (art, inhalt) in [
        ("text/plain", r##"{"clanTag":"#A"}"##),
        ("application/x-www-form-urlencoded", "clanTag=%23A"),
        ("multipart/form-data; boundary=x", "--x--"),
        ("application/json", "{kaputt"),
    ] {
        let a = actix_web::test::TestRequest::post()
            .uri("/api/coc/manage/members/add")
            .insert_header(("Content-Type", art))
            .cookie(actix_web::cookie::Cookie::new("auth_token", k.clone()))
            .set_payload(inhalt);
        let r = senden(&app, a).await;
        // 400 oder 415 — Hauptsache abgewiesen und nicht weitergereicht.
        assert!(r.status.is_client_error(), "{art}: {}", r.status);
    }
    assert!(bot.anfragen().is_empty());
}

/// Fehlerpfade: Bot weg → 502 ohne interne Adresse; BS ohne Einrichtung → 503.
#[actix_web::test]
async fn bot_weg_und_bs_nicht_eingerichtet() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "5401", rolle: Some("LEADER"), ..Default::default() }).await;
    let log = Attrappe::starten(&[("/webhook", 204, "")]).await;
    let mut a = Aufbau::neu(pool);
    a.bs_bot = None;
    a.log_webhook = Some(format!("{}/webhook", log.url));
    let app = app(a.zustand()).await;
    let k = keks("5401");
    for aktion in ["members/add", "roster/uebersicht"] {
        let r = senden(&app, post_json(&format!("/api/coc/manage/{aktion}"), Some(&k), &json!({}))).await;
        assert_eq!(r.status, StatusCode::BAD_GATEWAY, "{aktion}");
        assert!(!r.text.contains("127.0.0.1") && !r.text.contains(":9"), "{}", r.text);
    }
    let r = senden(&app, post_json("/api/bs/manage/members/add", Some(&k), &json!({}))).await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE);
    // Protokoll: die gescheiterte Schreibaktion ja, die Leseaktion nicht.
    let g = log.anfragen();
    assert_eq!(g.len(), 1, "{g:?}");
    assert!(g[0].koerper.contains("Bot nicht erreichbar"), "{}", g[0].koerper);
}

/// Protokoll: jede Schreibaktion genau einmal, Leseaktionen nie, niemand
/// wird angepingt, `discordUserId`/Token-Felder stehen nicht in den Angaben.
#[actix_web::test]
async fn protokoll_schreibt_nur_schreibaktionen_ohne_ping_und_ohne_token() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "5501", rolle: Some("COLEADER"), ..Default::default() }).await;
    let bot = Attrappe::starten(&[
        ("/api/manage/kickpoints/add", 200, "{}"),
        ("/api/manage/roster/uebersicht", 200, "[]"),
        ("/api/manage/spieler/suche", 200, "[]"),
        ("/api/manage/members/edit", 403, r#"{"error":"nein"}"#),
    ])
    .await;
    let log = Attrappe::starten(&[("/webhook", 204, "")]).await;
    let app = app(aufbau_mit_bots(pool, &bot, Some(&log)).await.zustand()).await;
    let k = keks("5501");
    let lang = "ä".repeat(3000);
    senden(&app, post_json("/api/coc/manage/kickpoints/add", Some(&k), &json!({"playerTag": "#P", "token": "geheim-1", "apiToken": "geheim-2", "password": "geheim-3", "grund": "@everyone", "lang": lang}))).await;
    senden(&app, post_json("/api/coc/manage/roster/uebersicht", Some(&k), &json!({}))).await;
    senden(&app, post_json("/api/coc/manage/spieler/suche", Some(&k), &json!({"q": "x"}))).await;
    senden(&app, post_json("/api/coc/manage/members/edit", Some(&k), &json!({}))).await;
    let g = log.anfragen();
    assert_eq!(g.len(), 2, "{g:?}");
    let eins: Value = serde_json::from_str(&g[0].koerper).unwrap();
    assert_eq!(eins["allowed_mentions"], json!({"parse": []}));
    let text = g[0].koerper.clone();
    assert!(!text.contains("geheim-"), "{text}");
    assert!(text.contains("<@5501> (5501)"));
    assert!(text.contains("200 erledigt"));
    let angaben = eins["embeds"][0]["fields"][2]["value"].as_str().unwrap();
    assert!(angaben.chars().count() <= 1001, "Discord nimmt höchstens 1024 Zeichen");
    assert!(g[1].koerper.contains("403 — der Bot hat die Rechte verweigert"), "{}", g[1].koerper);
}
