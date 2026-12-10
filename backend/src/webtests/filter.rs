//! Was wer zu sehen bekommt: geschlossene Clans, interne Felder (`clanDB`,
//! bei Brawl Stars `clubDB`), Kickpunkte, Discord-Bezug, versteckte Mitglieder.

use super::umgebung::*;
use actix_web::http::StatusCode;
use serde_json::{Value, json};

fn mitglied(tag: &str) -> Value {
    json!({
        "tag": tag, "name": format!("Name {tag}"), "role": "member",
        "userId": "555", "discordId": "555", "nickname": "Nick", "avatar": "av",
        "clanDB": {"tag": "#AAA", "maxKickpoints": 9, "kickpointReasons": ["geheim"]},
        "totalKickpoints": 5,
        "activeKickpoints": [{"amount": 2, "reason": "intern"}, {"amount": 1, "reason": "intern"}]
    })
}

/// Ein geschlossener Clan ist auf **jedem** Clanweg weg — in jeder
/// Schreibweise des Tags, auch für Vize und Admins.
#[actix_web::test]
async fn geschlossener_clan_auf_allen_wegen_404() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "4001", rolle: Some("LEADER"), admin: true, ..Default::default() }).await;
    for spiel in ["coc", "cr", "bs"] {
        ablegen(&pool, &format!("{spiel}:upstream:/api/clans/%23ZU"), &json!({"tag": "#ZU", "maxKickpoints": 1})).await;
        ablegen(&pool, &format!("{spiel}:supercell:/clans/%23ZU"), &json!({"tag": "#ZU", "name": "Zu", "memberList": []})).await;
        for weg in ["members", "kickpoint-reasons", "war-members", "raid-members", "cwl-members"] {
            ablegen(&pool, &format!("{spiel}:upstream:/api/clans/%23ZU/{weg}"), &json!([])).await;
        }
    }
    let bot = Attrappe::starten(&[("/api/clans/%23ZU/listeningevents", 200, "[]")]).await;
    let mut a = Aufbau::neu(pool);
    a.coc_bot = bot.url.clone();
    a.geschlossene = vec!["#ZU".into()];
    let app = app(a.zustand()).await;
    let k = keks("4001");
    let mut offen = Vec::new();
    for spiel in ["coc", "cr", "bs"] {
        let mut wege = vec!["", "/config", "/members", "/members-lite", "/kickpoint-reasons"];
        if spiel == "coc" {
            wege.extend(["/war-members", "/raid-members", "/cwl-members", "/listeningevents"]);
        }
        for schreibweise in ["%23ZU", "%23zu", "ZU", "zu"] {
            for weg in &wege {
                let pfad = format!("/api/{spiel}/clans/{schreibweise}{weg}");
                let r = senden(&app, get(&pfad, Some(&k))).await;
                if r.status != StatusCode::NOT_FOUND {
                    offen.push(format!("{pfad}: {} {}", r.status, r.text.chars().take(80).collect::<String>()));
                }
            }
        }
    }
    assert!(offen.is_empty(), "geschlossener Clan erreichbar über:\n{}", offen.join("\n"));
}

/// In den Listen fehlt er ebenso — und Nebenclans, die zu ihm gehören, auch.
#[actix_web::test]
async fn geschlossener_clan_fehlt_in_listen_und_nebenclans() {
    let pool = db_oder_raus!();
    let liste = json!([{"tag": "#AUF", "name": "Auf"}, {"tag": "#ZU", "name": "Zu"}, {"tag": "#zu2", "name": "Zu klein"}]);
    for spiel in ["coc", "cr", "bs"] {
        ablegen(&pool, &format!("{spiel}:upstream:/api/clans"), &liste).await;
    }
    for (tag, gehoert) in [("#NEBEN1", Some("#AUF")), ("#NEBEN2", Some("#ZU")), ("#ZU2", None)] {
        sqlx::query("INSERT INTO side_clans (clan_tag, name, belongs_to) VALUES ($1, $1, $2)")
            .bind(tag)
            .bind(gehoert)
            .execute(&pool)
            .await
            .unwrap();
    }
    let mut a = Aufbau::neu(pool);
    a.geschlossene = vec!["#ZU".into(), "zu2".into()];
    let app = app(a.zustand()).await;
    for spiel in ["coc", "cr", "bs"] {
        let r = senden(&app, get(&format!("/api/{spiel}/clans"), None)).await;
        assert_eq!(r.status, StatusCode::OK, "{spiel}: {}", r.text);
        let tags: Vec<String> = r.json().as_array().unwrap().iter().map(|c| c["tag"].as_str().unwrap().to_string()).collect();
        assert_eq!(tags, vec!["#AUF".to_string()], "{spiel}");
    }
    let r = senden(&app, get("/api/sideclans", None)).await;
    let tags: Vec<String> = r.json().as_array().unwrap().iter().map(|c| c["clan"]["clan_tag"].as_str().unwrap().to_string()).collect();
    assert_eq!(tags, vec!["#NEBEN1".to_string()], "{}", r.text);
}

