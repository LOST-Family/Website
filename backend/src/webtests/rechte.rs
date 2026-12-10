//! Rechte je Rolle über alle geschützten Wege — eine Tabelle, damit eine neue
//! Route oder eine verschobene Schwelle hier auffällt.

use super::umgebung::*;
use actix_web::http::StatusCode;
use serde_json::json;

/// (Discord-ID, Rang in `users`, Website-Admin, Stufe für die Erwartung)
/// Stufe: 0 = nichts, 10 = Mitglied, 50 = Ältester, 80 = Vize, 100 = Anführer,
/// 1000 = Admin. Die Brawl-Stars-Namen müssen genauso zählen.
const LEUTE: &[(&str, Option<&str>, bool, i32)] = &[
    ("3001", None, false, 0),
    ("3002", Some("NOTINCLAN"), false, 0),
    ("3003", Some("NOTINCLUB"), false, 0),
    ("3004", Some("MEMBER"), false, 10),
    ("3005", Some("ELDER"), false, 50),
    ("3006", Some("SENIOR"), false, 50),
    ("3007", Some("COLEADER"), false, 80),
    ("3008", Some("COPRESIDENT"), false, 80),
    ("3009", Some("coleader"), false, 80),
    ("3010", Some("LEADER"), false, 100),
    ("3011", Some("PRESIDENT"), false, 100),
    ("3012", Some("MEMBER"), true, 1000),
    // Unbekannte Bezeichnungen zählen nichts — auch keine, die nach viel klingen.
    ("3013", Some("VIZE"), false, 0),
    ("3014", Some("ADMINISTRATOR"), false, 0),
];

/// (Pfad, nötige Stufe, verlangt Anmeldung)
const WEGE: &[(&str, i32, bool)] = &[
    ("/api/admin/status", 1000, true),
    ("/api/admin/latency", 1000, true),
    ("/api/users/3999/accounts", 1000, true),
    ("/api/guild/channels", 80, true),
    ("/api/coc/clans/%23AAA/listeningevents", 80, true),
    ("/api/coc/clans/%23AAA/kickpoint-reasons", 80, true),
    ("/api/cr/clans/%23CCC/kickpoint-reasons", 80, true),
    ("/api/bs/clans/%23BBB/kickpoint-reasons", 80, true),
    ("/api/users/3999", 80, false),
    ("/api/coc/clans/%23AAA/config", 10, false),
    ("/api/cr/clans/%23CCC/config", 10, false),
    ("/api/bs/clans/%23BBB/config", 10, false),
    ("/api/coc/players/%23FREMD/identity", 10, false),
    ("/api/cr/players/%23FREMD/identity", 10, false),
    ("/api/bs/players/%23FREMD/identity", 10, false),
    ("/api/coc/players/%23FREMD/kickpoints", 80, false),
    ("/api/coc/players/%23FREMD/kickpoints/details", 80, false),
    ("/api/cr/players/%23FREMD/kickpoints", 80, false),
    ("/api/bs/players/%23FREMD/kickpoints/details", 80, false),
    ("/api/cr/coleaders", 0, true),
];

async fn grundbestand(pool: &sqlx::PgPool) {
    let konfig = json!({"tag": "#X", "maxKickpoints": 9, "kickpointReasons": [{"name": "zu spät", "amount": 1}]});
    for spiel in ["coc", "cr", "bs"] {
        for tag in ["%23AAA", "%23CCC", "%23BBB"] {
            ablegen(pool, &format!("{spiel}:upstream:/api/clans/{tag}"), &konfig).await;
            ablegen(pool, &format!("{spiel}:upstream:/api/clans/{tag}/kickpoint-reasons"), &json!([{"name": "zu spät"}])).await;
        }
        // Ein Spieler in einem fremden Clan, mit Kickpunkten und Discord-Bezug
        ablegen(
            pool,
            &format!("{spiel}:upstream:/api/players/%23FREMD"),
            &json!({"tag": "#FREMD", "userId": "9", "discordId": "9", "nickname": "Fremd",
                    "totalKickpoints": 3, "activeKickpoints": [{"amount": 2}]}),
        )
        .await;
        ablegen(
            pool,
            &format!("{spiel}:supercell:/players/%23FREMD"),
            &json!({"tag": "#FREMD", "name": "Fremd", "clan": {"tag": "#ANDERS"}}),
        )
        .await;
    }
    ablegen(pool, "cr:upstream:/api/coleaders", &json!([])).await;
    ablegen(pool, "coc:upstream:/api/users/3999", &json!({"highestRole": "MEMBER", "linkedPlayers": []})).await;
}

