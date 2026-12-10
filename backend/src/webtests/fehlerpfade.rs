//! Fehlerpfade der API: leerer Zwischenspeicher, Datenbank weg, Bot weg,
//! Supercell weg, unerwartete Daten. Erwartet wird jeweils eine klare
//! Antwort ohne interne Einzelheiten — und nie ein Absturz.

use super::umgebung::*;
use actix_web::http::StatusCode;
use serde_json::json;

fn verraet_nichts(text: &str) {
    for innen in ["127.0.0.1", "postgres", "Bearer", "token", "sqlx", "panicked"] {
        assert!(!text.contains(innen), "Antwort verrät {innen}: {text}");
    }
}

/// Noch nichts im Speicher (frisch gestartet): 503 mit Satz, kein 500.
#[actix_web::test]
async fn leerer_speicher_gibt_503() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "6001", rolle: Some("COLEADER"), ..Default::default() }).await;
    let app = app(Aufbau::neu(pool).zustand()).await;
    for pfad in [
        "/api/coc/clans",
        "/api/cr/clans",
        "/api/bs/clans",
        "/api/coc/clans/%23AAA/members-lite",
        "/api/coc/clans/%23AAA/war-members",
        "/api/coc/clans/%23AAA/kickpoint-reasons",
        "/api/cr/coleaders",
    ] {
        let r = senden(&app, get(pfad, Some(&keks("6001")))).await;
        assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{pfad}: {}", r.text);
        assert!(r.json()["error"].is_string());
    }
    // /api/guild: ebenfalls 503
    let r = senden(&app, get("/api/guild", None)).await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE);
    // Konfiguration ohne Speicher: 404 mit Satz
    let r = senden(&app, get("/api/coc/clans/%23AAA/config", Some(&keks("6001")))).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

/// Datenbank weg: öffentliche Wege antworten 500/503 ohne Einzelheiten,
/// niemand wird dadurch angemeldet oder bekommt Rechte.
#[actix_web::test]
async fn datenbank_weg() {
    let app = app(Aufbau::neu(tote_db()).zustand()).await;
    for (pfad, soll) in [
        ("/api/coc/clans", StatusCode::INTERNAL_SERVER_ERROR),
        ("/api/coc/clans/%23AAA/members-lite", StatusCode::INTERNAL_SERVER_ERROR),
        ("/api/sideclans", StatusCode::INTERNAL_SERVER_ERROR),
        ("/api/guild", StatusCode::SERVICE_UNAVAILABLE),
    ] {
        let r = senden(&app, get(pfad, None)).await;
        assert_eq!(r.status, soll, "{pfad}: {}", r.text);
        verraet_nichts(&r.text);
    }
    // Gültiger Keks ohne Rang: auch bei toter Datenbank kein Rang
    let r = senden(&app, get("/api/admin/status", Some(&keks("6101")))).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = senden(&app, get("/auth/me", Some(&keks("6101")))).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

/// Datenbank weg und ein Keks, der aus Admin-Zeiten „ADMIN“ trägt: auf main
/// gilt dann die Token-Rolle. Behoben in `audit-20261210` (6293eac:
/// „keine Zeile, auch Datenbank weg, heißt keine Rolle“).
#[actix_web::test]
#[ignore = "Fehler auf main, behoben in audit-20261210 (6293eac)"]
async fn datenbank_weg_gibt_keine_rolle_aus_dem_token() {
    let app = app(Aufbau::neu(tote_db()).zustand()).await;
    let k = keks_mit("6201", Some("ADMIN"), jetzt() + 3600, GEHEIMNIS);
    let r = senden(&app, get("/api/admin/latency", Some(&k))).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.text);
}

/// Bot weg oder kaputt: Wege, die ihn direkt fragen, sagen 502 mit Satz.
#[actix_web::test]
async fn bot_weg_gibt_502() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "6301", rolle: Some("COLEADER"), ..Default::default() }).await;
    let kaputt = Attrappe::starten(&[
        ("/api/guild/channels", 500, r#"{"stack":"java.lang.NullPointerException"}"#),
        ("/api/clans/%23AAA/listeningevents", 500, "oops"),
    ])
    .await;
    for bot in [TOT.to_string(), kaputt.url.clone()] {
        let mut a = Aufbau::neu(pool.clone());
        a.coc_bot = bot.clone();
        let app = app(a.zustand()).await;
        for pfad in ["/api/guild/channels", "/api/coc/clans/%23AAA/listeningevents"] {
            let r = senden(&app, get(pfad, Some(&keks("6301")))).await;
            assert_eq!(r.status, StatusCode::BAD_GATEWAY, "{bot} {pfad}: {}", r.text);
            assert_eq!(r.json()["error"], "Der Bot ist gerade nicht erreichbar");
            assert!(!r.text.contains("NullPointer"));
        }
    }
}

