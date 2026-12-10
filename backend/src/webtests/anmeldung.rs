//! Anmeldung und Sitzung: wer als angemeldet gilt, mit welchem Rang, und
//! was ein kaputter, fremder oder abgelaufener Keks bewirkt.

use super::umgebung::*;
use actix_web::http::StatusCode;
use serde_json::json;

/// Alle Wege, die `AuthenticatedUser` verlangen. Ohne Keks: 401, und zwar
/// bevor irgendetwas anderes passiert (kein Bot-Aufruf, keine Datenbank).
const PFLICHT_GET: &[&str] = &[
    "/auth/me",
    "/api/me/accounts",
    "/api/users/123/accounts",
    "/api/coc/clans/%23AAA/kickpoint-reasons",
    "/api/cr/clans/%23AAA/kickpoint-reasons",
    "/api/bs/clans/%23AAA/kickpoint-reasons",
    "/api/coc/clans/%23AAA/listeningevents",
    "/api/guild/channels",
    "/api/admin/status",
    "/api/admin/latency",
    "/api/tickets/guilds",
    "/api/tickets/stats",
    "/api/tickets/panels",
    "/api/tickets/legacy",
    "/api/tickets",
    "/api/tickets/42",
    "/api/tickets/verwaltung/guilds",
    "/api/tickets/verwaltung",
];

#[actix_web::test]
async fn ohne_keks_401_auf_allen_pflichtwegen_und_kein_bot_wird_gefragt() {
    let bot = Attrappe::starten(&[]).await;
    let mut a = Aufbau::neu(tote_db());
    a.coc_bot = bot.url.clone();
    a.cr_bot = bot.url.clone();
    a.bs_bot = Some(bot.url.clone());
    a.ticket_bot = Some(bot.url.clone());
    let app = app(a.zustand()).await;
    for pfad in PFLICHT_GET {
        let r = senden(&app, get(pfad, None)).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{pfad}: {}", r.text);
    }
    for pfad in [
        "/api/coc/manage/members/add",
        "/api/tickets/verwaltung/panel/setzen",
    ] {
        let r = senden(&app, post_json(pfad, None, &json!({}))).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{pfad}: {}", r.text);
    }
    // CR-Clanführung: eigene Prüfung im Handler, gleiche Antwort.
    let r = senden(&app, get("/api/cr/coleaders", None)).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert!(bot.anfragen().is_empty(), "{:?}", bot.anfragen());
}

/// Kekse, die nicht von uns stammen oder nicht mehr gelten. Alle scheitern an
/// der Signatur- bzw. Zeitprüfung, noch bevor die Datenbank gefragt wird.
#[actix_web::test]
async fn kaputte_kekse_gelten_nicht() {
    let app = app(Aufbau::neu(tote_db()).zustand()).await;
    let id = "1000";
    let fremd = keks_mit(id, Some("ADMIN"), jetzt() + 3600, "anderes-geheimnis");
    // Über die 60 s Kulanz von jsonwebtoken hinaus abgelaufen.
    let abgelaufen = keks_mit(id, Some("ADMIN"), jetzt() - 120, GEHEIMNIS);
    // alg=none mit sonst gültigem Inhalt
    let kopf = "eyJhbGciOiJub25lIiwidHlwIjoiSldUIn0";
    let inhalt = keks_mit(id, Some("ADMIN"), jetzt() + 3600, GEHEIMNIS);
    let rumpf = inhalt.split('.').nth(1).unwrap();
    let ohne_alg = format!("{kopf}.{rumpf}.");
    // Echter Keks, Rolle im Inhalt nachträglich verändert
    let echt = keks_mit(id, Some("MEMBER"), jetzt() + 3600, GEHEIMNIS);
    let teile: Vec<&str> = echt.split('.').collect();
    let admin_rumpf = keks_mit(id, Some("ADMIN"), jetzt() + 3600, "x");
    let getauscht = format!(
        "{}.{}.{}",
        teile[0],
        admin_rumpf.split('.').nth(1).unwrap(),
        teile[2]
    );
    for (wie, k) in [
        ("fremdes Geheimnis", fremd),
        ("abgelaufen", abgelaufen),
        ("alg none", ohne_alg),
        ("Inhalt getauscht", getauscht),
        ("Unsinn", "abc".to_string()),
        ("leer", String::new()),
    ] {
        for pfad in ["/api/admin/status", "/auth/me"] {
            let r = senden(&app, get(pfad, Some(&k))).await;
            assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{wie} auf {pfad}: {}", r.text);
        }
    }
}