#[actix_web::test]
async fn rechte_tabelle_ueber_alle_geschuetzten_wege() {
    let pool = db_oder_raus!();
    for (id, rolle, admin, _) in LEUTE.iter().skip(1) {
        person_anlegen(&pool, Person { id, rolle: *rolle, admin: *admin, ..Default::default() }).await;
    }
    // 3001 hat eine Zeile ohne Rang
    person_anlegen(&pool, Person { id: "3001", ..Default::default() }).await;
    grundbestand(&pool).await;
    let bot = Attrappe::starten(&[
        ("/api/guild/channels", 200, "[]"),
        ("/api/clans/%23AAA/listeningevents", 200, "[]"),
        ("/api/users/3999", 200, r#"{"highestRole":"MEMBER"}"#),
    ])
    .await;
    let mut a = Aufbau::neu(pool);
    a.coc_bot = bot.url.clone();
    a.cr_bot = bot.url.clone();
    a.bs_bot = Some(bot.url.clone());
    let app = app(a.zustand()).await;

    let mut fehler = Vec::new();
    for (pfad, noetig, anmeldung) in WEGE {
        // anonym
        let r = senden(&app, get(pfad, None)).await;
        let soll_anonym = if *anmeldung { StatusCode::UNAUTHORIZED } else { StatusCode::FORBIDDEN };
        if *noetig > 0 || *anmeldung {
            if r.status != soll_anonym {
                fehler.push(format!("anonym {pfad}: {} statt {soll_anonym} ({})", r.status, r.text));
            }
        }
        for (id, rolle, admin, stufe) in LEUTE {
            let r = senden(&app, get(pfad, Some(&keks(id)))).await;
            let darf = stufe >= noetig;
            let abgewiesen = r.status == StatusCode::FORBIDDEN || r.status == StatusCode::UNAUTHORIZED;
            if darf == abgewiesen {
                fehler.push(format!(
                    "{pfad} als {rolle:?}{}: {} ({})",
                    if *admin { "+admin" } else { "" },
                    r.status,
                    r.text.chars().take(120).collect::<String>()
                ));
            }
        }
    }
    assert!(fehler.is_empty(), "{} Abweichungen:\n{}", fehler.len(), fehler.join("\n"));
}

/// Wer kein Admin ist, bekommt von `/api/guild` nur Name, Zahl und Bild.
#[actix_web::test]
async fn guild_zeigt_nur_admins_alles() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "3101", rolle: Some("LEADER"), ..Default::default() }).await;
    person_anlegen(&pool, Person { id: "3102", rolle: Some("MEMBER"), admin: true, ..Default::default() }).await;
    ablegen(
        &pool,
        "coc:upstream:/api/guild",
        &json!({"name": "LOST", "membercount": 900, "icon": "i", "roles": [{"id": "1"}], "channels": [{"id": "2"}]}),
    )
    .await;
    let app = app(Aufbau::neu(pool).zustand()).await;
    for wer in [None, Some(keks("3101"))] {
        let r = senden(&app, get("/api/guild", wer.as_deref())).await;
        assert_eq!(r.status, StatusCode::OK);
        assert_eq!(r.json(), json!({"name": "LOST", "membercount": 900, "icon": "i"}));
    }
    let r = senden(&app, get("/api/guild", Some(&keks("3102")))).await;
    assert!(r.json().get("roles").is_some(), "{}", r.text);
}