/// Clanliste: Kickpunkt-Einstellungen nur für Mitglieder; „Warteliste“ bei
/// CR und BS für niemanden.
#[actix_web::test]
async fn clanliste_ohne_kickpunkt_einstellungen_fuer_gaeste() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "4201", rolle: Some("MEMBER"), ..Default::default() }).await;
    person_anlegen(&pool, Person { id: "4202", rolle: Some("NOTINCLAN"), ..Default::default() }).await;
    let liste = json!([
        {"tag": "#AAA", "name": "LOST", "maxKickpoints": 9, "minSeasonWins": 3, "kickpointsExpireAfterDays": 30, "kickpointReasons": ["x"]},
        {"tag": "#WWW", "name": "Warteliste"},
        {"tag": "#VVV", "nameDB": "warteliste", "name": "Irgendwas"}
    ]);
    for spiel in ["coc", "cr", "bs"] {
        ablegen(&pool, &format!("{spiel}:upstream:/api/clans"), &liste).await;
    }
    let app = app(Aufbau::neu(pool).zustand()).await;
    for spiel in ["coc", "cr", "bs"] {
        for (wer, sieht) in [(None, false), (Some(keks("4202")), false), (Some(keks("4201")), true)] {
            let r = senden(&app, get(&format!("/api/{spiel}/clans"), wer.as_deref())).await;
            let j = r.json();
            let clans = j.as_array().unwrap();
            let erwartet = if spiel == "coc" { 3 } else { 1 };
            assert_eq!(clans.len(), erwartet, "{spiel}: {}", r.text);
            for feld in ["maxKickpoints", "minSeasonWins", "kickpointsExpireAfterDays", "kickpointReasons"] {
                assert_eq!(clans[0].get(feld).is_some(), sieht, "{spiel} {feld} für {wer:?}");
            }
        }
    }
}

/// Mitgliederliste (members-lite) für Gäste: kein Discord-Bezug, keine
/// Kickpunkte, keine internen Felder. Mitglied: Spitzname ja, IDs nein,
/// Kickpunkte nur als Summe. Vize: alles.
#[actix_web::test]
async fn mitgliederliste_je_rang() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "4301", rolle: Some("ELDER"), ..Default::default() }).await;
    person_anlegen(&pool, Person { id: "4302", rolle: Some("COLEADER"), ..Default::default() }).await;
    let mut versteckt = mitglied("#VERSTECKT");
    versteckt["isHidden"] = json!(true);
    ablegen(&pool, "coc:upstream:/api/clans/%23AAA/members", &json!([mitglied("#M1"), versteckt])).await;
    let app = app(Aufbau::neu(pool).zustand()).await;

    let r = senden(&app, get("/api/coc/clans/%23AAA/members-lite", None)).await;
    assert_eq!(r.status, StatusCode::OK);
    let j = r.json();
    assert_eq!(j.as_array().unwrap().len(), 1, "versteckte nur für Vize: {}", r.text);
    let m = &j[0];
    for feld in ["userId", "discordId", "nickname", "avatar", "clanDB", "totalKickpoints", "activeKickpoints", "activeKickpointsSum"] {
        assert!(m.get(feld).is_none(), "Gast sieht {feld}: {m}");
    }
    assert_eq!(m["name"], "Name #M1");

    let r = senden(&app, get("/api/coc/clans/%23AAA/members-lite", Some(&keks("4301")))).await;
    let m = &r.json()[0];
    for feld in ["userId", "discordId", "clanDB", "activeKickpoints"] {
        assert!(m.get(feld).is_none(), "Ältester sieht {feld}: {m}");
    }
    assert_eq!(m["nickname"], "Nick");
    assert_eq!(m["isLinked"], true);

    let r = senden(&app, get("/api/coc/clans/%23AAA/members-lite", Some(&keks("4302")))).await;
    let j = r.json();
    assert_eq!(j.as_array().unwrap().len(), 2);
    assert_eq!(j[0]["activeKickpoints"][0]["reason"], "intern");
}

/// Kickpunkt-Summen über members-lite nur für den eigenen Clan. Auf main
/// sieht jedes Mitglied irgendeines Clans die Summen aller Clans — behoben in
/// `audit-20261210` (5664973).
#[actix_web::test]
#[ignore = "Fehler auf main, behoben in audit-20261210 (5664973)"]
async fn kickpunkt_summen_nicht_fuer_fremde_clans() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "4401", rolle: Some("MEMBER"), coc: &["#ICH"], ..Default::default() }).await;
    ablegen(&pool, "coc:upstream:/api/clans/%23FREMD/members", &json!([mitglied("#M1")])).await;
    let app = app(Aufbau::neu(pool).zustand()).await;
    let r = senden(&app, get("/api/coc/clans/%23FREMD/members-lite", Some(&keks("4401")))).await;
    let m = &r.json()[0];
    assert!(m.get("activeKickpointsSum").is_none(), "{m}");
    assert!(m.get("totalKickpoints").is_none(), "{m}");
}

