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

// ---------------------------------------------------------------------------
// Der ganze Anmeldeweg: Login → Discord (Attrappe) → Callback → Bots → users
// und Keks. Hier entsteht der Rang, auf dem alle anderen Prüfungen stehen.
// ---------------------------------------------------------------------------

struct Anmeldung {
    status: StatusCode,
    ziel: Option<String>,
    keks: Option<actix_web::cookie::Cookie<'static>>,
}

/// Einmal komplett anmelden: state holen, mit passendem state-Keks zurück.
async fn anmelden(a: &mut Aufbau, discord_id: &str, bots: (&str, &str, Option<&str>)) -> Anmeldung {
    let zugang = format!("zugang-{}", eindeutig());
    discord().nutzer(
        &zugang,
        &json!({"id": discord_id, "username": "probe", "avatar": null, "global_name": "Probe", "discriminator": "0"}),
    );
    let antwort = format!(r#"{{"access_token":"{zugang}","token_type":"bearer"}}"#);
    let token = Attrappe::starten(&[("/token", 200, Box::leak(antwort.into_boxed_str()))]).await;
    a.oauth_token = format!("{}/token", token.url);
    a.coc_bot = bots.0.to_string();
    a.cr_bot = bots.1.to_string();
    a.bs_bot = bots.2.map(str::to_string);
    let app = app(a.zustand()).await;

    let r = senden(&app, get("/auth/discord/login", None)).await;
    let ort = r.koepfe.get("location").unwrap().to_str().unwrap().to_string();
    let state = ort.split("state=").nth(1).unwrap().split('&').next().unwrap().to_string();
    let anfrage = actix_web::test::TestRequest::get()
        .uri(&format!("/auth/discord/callback?code=probe-code&state={state}"))
        .cookie(actix_web::cookie::Cookie::new("oauth_state", state.clone()));
    let r = senden(&app, anfrage).await;
    let keks = r
        .koepfe
        .get_all("set-cookie")
        .filter_map(|v| actix_web::cookie::Cookie::parse(v.to_str().unwrap().to_string()).ok())
        .find(|k| k.name() == "auth_token" && !k.value().is_empty());
    Anmeldung {
        status: r.status,
        ziel: r.koepfe.get("location").map(|v| v.to_str().unwrap().to_string()),
        keks,
    }
}

fn claims_aus(keks: &str) -> crate::auth::Claims {
    jsonwebtoken::decode::<crate::auth::Claims>(
        keks,
        &jsonwebtoken::DecodingKey::from_secret(GEHEIMNIS.as_bytes()).unwrap(),
        &jsonwebtoken::Validation::default(),
    )
    .unwrap()
    .claims
}

async fn stand(pool: &sqlx::PgPool, id: &str) -> Option<(Option<String>, bool, String, String, String)> {
    sqlx::query_as(
        "SELECT highest_role, is_admin, linked_players, linked_cr_players, linked_bs_players FROM users WHERE discord_id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .unwrap()
}

/// Höchster Rang über alle drei Bots, Konten getrennt nach Spiel, Keks mit
/// sicheren Angaben, Weiterleitung auf die Website.
#[actix_web::test]
async fn anmeldung_nimmt_den_hoechsten_rang_aller_bots() {
    let pool = db_oder_raus!();
    let coc = Attrappe::starten(&[("/api/users/8001", 200, r##"{"highestRole":"ELDER","linkedPlayers":["#COC"],"linkedCrPlayers":["#CR1"],"admin":false,"nickname":"Spitz"}"##)]).await;
    let cr = Attrappe::starten(&[("/api/users/8001", 200, r##"{"highestRole":"MEMBER","linkedPlayers":["#CR2"],"admin":false}"##)]).await;
    let bs = Attrappe::starten(&[("/api/users/8001", 200, r##"{"highestRole":"COPRESIDENT","linkedPlayers":["#BS1"],"admin":false}"##)]).await;
    let mut a = Aufbau::neu(pool.clone());
    let an = anmelden(&mut a, "8001", (&coc.url, &cr.url, Some(&bs.url))).await;
    assert_eq!(an.status, StatusCode::FOUND);
    assert_eq!(an.ziel.as_deref(), Some("https://lost-family.example"));
    let k = an.keks.expect("kein Anmeldekeks");
    assert_eq!(k.path(), Some("/"));
    assert_eq!(k.secure(), Some(true));
    assert_eq!(k.http_only(), Some(true));
    assert_eq!(k.same_site(), Some(actix_web::cookie::SameSite::Lax));
    let c = claims_aus(k.value());
    assert_eq!(c.sub, "8001");
    assert_eq!(c.role.as_deref(), Some("COPRESIDENT"));
    let s = stand(&pool, "8001").await.unwrap();
    assert_eq!(s.0.as_deref(), Some("COPRESIDENT"));
    assert!(!s.1);
    assert_eq!(serde_json::from_str::<Vec<String>>(&s.2).unwrap(), vec!["#COC"]);
    assert_eq!(serde_json::from_str::<Vec<String>>(&s.3).unwrap(), vec!["#CR1", "#CR2"]);
    assert_eq!(serde_json::from_str::<Vec<String>>(&s.4).unwrap(), vec!["#BS1"]);
    // Jeder Bot mit seinem eigenen Token gefragt
    assert_eq!(coc.anfragen()[0].kopf("authorization").as_deref(), Some("Bearer coc-bot-token"));
    assert_eq!(bs.anfragen()[0].kopf("authorization").as_deref(), Some("Bearer bs-bot-token"));
    // Mit dem Keks ist man angemeldet
    let app = app(a.zustand()).await;
    let r = senden(&app, get("/auth/me", Some(k.value()))).await;
    assert_eq!(r.json()["highest_role"], "COPRESIDENT");
}

/// Admin bei irgendeinem Bot heißt Website-Admin.
#[actix_web::test]
async fn admin_bei_einem_bot_reicht() {
    let pool = db_oder_raus!();
    let nein = Attrappe::starten(&[("/api/users/8101", 404, "{}")]).await;
    let ja = Attrappe::starten(&[("/api/users/8101", 200, r#"{"highestRole":"MEMBER","admin":true}"#)]).await;
    let mut a = Aufbau::neu(pool.clone());
    let an = anmelden(&mut a, "8101", (&nein.url, &ja.url, None)).await;
    assert_eq!(claims_aus(an.keks.unwrap().value()).role.as_deref(), Some("ADMIN"));
    let s = stand(&pool, "8101").await.unwrap();
    assert_eq!((s.0.as_deref(), s.1), (Some("ADMIN"), true));
}

/// Kennt kein Bot den Nutzer (alle 404): angemeldet, aber ohne Rang und ohne
/// Konten — auch wenn vorher welche da waren.
#[actix_web::test]
async fn niemand_kennt_ihn_heisst_kein_rang() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "8201", rolle: Some("LEADER"), admin: true, coc: &["#ALT"], ..Default::default() }).await;
    let nein = Attrappe::starten(&[("/api/users/8201", 404, "{}")]).await;
    let mut a = Aufbau::neu(pool.clone());
    let an = anmelden(&mut a, "8201", (&nein.url, &nein.url, Some(&nein.url))).await;
    assert_eq!(an.status, StatusCode::FOUND);
    assert_eq!(claims_aus(an.keks.unwrap().value()).role.as_deref(), Some("NOTINCLAN"));
    let s = stand(&pool, "8201").await.unwrap();
    assert_eq!((s.0.as_deref(), s.1, s.2.as_str()), (Some("NOTINCLAN"), false, "[]"));
}

/// Ein Bot fällt beim Login aus (Neustart): der bisherige Rang bleibt,
/// statt auf NOTINCLAN zu fallen; was die anderen melden, zählt trotzdem.
#[actix_web::test]
async fn bot_ausfall_beim_login_behaelt_den_rang() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "8301", rolle: Some("LEADER"), ..Default::default() }).await;
    let kaputt = Attrappe::starten(&[("/api/users/8301", 500, "{}")]).await;
    let cr = Attrappe::starten(&[("/api/users/8301", 200, r#"{"highestRole":"MEMBER"}"#)]).await;
    let mut a = Aufbau::neu(pool.clone());
    let an = anmelden(&mut a, "8301", (&kaputt.url, &cr.url, None)).await;
    assert_eq!(claims_aus(an.keks.unwrap().value()).role.as_deref(), Some("LEADER"));
    assert_eq!(stand(&pool, "8301").await.unwrap().0.as_deref(), Some("LEADER"));
}

/// Discord oder der Token-Tausch scheitern: kein Keks, kein Eintrag.
#[actix_web::test]
async fn ohne_discord_keine_anmeldung() {
    let pool = db_oder_raus!();
    let bot = Attrappe::starten(&[]).await;
    // Token-Endpunkt sagt nein
    let mut a = Aufbau::neu(pool.clone());
    a.coc_bot = bot.url.clone();
    a.cr_bot = bot.url.clone();
    let nein = Attrappe::starten(&[("/token", 400, r#"{"error":"invalid_grant"}"#)]).await;
    a.oauth_token = format!("{}/token", nein.url);
    let dienst = app(a.zustand()).await;
    let r = senden(&dienst, get("/auth/discord/login", None)).await;
    let ort = r.koepfe.get("location").unwrap().to_str().unwrap().to_string();
    let state = ort.split("state=").nth(1).unwrap().split('&').next().unwrap().to_string();
    let r = senden(
        &dienst,
        actix_web::test::TestRequest::get()
            .uri(&format!("/auth/discord/callback?code=x&state={state}"))
            .cookie(actix_web::cookie::Cookie::new("oauth_state", state.clone())),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert!(r.koepfe.get_all("set-cookie").all(|v| !v.to_str().unwrap().starts_with("auth_token=e")));

    // Token gibt es, aber Discord kennt es nicht (401)
    let token = Attrappe::starten(&[("/token", 200, r#"{"access_token":"unbekannt","token_type":"bearer"}"#)]).await;
    let mut a = Aufbau::neu(pool.clone());
    a.coc_bot = bot.url.clone();
    a.cr_bot = bot.url.clone();
    a.oauth_token = format!("{}/token", token.url);
    let dienst = app(a.zustand()).await;
    let r = senden(&dienst, get("/auth/discord/login", None)).await;
    let ort = r.koepfe.get("location").unwrap().to_str().unwrap().to_string();
    let state = ort.split("state=").nth(1).unwrap().split('&').next().unwrap().to_string();
    let r = senden(
        &dienst,
        actix_web::test::TestRequest::get()
            .uri(&format!("/auth/discord/callback?code=x&state={state}"))
            .cookie(actix_web::cookie::Cookie::new("oauth_state", state.clone())),
    )
    .await;
    assert!(r.status.is_server_error() || r.status.is_client_error(), "{}", r.status);
    assert!(r.koepfe.get_all("set-cookie").all(|v| !v.to_str().unwrap().starts_with("auth_token=e")));
    assert!(bot.anfragen().is_empty(), "ohne Discord-Nutzer wird kein Bot gefragt");
    let zeilen: (i64,) = sqlx::query_as("SELECT count(*) FROM users").fetch_one(&pool).await.unwrap();
    assert_eq!(zeilen.0, 0);
}