/// Kickpunkte eines Spielers: Vize und höher, der Spieler selbst, oder wer
/// mit einem eigenen Konto im selben Clan steht — sonst niemand.
#[actix_web::test]
async fn kickpunkte_eines_spielers_selbst_und_gleicher_clan() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "3201", rolle: Some("MEMBER"), coc: &["#SELBST"], ..Default::default() }).await;
    person_anlegen(&pool, Person { id: "3202", rolle: Some("MEMBER"), coc: &["#NACHBAR"], ..Default::default() }).await;
    person_anlegen(&pool, Person { id: "3203", rolle: Some("ELDER"), coc: &["#WOANDERS"], ..Default::default() }).await;
    // Kleinschreibung im Verknüpften darf nichts ändern
    person_anlegen(&pool, Person { id: "3204", rolle: Some("MEMBER"), coc: &["selbst"], ..Default::default() }).await;
    ablegen(&pool, "coc:upstream:/api/players/%23SELBST", &json!({"tag": "#SELBST", "totalKickpoints": 4, "activeKickpoints": [{"amount": 1}, {"amount": 2}]})).await;
    for (tag, clan) in [("%23SELBST", "#CLAN1"), ("%23NACHBAR", "#clan1"), ("%23WOANDERS", "#CLAN2")] {
        ablegen(&pool, &format!("coc:supercell:/players/{tag}"), &json!({"tag": tag.replace("%23", "#"), "clan": {"tag": clan}})).await;
    }
    let app = app(Aufbau::neu(pool).zustand()).await;
    for (wer, darf) in [("3201", true), ("3202", true), ("3203", false), ("3204", true)] {
        let r = senden(&app, get("/api/coc/players/%23SELBST/kickpoints", Some(&keks(wer)))).await;
        if darf {
            assert_eq!(r.status, StatusCode::OK, "{wer}: {}", r.text);
            assert_eq!(r.json(), json!({"total": 4, "activeCount": 2, "activeSum": 3}));
        } else {
            assert_eq!(r.status, StatusCode::FORBIDDEN, "{wer}: {}", r.text);
        }
        // Die Spielerseite selbst ist öffentlich, Kickpunkte nur mit Recht.
        let r = senden(&app, get("/api/coc/players/%23SELBST", Some(&keks(wer)))).await;
        assert_eq!(r.status, StatusCode::OK);
        assert_eq!(r.json().get("totalKickpoints").is_some(), darf, "{wer}: {}", r.text);
    }
    let r = senden(&app, get("/api/coc/players/%23SELBST", None)).await;
    assert!(r.json().get("totalKickpoints").is_none());
    assert!(r.json().get("activeKickpointsSum").is_none());
}

/// Identität (Discord-Bezug) eines Spielers: Name und Bild ab Mitglied,
/// Discord-IDs und Kontenliste nur ab Vize oder für den Spieler selbst.
#[actix_web::test]
async fn identitaet_ids_nur_vize_oder_selbst() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "3301", rolle: Some("ELDER"), ..Default::default() }).await;
    person_anlegen(&pool, Person { id: "3302", rolle: Some("COLEADER"), ..Default::default() }).await;
    person_anlegen(&pool, Person { id: "3303", rolle: Some("NOTINCLAN"), coc: &["#ICH"], ..Default::default() }).await;
    for tag in ["%23ICH", "%23ANDERER"] {
        ablegen(
            &pool,
            &format!("coc:upstream:/api/players/{tag}"),
            &json!({"tag": tag.replace("%23", "#"), "nickname": "N", "avatar": "a", "userId": "77", "discordId": "77", "playerAccounts": ["#X"]}),
        )
        .await;
    }
    let app = app(Aufbau::neu(pool).zustand()).await;
    let ids = |j: &serde_json::Value| j.get("userId").is_some() || j.get("discordId").is_some() || j.get("playerAccounts").is_some();

    let r = senden(&app, get("/api/coc/players/%23ANDERER/identity", Some(&keks("3301")))).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json()["nickname"], "N");
    assert!(!ids(&r.json()), "Ältester sieht IDs: {}", r.text);

    let r = senden(&app, get("/api/coc/players/%23ANDERER/identity", Some(&keks("3302")))).await;
    assert!(ids(&r.json()), "{}", r.text);

    // Nicht im Clan, aber das eigene Konto
    let r = senden(&app, get("/api/coc/players/%23ICH/identity", Some(&keks("3303")))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert!(ids(&r.json()));
    // … und ohne Raute in der Adresse dasselbe
    let r = senden(&app, get("/api/coc/players/ICH/identity", Some(&keks("3303")))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    // Fremdes Konto: abgewiesen
    let r = senden(&app, get("/api/coc/players/%23ANDERER/identity", Some(&keks("3303")))).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
}