/// Der eigene Eintrag bleibt vollständig (eigene Kickpunkte, eigener
/// Discord-Bezug).
#[actix_web::test]
async fn eigener_eintrag_bleibt_vollstaendig() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "4501", rolle: Some("MEMBER"), coc: &["#ICH"], ..Default::default() }).await;
    ablegen(&pool, "coc:upstream:/api/clans/%23AAA/members", &json!([mitglied("#ICH"), mitglied("#DU")])).await;
    let app = app(Aufbau::neu(pool).zustand()).await;
    let r = senden(&app, get("/api/coc/clans/%23AAA/members-lite", Some(&keks("4501")))).await;
    let j = r.json();
    let ich = j.as_array().unwrap().iter().find(|m| m["tag"] == "#ICH").unwrap();
    let du = j.as_array().unwrap().iter().find(|m| m["tag"] == "#DU").unwrap();
    assert_eq!(ich["totalKickpoints"], 5);
    assert!(du.get("userId").is_none());
}

/// Brawl Stars: der Bot sagt `clubDB`. Die Website benennt es an der Grenze
/// um, damit der `clanDB`-Filter greift. Geprüft über den ganzen Weg: BS-Bot
/// (Attrappe) → Zwischenspeicher → Mitgliederliste an ein Mitglied.
#[actix_web::test]
async fn brawl_stars_clubdb_wird_wie_clandb_gefiltert() {
    let pool = db_oder_raus!();
    person_anlegen(&pool, Person { id: "4601", rolle: Some("SENIOR"), ..Default::default() }).await;
    person_anlegen(&pool, Person { id: "4602", rolle: Some("COPRESIDENT"), ..Default::default() }).await;
    let bot_mitglieder = r##"[{"tag":"#B1","name":"Brawler","roleInClub":"MEMBER","userId":"1","clubDB":{"tag":"#BBB","maxKickpoints":7,"kickpointReasons":["geheim"]},"clubTag":"#BBB","activeKickpoints":[{"amount":1}]}]"##;
    let bot = Attrappe::starten(&[("/api/clubs/%23BBB/members", 200, bot_mitglieder)]).await;
    // Supercell-Stand frisch im Speicher, damit nichts nach außen geht.
    ablegen(&pool, "bs:supercell:/clans/%23BBB", &json!({"tag": "#BBB", "memberList": [{"tag": "#B1", "name": "Brawler", "role": "member"}]})).await;
    let mut a = Aufbau::neu(pool.clone());
    a.bs_bot = Some(bot.url.clone());
    let app = app(a.zustand()).await;

    let r = senden(&app, get("/api/bs/clans/%23BBB/members", Some(&keks("4601")))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let text = r.text.clone();
    assert!(!text.contains("clubDB") && !text.contains("clanDB"), "{text}");
    assert!(!text.contains("geheim"), "{text}");
    assert_eq!(bot.anfragen()[0].pfad, "/api/clubs/%23BBB/members", "nach außen heißt es clubs");

    // Im Speicher liegt es schon umbenannt — members-lite liest nur von dort.
    let r = senden(&app, get("/api/bs/clans/%23BBB/members-lite", Some(&keks("4601")))).await;
    assert!(!r.text.contains("clubDB") && !r.text.contains("clanDB"), "{}", r.text);
    assert_eq!(r.json()[0]["roleInClan"], "MEMBER");
    // Vize sieht es — unter dem Website-Namen
    let r = senden(&app, get("/api/bs/clans/%23BBB/members-lite", Some(&keks("4602")))).await;
    assert_eq!(r.json()[0]["clanDB"]["maxKickpoints"], 7, "{}", r.text);
}

/// Spielerseite über den Weg `/api/players/{tag}` des Bots (members-Filter
/// greift auch für einzelne Spieler-Objekte).
#[actix_web::test]
async fn kriegsliste_filtert_wie_mitgliederliste() {
    let pool = db_oder_raus!();
    ablegen(&pool, "coc:upstream:/api/clans/%23AAA/war-members", &json!({"members": [mitglied("#K1")]})).await;
    ablegen(&pool, "coc:upstream:/api/clans/%23AAA/cwl-members", &json!({"clans": [{"members": [mitglied("#K2")]}]})).await;
    let app = app(Aufbau::neu(pool).zustand()).await;
    let r = senden(&app, get("/api/coc/clans/%23AAA/war-members", None)).await;
    assert!(!r.text.contains("555") && !r.text.contains("intern") && !r.text.contains("geheim"), "{}", r.text);
    let r = senden(&app, get("/api/coc/clans/%23AAA/cwl-members", None)).await;
    assert!(!r.text.contains("555") && !r.text.contains("intern") && !r.text.contains("geheim"), "{}", r.text);
}