/// Auf öffentlichen Wegen macht ein kaputter Keks den Besucher anonym — kein
/// 401 (sonst sähe ein Besucher mit altem Keks die Startseite nicht mehr),
/// aber auch keine Rechte aus dem kaputten Inhalt.
#[actix_web::test]
async fn kaputter_keks_auf_oeffentlichem_weg_heisst_anonym() {
    let pool = db_oder_raus!();
    ablegen(
        &pool,
        "coc:upstream:/api/clans",
        &json!([{"tag": "#AAA", "name": "LOST", "maxKickpoints": 9, "kickpointReasons": ["x"]}]),
    )
    .await;
    let app = app(Aufbau::neu(pool).zustand()).await;
    let fremd = keks_mit("1", Some("ADMIN"), jetzt() + 3600, "anderes-geheimnis");
    let r = senden(&app, get("/api/coc/clans", Some(&fremd))).await;
    assert_eq!(r.status, StatusCode::OK);
    let clan = &r.json()[0];
    assert_eq!(clan["name"], "LOST");
    assert!(clan.get("maxKickpoints").is_none(), "{}", r.text);
    assert!(clan.get("kickpointReasons").is_none(), "{}", r.text);
}

/// Der Rang kommt bei jeder Anfrage aus `users`, nicht aus dem Token: ein
/// Token, das „ADMIN“ behauptet, nützt einem Mitglied nichts, und ein Admin
/// braucht keinen neuen Keks, um Admin zu sein.
#[actix_web::test]
async fn rang_kommt_aus_der_datenbank_nicht_aus_dem_token() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "2001", rolle: Some("MEMBER"), ..Default::default() }).await;
    person_anlegen(&pool, Person { id: "2002", rolle: Some("MEMBER"), admin: true, ..Default::default() }).await;
    let app = app(Aufbau::neu(pool).zustand()).await;

    let behauptet = keks_mit("2001", Some("ADMIN"), jetzt() + 3600, GEHEIMNIS);
    let r = senden(&app, get("/api/admin/status", Some(&behauptet))).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.text);

    let bescheiden = keks_mit("2002", Some("NOTINCLAN"), jetzt() + 3600, GEHEIMNIS);
    let r = senden(&app, get("/api/admin/status", Some(&bescheiden))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
}

/// Herabstufen wirkt mit der nächsten Anfrage, ohne neue Anmeldung.
#[actix_web::test]
async fn herabstufung_wirkt_sofort() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "2101", rolle: Some("COLEADER"), admin: true, ..Default::default() }).await;
    let app = app(Aufbau::neu(pool.clone()).zustand()).await;
    let k = keks("2101");
    assert_eq!(senden(&app, get("/api/admin/latency", Some(&k))).await.status, StatusCode::OK);
    sqlx::query("UPDATE users SET is_admin = false WHERE discord_id = '2101'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        senden(&app, get("/api/admin/latency", Some(&k))).await.status,
        StatusCode::FORBIDDEN
    );
    // Vize bleibt er: die Kanalliste (ab Vize) geht weiter bis zum Bot.
    sqlx::query("UPDATE users SET highest_role = 'MEMBER' WHERE discord_id = '2101'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        senden(&app, get("/api/guild/channels", Some(&k))).await.status,
        StatusCode::FORBIDDEN
    );
}

/// Ohne Zeile in `users` darf der Token keinen Rang mitbringen. Heute (main)
/// gilt in dem Fall die Rolle aus dem Token weiter — bis zu 7 Tage nach einem
/// Entzug, wenn die Zeile gelöscht wurde. Behoben im Branch `audit-20261210`
/// (6293eac, „fehlende users-Zeile ließ die Token-Rolle stehen“); der Test
/// läuft nach dem Zusammenführen mit.
#[actix_web::test]
#[ignore = "Fehler auf main, behoben in audit-20261210 (6293eac)"]
async fn ohne_users_zeile_kein_rang_aus_dem_token() {
    let pool = db_oder_raus!();
    let app = app(Aufbau::neu(pool).zustand()).await;
    let k = keks_mit("2201", Some("ADMIN"), jetzt() + 3600, GEHEIMNIS);
    let r = senden(&app, get("/api/admin/status", Some(&k))).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.text);
}