/// Bot weg, Speicher abgelaufen: lieber der alte Stand als gar nichts.
#[actix_web::test]
async fn abgelaufener_speicher_hilft_wenn_der_bot_weg_ist() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "6401", rolle: Some("COLEADER"), ..Default::default() }).await;
    let alt = jetzt() - 86_400;
    ablegen_mit(&pool, "coc:upstream:/api/players/%23ALT", &json!({"tag": "#ALT", "totalKickpoints": 7, "activeKickpoints": [{"amount": 7}]}), 200, alt).await;
    ablegen_mit(&pool, "coc:supercell:/players/%23ALT", &json!({"tag": "#ALT", "name": "Alt", "clan": {"tag": "#AAA"}}), 200, alt).await;
    let app = app(Aufbau::neu(pool).zustand()).await;
    let r = senden(&app, get("/api/coc/players/%23ALT/kickpoints", Some(&keks("6401")))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json()["activeSum"], 7);
    let r = senden(&app, get("/api/coc/players/%23ALT", None)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json()["name"], "Alt");
}

/// Unbekannter Spieler/Clan, Supercell und Bot weg, nichts im Speicher: 404.
#[actix_web::test]
async fn unbekanntes_ohne_quelle_gibt_404() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "6501", rolle: Some("COLEADER"), ..Default::default() }).await;
    let app = app(Aufbau::neu(pool).zustand()).await;
    let k = keks("6501");
    for pfad in [
        "/api/coc/players/%23GIBTSNICHT",
        "/api/coc/players/%23GIBTSNICHT/kickpoints",
        "/api/coc/players/%23GIBTSNICHT/kickpoints/details",
        "/api/coc/players/%23GIBTSNICHT/identity",
        "/api/coc/clans/%23GIBTSNICHT",
        "/api/cr/clans/%23GIBTSNICHT",
    ] {
        let r = senden(&app, get(pfad, Some(&k))).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{pfad}: {}", r.text);
    }
    // Mitgliederliste ohne Quellen: leer, aber kein Fehler
    let r = senden(&app, get("/api/coc/clans/%23GIBTSNICHT/members", Some(&k))).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json(), json!([]));
}

/// Brawl Stars ohne eingerichteten Bot: alle BS-Wege 503 mit Satz, ohne
/// irgendwo eine leere Adresse anzurufen.
#[actix_web::test]
async fn brawl_stars_ohne_bot_gibt_503() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "6601", rolle: Some("COLEADER"), ..Default::default() }).await;
    let mut a = Aufbau::neu(pool);
    a.bs_bot = None;
    let app = app(a.zustand()).await;
    for weg in ["clans", "clans/%23B", "clans/%23B/config", "clans/%23B/members", "clans/%23B/members-lite", "clans/%23B/kickpoint-reasons", "players/%23P", "players/%23P/identity", "players/%23P/kickpoints", "players/%23P/kickpoints/details"] {
        let r = senden(&app, get(&format!("/api/bs/{weg}"), Some(&keks("6601")))).await;
        assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{weg}: {}", r.text);
    }
}

/// Unerwartete Formen im Speicher (Objekt statt Liste, kein JSON, falsche
/// Typen) dürfen keinen Absturz und kein Durchsickern auslösen.
#[actix_web::test]
async fn unerwartete_daten_im_speicher() {
    let pool = db_oder_raus!();
    ablegen(&pool, "coc:upstream:/api/clans", &json!({"kein": "array"})).await;
    ablegen(&pool, "coc:upstream:/api/clans/%23AAA/members", &json!([1, "x", null, {"tag": 5, "userId": "geheim-id"}])).await;
    ablegen(&pool, "coc:upstream:/api/players/%23KAPUTT", &json!({"tag": "#KAPUTT", "totalKickpoints": "viele", "activeKickpoints": "keine liste"})).await;
    ablegen(&pool, "coc:supercell:/players/%23KAPUTT", &json!({"tag": "#KAPUTT", "clan": {"tag": 12}})).await;
    let app = app(Aufbau::neu(pool).zustand()).await;
    let r = senden(&app, get("/api/coc/clans", None)).await;
    assert_eq!(r.status, StatusCode::OK);
    let r = senden(&app, get("/api/coc/clans/%23AAA/members-lite", None)).await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(!r.text.contains("geheim-id"), "{}", r.text);
    let r = senden(&app, get("/api/coc/players/%23KAPUTT", None)).await;
    assert_eq!(r.status, StatusCode::OK);
    let r = senden(&app, get("/api/coc/players/%23KAPUTT/kickpoints", None)).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
}

/// Discord-ID in der Adresse: nur Ziffern gehen an die Bots. Auf main geht
/// `/api/users/{id}` ungeprüft in die Bot-Adresse (ein Vize konnte so z. B.
/// `..%2Fguild` anfragen). Behoben in `audit-20261210` (5bd267d).
#[actix_web::test]
#[ignore = "Fehler auf main, behoben in audit-20261210 (5bd267d)"]
async fn nutzer_id_nur_ziffern() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "6701", rolle: Some("COLEADER"), ..Default::default() }).await;
    let bot = Attrappe::starten(&[]).await;
    let mut a = Aufbau::neu(pool);
    a.coc_bot = bot.url.clone();
    a.cr_bot = bot.url.clone();
    a.bs_bot = Some(bot.url.clone());
    let app = app(a.zustand()).await;
    for id in ["..%2Fguild", "1%3Fx%3D1", "abc"] {
        let r = senden(&app, get(&format!("/api/users/{id}"), Some(&keks("6701")))).await;
        assert!(r.status.is_client_error(), "{id}: {}", r.status);
    }
    assert!(bot.anfragen().is_empty(), "{:?}", bot.anfragen());
}