#[actix_web::test]
async fn auth_me_liefert_den_datenbankstand() {
    let pool = db_oder_raus!();
    person_anlegen(
        &pool,
        Person { id: "2301", rolle: Some("ELDER"), coc: &["#P1"], cr: &["#C1"], bs: &["#B1"], ..Default::default() },
    )
    .await;
    let app = app(Aufbau::neu(pool).zustand()).await;
    let r = senden(&app, get("/auth/me", Some(&keks("2301")))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let j = r.json();
    assert_eq!(j["discord_id"], "2301");
    assert_eq!(j["highest_role"], "ELDER");
    assert_eq!(j["is_admin"], false);
    assert_eq!(j["linked_players"], json!(["#P1"]));
    assert_eq!(j["linked_cr_players"], json!(["#C1"]));
    assert_eq!(j["linked_bs_players"], json!(["#B1"]));

    // Gültiger Keks, aber niemand dahinter
    let r = senden(&app, get("/auth/me", Some(&keks("2399")))).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

/// Kaputte Kontenlisten in `users` (etwa von Hand gepflegt) dürfen die
/// Anmeldung nicht kippen: dann eben keine verknüpften Konten.
#[actix_web::test]
async fn kaputte_kontenliste_in_users_heisst_keine_konten() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "2401", rolle: Some("MEMBER"), ..Default::default() }).await;
    sqlx::query("UPDATE users SET linked_players = 'kein json', linked_cr_players = NULL WHERE discord_id = '2401'")
        .execute(&pool)
        .await
        .unwrap();
    let app = app(Aufbau::neu(pool).zustand()).await;
    let r = senden(&app, get("/auth/me", Some(&keks("2401")))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json()["linked_players"], json!([]));
    assert_eq!(r.json()["linked_cr_players"], json!([]));
}

/// Abmelden löscht den Keks mit denselben Angaben, mit denen er gesetzt wurde
/// (sonst legt der Browser einen zweiten daneben und der alte bleibt).
#[actix_web::test]
async fn abmelden_loescht_den_keks_passend() {
    let app = app(Aufbau::neu(tote_db()).zustand()).await;
    let r = senden(&app, actix_web::test::TestRequest::post().uri("/auth/logout")).await;
    assert_eq!(r.status, StatusCode::OK);
    let gesetzt = r.koepfe.get("set-cookie").unwrap().to_str().unwrap().to_string();
    let k = actix_web::cookie::Cookie::parse(gesetzt.clone()).unwrap();
    assert_eq!(k.name(), "auth_token");
    assert_eq!(k.value(), "");
    assert_eq!(k.path(), Some("/"));
    assert_eq!(k.secure(), Some(true), "Website läuft über https: {gesetzt}");
    assert_eq!(k.http_only(), Some(true));
    assert_eq!(k.same_site(), Some(actix_web::cookie::SameSite::Lax));
    assert_eq!(k.max_age(), Some(actix_web::cookie::time::Duration::ZERO));
    // Abmelden per GET (etwa über ein eingebettetes Bild) gibt es nicht.
    let r = senden(&app, get("/auth/logout", None)).await;
    assert_ne!(r.status, StatusCode::OK);
}

/// Profil: nur das eigene, außer ab Vize.
#[actix_web::test]
async fn fremdes_profil_nur_ab_vize() {
    let pool = db_oder_raus!();
    for (id, rolle) in [("2501", "MEMBER"), ("2502", "ELDER"), ("2503", "COLEADER"), ("2504", "COPRESIDENT")] {
        person_anlegen(&pool, Person { id, rolle: Some(rolle), ..Default::default() }).await;
    }
    let antwort = r##"{"highestRole":"MEMBER","linkedPlayers":["#P9"],"admin":false,"nickname":"Neun"}"##;
    let bot = Attrappe::starten(&[("/api/users/2509", 200, antwort)]).await;
    let mut a = Aufbau::neu(pool);
    a.coc_bot = bot.url.clone();
    let app = app(a.zustand()).await;

    for (wer, erwartet) in [
        ("2501", StatusCode::FORBIDDEN),
        ("2502", StatusCode::FORBIDDEN),
        ("2503", StatusCode::OK),
        ("2504", StatusCode::OK),
    ] {
        let r = senden(&app, get("/api/users/2509", Some(&keks(wer)))).await;
        assert_eq!(r.status, erwartet, "{wer}: {}", r.text);
    }
    let r = senden(&app, get("/api/users/2509", None)).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    // Abgewiesene haben den Bot nie erreicht: nur die zwei Vize-Abrufe.
    let angekommen = bot.anfragen();
    assert_eq!(angekommen.len(), 2, "{angekommen:?}");
    assert!(angekommen.iter().all(|g| g.kopf("authorization").as_deref() == Some("Bearer coc-bot-token")));

    // Das eigene Profil sieht jeder.
    let r = senden(&app, get("/api/users/2501", Some(&keks("2501")))).await;
    assert_ne!(r.status, StatusCode::FORBIDDEN);
}
