use crate::models::{AppState, ErrorResponse, GameType};
use actix_web::HttpResponse;
use actix_web::http::StatusCode;
use bytes::Bytes;
use log::error;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

/// Bremse fuer Abrufe nach aussen, die ein Besucher ausloest (Cache verfehlt
/// oder abgelaufen). Die Spieler- und Clanseiten nehmen beliebige Tags an; ohne
/// Bremse koennte jeder mit ausgedachten Tags beliebig viele Supercell-Abrufe
/// ausloesen – und der Website-Schluessel ist derselbe wie der des LOST Managers,
/// eine Drosselung durch Supercell traefe also die Bots mit. Der Hintergrund-
/// Abgleich (`background.rs`) ruft `update_*_cache` direkt und ist nicht gebremst.
pub(crate) struct Abrufbremse {
    /// (Beginn des Fensters in Sekunden, Abrufe darin)
    stand: std::sync::Mutex<(u64, u32)>,
    max: u32,
    fenster_s: u64,
    name: &'static str,
}

impl Abrufbremse {
    pub(crate) const fn neu(name: &'static str, max: u32, fenster_s: u64) -> Self {
        Self {
            stand: std::sync::Mutex::new((0, 0)),
            max,
            fenster_s,
            name,
        }
    }

    /// true = Abruf erlaubt. Zaehlt ihn gleich mit.
    pub(crate) fn darf(&self, jetzt_s: u64) -> bool {
        let mut stand = self.stand.lock().unwrap_or_else(|e| e.into_inner());
        let beginn = jetzt_s - jetzt_s % self.fenster_s;
        if stand.0 != beginn {
            *stand = (beginn, 0);
        }
        if stand.1 >= self.max {
            if stand.1 == self.max {
                // nur die erste Abweisung je Fenster ins Log
                error!(
                    "Abrufbremse {}: mehr als {} Abrufe in {} s, weitere aus dem alten Stand",
                    self.name, self.max, self.fenster_s
                );
                stand.1 += 1;
            }
            return false;
        }
        stand.1 += 1;
        true
    }
}

static SUPERCELL_BREMSE: Abrufbremse = Abrufbremse::neu("Supercell", 60, 10);
static UPSTREAM_BREMSE: Abrufbremse = Abrufbremse::neu("Bot", 60, 10);

pub fn format_url(base: &str, path: &str) -> String {
    format!("{}{}", base, path)
}

pub fn encode_tag(tag: &str) -> String {
    let tag = if tag.starts_with('#') {
        tag.to_string()
    } else {
        format!("#{}", tag)
    };
    utf8_percent_encode(&tag, NON_ALPHANUMERIC).to_string()
}

fn get_cache_prefix(game: GameType) -> &'static str {
    match game {
        GameType::ClashOfClans => "coc",
        GameType::ClashRoyale => "cr",
        GameType::BrawlStars => "bs",
    }
}

/// Basisadresse der Supercell-API, konfigurierbar ueber die Umgebung.
///
/// Supercell-Keys sind an feste IP-Adressen gebunden. Seit dem Umzug auf den
/// Homeserver hinter einem Hausanschluss mit wechselnder IP geht das nur noch
/// ueber einen Proxy mit fester Adresse:
///
///   COC_API_BASE_URL=https://cocproxy.royaleapi.dev/v1
///   CR_API_BASE_URL=https://proxy.royaleapi.dev/v1
///
/// Ohne gesetzte Variablen bleiben die offiziellen Adressen.
pub fn get_supercell_api_url(game: GameType) -> &'static str {
    use std::sync::OnceLock;
    static COC: OnceLock<String> = OnceLock::new();
    static CR: OnceLock<String> = OnceLock::new();
    static BS: OnceLock<String> = OnceLock::new();
    match game {
        GameType::ClashOfClans => COC
            .get_or_init(|| {
                std::env::var("COC_API_BASE_URL")
                    .unwrap_or_else(|_| "https://api.clashofclans.com/v1".to_string())
            })
            .as_str(),
        GameType::ClashRoyale => CR
            .get_or_init(|| {
                std::env::var("CR_API_BASE_URL")
                    .unwrap_or_else(|_| "https://api.clashroyale.com/v1".to_string())
            })
            .as_str(),
        GameType::BrawlStars => BS
            .get_or_init(|| {
                std::env::var("BS_API_BASE_URL")
                    .unwrap_or_else(|_| "https://api.brawlstars.com/v1".to_string())
            })
            .as_str(),
    }
}

/// Brawl Stars nennt einen Clan "Club" — im Bot wie in der Supercell-API.
///
/// Innerhalb der Website bleibt es durchgaengig bei "clans", auch in den
/// Cache-Schluesseln; uebersetzt wird ausschliesslich die Adresse, die
/// tatsaechlich hinausgeht. Andernfalls muesste jede Pfadauswertung und jeder
/// Cache-Schluessel wissen, um welches Spiel es geht.
fn aussen_pfad(game: GameType, url_path: &str) -> String {
    match game {
        GameType::BrawlStars => url_path.replacen("/clans", "/clubs", 1),
        _ => url_path.to_string(),
    }
}

/// Die Supercell-Antwort eines Brawl-Stars-Clubs auf die Form bringen, die der
/// Rest der Website von Clash of Clans und Clash Royale kennt.
///
/// Dort traegt ein Clan-Objekt die Mitgliederliste unter `memberList` und die
/// blosse Anzahl unter `members`. Brawl Stars legt die Liste selbst unter
/// `members` ab. Ohne diese Umformung findet `get_clan_members_impl` keine
/// Mitglieder und haelt jeden fuer ausgetreten.
fn vereinheitliche_supercell_club(wert: &mut serde_json::Value) {
    let Some(obj) = wert.as_object_mut() else {
        return;
    };
    let Some(liste) = obj.get("members").filter(|v| v.is_array()).cloned() else {
        return;
    };
    let anzahl = liste.as_array().map(|a| a.len()).unwrap_or(0);
    obj.insert("memberList".to_string(), liste);
    obj.insert("members".to_string(), serde_json::json!(anzahl));
}

/// Dieselbe Uebersetzung in der Gegenrichtung, fuer die Antwort des BS-Bots.
///
/// Das ist nicht bloss Kosmetik: `filter_member_data` entfernt das interne Feld
/// `clanDB`, bevor eine Mitgliederliste an jemanden ohne Vize-Rang geht. Hiesse
/// das Feld weiterhin `clubDB`, ginge der Filter daran vorbei und die
/// Kickpunkt-Konfiguration des Clubs laege offen.
fn vereinheitliche_feldnamen(wert: &mut serde_json::Value) {
    match wert {
        serde_json::Value::Array(arr) => {
            for eintrag in arr {
                vereinheitliche_feldnamen(eintrag);
            }
        }
        serde_json::Value::Object(obj) => {
            for (von, nach) in [
                ("roleInClub", "roleInClan"),
                ("clubDB", "clanDB"),
                ("clubTag", "clanTag"),
                ("clubs", "clans"),
            ] {
                if let Some(v) = obj.remove(von) {
                    obj.insert(nach.to_string(), v);
                }
            }
            for (_, v) in obj.iter_mut() {
                vereinheitliche_feldnamen(v);
            }
        }
        _ => {}
    }
}

fn get_upstream_url(data: &AppState, game: GameType) -> &str {
    match game {
        GameType::ClashOfClans => &data.upstream_coc_url,
        GameType::ClashRoyale => &data.upstream_cr_url,
        GameType::BrawlStars => data.upstream_bs_url.as_deref().unwrap_or(""),
    }
}

fn get_upstream_token(data: &AppState, game: GameType) -> &str {
    match game {
        GameType::ClashOfClans => &data.coc_api_token,
        GameType::ClashRoyale => &data.cr_api_token,
        GameType::BrawlStars => data.bs_api_token.as_deref().unwrap_or(""),
    }
}

fn get_supercell_token(data: &AppState, game: GameType) -> &str {
    match game {
        GameType::ClashOfClans => &data.clash_of_clans_api_token,
        GameType::ClashRoyale => &data.clash_royale_api_token,
        GameType::BrawlStars => &data.brawl_stars_api_token,
    }
}

/// Given a Clash Royale badgeId (e.g. 16000000), return a fallback badge URL
/// from the RoyaleAPI GitHub assets repository.
///
/// Brawl Stars hat einen eigenen Nummernkreis (8000000 aufwaerts) und keine
/// Namensliste — dort ist die Nummer selbst schon der Dateiname bei Brawlify.
pub fn badge_url_from_id(badge_id: i64, game: GameType) -> Option<String> {
    if game == GameType::BrawlStars {
        return Some(format!(
            "https://cdn.brawlify.com/club-badges/regular/{}.png",
            badge_id
        ));
    }
    let name = match badge_id {
        16000000 => "Flame_01",
        16000001 => "Flame_02",
        16000002 => "Flame_03",
        16000003 => "Flame_04",
        16000004 => "Sword_01",
        16000005 => "Sword_02",
        16000006 => "Sword_03",
        16000007 => "Sword_04",
        16000008 => "Bolt_01",
        16000009 => "Bolt_02",
        16000010 => "Bolt_03",
        16000011 => "Bolt_04",
        16000012 => "Crown_01",
        16000013 => "Crown_02",
        16000014 => "Crown_03",
        16000015 => "Crown_04",
        16000016 => "Arrow_01",
        16000017 => "Arrow_02",
        16000018 => "Arrow_03",
        16000019 => "Arrow_04",
        16000020 => "Diamond_Star_01",
        16000021 => "Diamond_Star_02",
        16000022 => "Diamond_Star_03",
        16000023 => "Diamond_Star_04",
        16000024 => "Skull_01",
        16000025 => "Skull_02",
        16000026 => "Skull_03",
        16000027 => "Skull_04",
        16000028 => "Skull_05",
        16000029 => "Skull_06",
        16000030 => "Moon_01",
        16000031 => "Moon_02",
        16000032 => "Moon_03",
        16000033 => "Pine_01",
        16000034 => "Pine_02",
        16000035 => "Pine_03",
        16000036 => "Traditional_Star_01",
        16000037 => "Traditional_Star_02",
        16000038 => "Traditional_Star_03",
        16000039 => "Traditional_Star_04",
        16000040 => "Traditional_Star_05",
        16000041 => "Traditional_Star_06",
        16000042 => "Star_Shine_01",
        16000043 => "Star_Shine_02",
        16000044 => "Star_Shine_03",
        16000045 => "Diamond_01",
        16000046 => "Diamond_02",
        16000047 => "Diamond_03",
        16000048 => "flag_a_01",
        16000049 => "flag_a_02",
        16000050 => "flag_a_03",
        16000051 => "flag_b_01",
        16000052 => "flag_b_02",
        16000053 => "flag_b_03",
        16000054 => "flag_c_03",
        16000055 => "flag_c_04",
        16000056 => "flag_c_05",
        16000057 => "flag_c_06",
        16000058 => "flag_c_07",
        16000059 => "flag_c_08",
        16000060 => "flag_d_01",
        16000061 => "flag_d_02",
        16000062 => "flag_d_03",
        16000063 => "flag_d_04",
        16000064 => "flag_d_05",
        16000065 => "flag_d_06",
        16000066 => "flag_f_01",
        16000067 => "flag_f_02",
        16000068 => "flag_g_01",
        16000069 => "flag_g_02",
        16000070 => "flag_i_01",
        16000071 => "flag_i_02",
        16000072 => "flag_h_01",
        16000073 => "flag_h_02",
        16000074 => "flag_h_03",
        16000075 => "flag_j_01",
        16000076 => "flag_j_02",
        16000077 => "flag_j_03",
        16000078 => "flag_k_01",
        16000079 => "flag_k_02",
        16000080 => "flag_k_03",
        16000081 => "flag_k_04",
        16000082 => "flag_k_05",
        16000083 => "flag_k_06",
        16000084 => "flag_l_01",
        16000085 => "flag_l_02",
        16000086 => "flag_l_03",
        16000087 => "flag_m_01",
        16000088 => "flag_m_02",
        16000089 => "flag_m_03",
        16000090 => "flag_n_01",
        16000091 => "flag_n_02",
        16000092 => "flag_n_03",
        16000093 => "flag_n_04",
        16000094 => "flag_n_05",
        16000095 => "flag_n_06",
        16000096 => "Twin_Peaks_01",
        16000097 => "Twin_Peaks_02",
        16000098 => "Gem_01",
        16000099 => "Gem_02",
        16000100 => "Gem_03",
        16000101 => "Gem_04",
        16000102 => "Coin_01",
        16000103 => "Coin_02",
        16000104 => "Coin_03",
        16000105 => "Coin_04",
        16000106 => "Elixir_01",
        16000107 => "Elixir_02",
        16000108 => "Heart_01",
        16000109 => "Heart_02",
        16000110 => "Heart_04",
        16000111 => "Heart_03",
        16000112 => "Tower_01",
        16000113 => "Tower_02",
        16000114 => "Tower_03",
        16000115 => "Tower_04",
        16000116 => "Fan_01",
        16000117 => "Fan_02",
        16000118 => "Fan_03",
        16000119 => "Fan_04",
        16000120 => "Fugi_01",
        16000121 => "Fugi_02",
        16000122 => "Fugi_03",
        16000123 => "Fugi_04",
        16000124 => "YingYang_01",
        16000125 => "YingYang_02",
        16000126 => "flag_c_01",
        16000127 => "flag_c_02",
        16000128 => "Cherry_Blossom_01",
        16000129 => "Cherry_Blossom_02",
        16000130 => "Cherry_Blossom_03",
        16000131 => "Cherry_Blossom_04",
        16000132 => "Cherry_Blossom_06",
        16000133 => "Cherry_Blossom_05",
        16000134 => "Cherry_Blossom_07",
        16000135 => "Cherry_Blossom_08",
        16000136 => "Bamboo_01",
        16000137 => "Bamboo_02",
        16000138 => "Bamboo_03",
        16000139 => "Bamboo_04",
        16000140 => "Orange_01",
        16000141 => "Orange_02",
        16000142 => "Lotus_01",
        16000143 => "Lotus_02",
        16000144 => "A_Char_King_01",
        16000145 => "A_Char_King_02",
        16000146 => "A_Char_King_03",
        16000147 => "A_Char_King_04",
        16000148 => "A_Char_Barbarian_01",
        16000149 => "A_Char_Barbarian_02",
        16000150 => "A_Char_Prince_01",
        16000151 => "A_Char_Prince_02",
        16000152 => "A_Char_Knight_01",
        16000153 => "A_Char_Knight_02",
        16000154 => "A_Char_Goblin_01",
        16000155 => "A_Char_Goblin_02",
        16000156 => "A_Char_DarkPrince_01",
        16000157 => "A_Char_DarkPrince_02",
        16000158 => "A_Char_DarkPrince_03",
        16000159 => "A_Char_DarkPrince_04",
        16000160 => "A_Char_MiniPekka_01",
        16000161 => "A_Char_MiniPekka_02",
        16000162 => "A_Char_Pekka_01",
        16000163 => "A_Char_Pekka_02",
        16000164 => "A_Char_Hammer_01",
        16000165 => "A_Char_Hammer_02",
        16000166 => "A_Char_Rocket_01",
        16000167 => "A_Char_Rocket_02",
        16000168 => "Freeze_01",
        16000169 => "Freeze_02",
        16000170 => "Clover_01",
        16000171 => "Clover_02",
        16000172 => "flag_h_04",
        16000173 => "flag_e_02",
        16000174 => "flag_i_03",
        16000175 => "flag_e_01",
        16000176 => "A_Char_Barbarian_03",
        16000177 => "A_Char_Prince_03",
        16000178 => "A_Char_Bomb_01",
        16000179 => "A_Char_Bomb_02",
        _ => return None,
    };
    Some(format!(
        "https://raw.githubusercontent.com/RoyaleAPI/cr-api-assets/master/badges/{}.png",
        name
    ))
}

/// Bringt einen Clan-Tag auf eine vergleichbare Form: Grossbuchstaben, genau
/// eine fuehrende Raute. Die Tags kommen aus drei Richtungen — aus der
/// Umgebungsvariable, aus der Upstream-Antwort und aus der URL, wo sie
/// prozentkodiert als `%23...` ankommen.
pub fn clan_tag_normalisiert(tag: &str) -> String {
    let t = tag.trim().to_uppercase();
    let t = t
        .strip_prefix("%23")
        .or_else(|| t.strip_prefix('#'))
        .unwrap_or(&t);
    format!("#{}", t)
}

/// Geschlossene Clans sollen auf der Website gar nicht mehr auftauchen —
/// weder in der Liste noch ueber einen Direktlink. Im Bot bleiben sie
/// stehen, weil dort die Kickpunkte daran haengen.
pub fn ist_geschlossen(geschlossene: &[String], tag: &str) -> bool {
    let t = clan_tag_normalisiert(tag);
    geschlossene.iter().any(|g| *g == t)
}

/// Fertige 404-Antwort fuer einen geschlossenen Clan, oder `None`.
///
/// Die Clanrouten laufen ueber zwei Wege: die einen ueber
/// `forward_request_with_filter` (dort steht die Pruefung weiter unten), die
/// anderen ueber eigene `*_impl`-Funktionen mit dem Supercell-Cache. Beide
/// Wege muessen gesperrt sein, sonst bleibt die Seite eines geschlossenen
/// Clans ueber ihren Direktlink erreichbar. Kommt eine neue Clanroute dazu,
/// gehoert dieser Aufruf an ihren Anfang.
pub fn gesperrter_clan(geschlossene: &[String], tag: &str) -> Option<HttpResponse> {
    if ist_geschlossen(geschlossene, tag) {
        return Some(HttpResponse::NotFound().json(ErrorResponse {
            error: "Clan not found".into(),
        }));
    }
    None
}

// Function to filter out specific fields from clan data
pub fn filter_clan_data(
    body: Bytes,
    game: GameType,
    filter_fields: bool,
    geschlossene_clans: &[String],
) -> Bytes {
    if let Ok(mut value) = serde_json::from_slice::<serde_json::Value>(&body) {
        let mut modified = false;

        let fields_to_remove = [
            "maxKickpoints",
            "minSeasonWins",
            "kickpointsExpireAfterDays",
            "kickpointReasons",
        ];

        if let Some(clans) = value.as_array_mut() {
            // Geschlossene Clans raus, fuer alle und in jedem Spiel.
            if !geschlossene_clans.is_empty() {
                let old_len = clans.len();
                clans.retain(|c| {
                    let tag = c.get("tag").and_then(|t| t.as_str()).unwrap_or("");
                    !ist_geschlossen(geschlossene_clans, tag)
                });
                if clans.len() != old_len {
                    modified = true;
                }
            }

            // Filter out "Warteliste" for Clash Royale and Brawl Stars (always, for everyone)
            if matches!(game, GameType::ClashRoyale | GameType::BrawlStars) {
                let old_len = clans.len();
                clans.retain(|c| {
                    let name = c.get("name").and_then(|n| n.as_str()).unwrap_or("");
                    let name_db = c.get("nameDB").and_then(|n| n.as_str()).unwrap_or("");
                    let tag = c.get("tag").and_then(|t| t.as_str()).unwrap_or("");
                    name.to_lowercase() != "warteliste"
                        && name_db.to_lowercase() != "warteliste"
                        && tag.to_lowercase() != "warteliste"
                });
                if clans.len() != old_len {
                    modified = true;
                }
            }

            for clan in clans {
                if let Some(obj) = clan.as_object_mut() {
                    // Fix badgeUrl mismatch (singular vs plural) - Always apply
                    if !obj.contains_key("badgeUrls")
                        && let Some(url) = obj.get("badgeUrl").and_then(|u| u.as_str())
                    {
                        obj.insert(
                            "badgeUrls".to_string(),
                            serde_json::json!({
                                "small": url,
                                "medium": url,
                                "large": url
                            }),
                        );
                        modified = true;
                    }

                    // Fallback: construct badgeUrls from badgeId if still missing
                    if !obj.contains_key("badgeUrls") {
                        if let Some(badge_id) = obj.get("badgeId").and_then(|v| v.as_i64()) {
                            if let Some(url) = badge_url_from_id(badge_id, game) {
                                obj.insert(
                                    "badgeUrls".to_string(),
                                    serde_json::json!({
                                        "small": &url,
                                        "medium": &url,
                                        "large": &url
                                    }),
                                );
                                modified = true;
                            }
                        }
                    }

                    if filter_fields {
                        for field in &fields_to_remove {
                            obj.remove(*field);
                        }
                        modified = true;
                    }
                }
            }
        } else if let Some(obj) = value.as_object_mut() {
            // Fix badgeUrl mismatch (singular vs plural)
            if !obj.contains_key("badgeUrls")
                && let Some(url) = obj.get("badgeUrl").and_then(|u| u.as_str())
            {
                obj.insert(
                    "badgeUrls".to_string(),
                    serde_json::json!({
                        "small": url,
                        "medium": url,
                        "large": url
                    }),
                );
            }

            // Fallback: construct badgeUrls from badgeId if still missing
            if !obj.contains_key("badgeUrls") {
                if let Some(badge_id) = obj.get("badgeId").and_then(|v| v.as_i64()) {
                    if let Some(url) = badge_url_from_id(badge_id, game) {
                        obj.insert(
                            "badgeUrls".to_string(),
                            serde_json::json!({
                                "small": &url,
                                "medium": &url,
                                "large": &url
                            }),
                        );
                    }
                }
            }

            if filter_fields {
                for field in &fields_to_remove {
                    obj.remove(*field);
                }
                modified = true;
            }
        }

        if modified && let Ok(filtered) = serde_json::to_vec(&value) {
            return Bytes::from(filtered);
        }
    }
    body
}

/// Enrich clan list entries that are missing badge data by looking up
/// each clan's Supercell API cache to extract badgeId and resolve it.
/// Ergaenzt einen Eintrag der Clanliste um Wappen und Mitgliederzahl aus dem
/// Supercell-Zwischenspeicher. Gibt zurueck, ob sich etwas geaendert hat.
///
/// `mitgliederImSpiel` (seit 10.12.2026): Die Startseite zeigte „54/50 · Voll“,
/// weil sie die Mitgliederliste des Bots zaehlte. Die wird von Hand gepflegt,
/// fuehrt im CWL-Monat alle in den CWL-Ablegern mit und bemerkt keinen Austritt
/// (LOST 5 hatte ingame 43). Fuer „Plaetze frei“ zaehlt, was das Spiel sagt.
fn ergaenze_aus_supercell(
    obj: &mut serde_json::Map<String, serde_json::Value>,
    sc_json: &serde_json::Value,
    game: GameType,
) -> bool {
    let mut geaendert = false;
    if !obj.contains_key("badgeUrls") {
        // Prefer badgeId -> GitHub URL (clean square images)
        if let Some(badge_id) = sc_json.get("badgeId").and_then(|v| v.as_i64()) {
            if let Some(url) = badge_url_from_id(badge_id, game) {
                obj.insert(
                    "badgeUrls".to_string(),
                    serde_json::json!({
                        "small": &url,
                        "medium": &url,
                        "large": &url
                    }),
                );
                geaendert = true;
            }
        }
        // Fallback to badgeUrls from Supercell API
        else if let Some(badge_urls) = sc_json.get("badgeUrls") {
            obj.insert("badgeUrls".to_string(), badge_urls.clone());
            geaendert = true;
        }
    }
    // CoC/CR: `members` ist die Zahl; ein BS-Club traegt dort die Liste
    // (falls er noch nicht vereinheitlicht im Speicher liegt).
    let anzahl = match sc_json.get("members") {
        Some(serde_json::Value::Number(n)) => n.as_u64(),
        Some(serde_json::Value::Array(a)) => Some(a.len() as u64),
        _ => None,
    };
    if let Some(n) = anzahl {
        obj.insert("mitgliederImSpiel".to_string(), serde_json::json!(n));
        geaendert = true;
    }
    geaendert
}

async fn enrich_clan_badges(body: Bytes, pool: &sqlx::PgPool, game: GameType) -> Bytes {
    let mut value: serde_json::Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => return body,
    };

    let clans = match value.as_array_mut() {
        Some(arr) => arr,
        None => return body,
    };

    let prefix = get_cache_prefix(game);
    let mut modified = false;

    for clan in clans.iter_mut() {
        let obj = match clan.as_object_mut() {
            Some(o) => o,
            None => continue,
        };

        // Get clan tag to look up Supercell cache
        let tag = match obj.get("tag").and_then(|t| t.as_str()) {
            Some(t) => t.to_string(),
            None => continue,
        };

        let encoded = encode_tag(&tag);
        let cache_key = format!("{}:supercell:/clans/{}", prefix, encoded);

        if let Ok(Some((sc_body, _))) =
            sqlx::query_as::<_, (Vec<u8>, i32)>("SELECT body, status FROM cache WHERE key = $1")
                .bind(&cache_key)
                .fetch_optional(pool)
                .await
        {
            if let Ok(sc_json) = serde_json::from_slice::<serde_json::Value>(&sc_body) {
                modified |= ergaenze_aus_supercell(obj, &sc_json, game);
            }
        }
    }

    if modified {
        if let Ok(enriched) = serde_json::to_vec(&value) {
            return Bytes::from(enriched);
        }
    }
    body
}

/// Steht eines der eigenen Konten in dieser Mitgliederliste? Ausgewertet wird
/// nur die Liste selbst (oberste Ebene oder `members`), nicht verschachtelte
/// `clans` — dort können fremde Clans mit drinstehen.
pub(crate) fn konto_in_liste(body: &[u8], eigene: &[String]) -> bool {
    if eigene.is_empty() {
        return false;
    }
    let Ok(wert) = serde_json::from_slice::<serde_json::Value>(body) else {
        return false;
    };
    let liste = match &wert {
        serde_json::Value::Array(a) => a,
        serde_json::Value::Object(o) => match o.get("members").and_then(|m| m.as_array()) {
            Some(a) => a,
            None => return false,
        },
        _ => return false,
    };
    let norm = |t: &str| t.trim().trim_start_matches('#').to_uppercase();
    let eigene: Vec<String> = eigene.iter().map(|t| norm(t)).filter(|t| !t.is_empty()).collect();
    liste.iter().any(|m| {
        m.get("tag")
            .and_then(|t| t.as_str())
            .is_some_and(|t| eigene.contains(&norm(t)))
    })
}

// Function to filter out specific fields from member data
pub fn filter_member_data(
    body: Bytes,
    exempt_tags: &[String],
    user_role: Option<&str>,
    can_view_clan_kickpoints: bool,
) -> Bytes {
    use crate::auth::has_required_role;

    // Coleaders and higher see everything
    if has_required_role(user_role, "COLEADER") {
        return body;
    }

    if let Ok(mut value) = serde_json::from_slice::<serde_json::Value>(&body) {
        let mut modified = false;
        let is_member = has_required_role(user_role, "MEMBER");

        let process_obj = |obj: &mut serde_json::Map<String, serde_json::Value>, tag: &str| {
            if exempt_tags.iter().any(|et| et == tag) {
                return false;
            }

            // Always remove internal DB fields
            obj.remove("clanDB");

            if can_view_clan_kickpoints {
                // For same-clan viewers: expose summary fields, not the full member-list history payload.
                if let Some(akp) = obj.get("activeKickpoints").and_then(|v| v.as_array()) {
                    let sum: i64 = akp
                        .iter()
                        .filter_map(|kp| kp.get("amount").and_then(|a| a.as_i64()))
                        .sum();
                    obj.insert(
                        "activeKickpointsCount".to_string(),
                        serde_json::json!(akp.len()),
                    );
                    obj.insert("activeKickpointsSum".to_string(), serde_json::json!(sum));
                }
                obj.remove("activeKickpoints");
            } else {
                obj.remove("totalKickpoints");
                obj.remove("activeKickpoints");
                obj.remove("activeKickpointsCount");
                obj.remove("activeKickpointsSum");
            }

            if is_member {
                // Hide raw IDs for members, but keep basic linked-account presentation fields.
                if obj.contains_key("userId") {
                    obj.insert("isLinked".to_string(), serde_json::json!(true));
                }
                obj.remove("userId");
                obj.remove("discordId");
            } else {
                obj.remove("userId");
                obj.remove("discordId");
                obj.remove("nickname");
                obj.remove("avatar");
            }
            true
        };

        let is_coleader = has_required_role(user_role, "COLEADER");

        if let Some(arr) = value.as_array_mut() {
            arr.retain(|m| {
                if is_coleader {
                    return true;
                }
                !m.get("isHidden").and_then(|v| v.as_bool()).unwrap_or(false)
            });
            for member in arr {
                if let Some(obj) = member.as_object_mut() {
                    let tag = obj
                        .get("tag")
                        .and_then(|t| t.as_str())
                        .unwrap_or("")
                        .to_string();
                    if process_obj(obj, &tag) {
                        modified = true;
                    }
                }
            }
        } else if let Some(obj) = value.as_object_mut() {
            // Handle wrapper objects like { "members": [...] } or { "clans": [ { "members": [...] } ] }
            if let Some(m_arr) = obj.get_mut("members").and_then(|v| v.as_array_mut()) {
                m_arr.retain(|m| {
                    if is_coleader {
                        return true;
                    }
                    !m.get("isHidden").and_then(|v| v.as_bool()).unwrap_or(false)
                });
                for member in m_arr {
                    if let Some(m_obj) = member.as_object_mut() {
                        let tag = m_obj
                            .get("tag")
                            .and_then(|t| t.as_str())
                            .unwrap_or("")
                            .to_string();
                        if process_obj(m_obj, &tag) {
                            modified = true;
                        }
                    }
                }
            }

            // Important: we re-borrow obj here AFTER m_arr is dropped
            if let Some(c_arr) = obj.get_mut("clans").and_then(|v| v.as_array_mut()) {
                for clan in c_arr {
                    if let Some(m_arr) = clan.get_mut("members").and_then(|v| v.as_array_mut()) {
                        m_arr.retain(|m| {
                            if is_coleader {
                                return true;
                            }
                            !m.get("isHidden").and_then(|v| v.as_bool()).unwrap_or(false)
                        });
                        for member in m_arr {
                            if let Some(m_obj) = member.as_object_mut() {
                                let tag = m_obj
                                    .get("tag")
                                    .and_then(|t| t.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                if process_obj(m_obj, &tag) {
                                    modified = true;
                                }
                            }
                        }
                    }
                }
            }

            // Also check if the top-level object itself is a player
            if obj.contains_key("tag")
                && (obj.contains_key("role") || obj.contains_key("townHallLevel"))
            {
                let tag = obj
                    .get("tag")
                    .and_then(|t| t.as_str())
                    .unwrap_or("")
                    .to_string();
                if process_obj(obj, &tag) {
                    modified = true;
                }
            }
        }

        if modified && let Ok(filtered) = serde_json::to_vec(&value) {
            return Bytes::from(filtered);
        }
    }
    body
}

/// Was ein Bot auf eine Leseanfrage geantwortet hat.
pub enum BotAntwort {
    /// 200. Der Körper (bei Brawl Stars schon in Clan-Sprache), auch im
    /// Zwischenspeicher abgelegt.
    Da(Bytes),
    /// 404: der Bot kennt es nicht (mehr). Bei `/api/users/{id}` heißt das
    /// „keine verknüpften Konten“ — eine Antwort, kein Ausfall.
    Unbekannt,
    /// Alles andere: nicht erreichbar, 5xx, 401 …
    Fehler(String),
}

/// Einen Bot frisch fragen und eine 200 im Zwischenspeicher ablegen.
pub async fn frage_bot(data: &AppState, game: GameType, url_path: &str) -> BotAntwort {
    let prefix = get_cache_prefix(game);
    let upstream_url = get_upstream_url(data, game);
    let token = get_upstream_token(data, game);
    let full_url = format_url(upstream_url, &aussen_pfad(game, url_path));

    match data
        .client
        .get(&full_url)
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
    {
        Ok(res) => {
            let status = res.status().as_u16();
            let mut body = match res.bytes().await {
                Ok(b) => b,
                Err(e) => return BotAntwort::Fehler(e.to_string()),
            };

            // Die Antwort des BS-Bots auf die Clan-Sprache umschreiben, bevor sie in
            // den Cache geht. Ab hier sieht der Rest der Website ueberall dasselbe.
            if game == GameType::BrawlStars
                && let Ok(mut wert) = serde_json::from_slice::<serde_json::Value>(&body)
            {
                vereinheitliche_feldnamen(&mut wert);
                if let Ok(neu) = serde_json::to_vec(&wert) {
                    body = Bytes::from(neu);
                }
            }

            if status == 200 {
                let timestamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs() as i64;

                let cache_key = format!("{}:upstream:{}", prefix, url_path);

                let _ = sqlx::query(
                    "INSERT INTO cache (key, body, status, updated_at) 
                 VALUES ($1, $2, $3, $4)
                 ON CONFLICT (key) DO UPDATE SET 
                    body = EXCLUDED.body, 
                    status = EXCLUDED.status, 
                    updated_at = EXCLUDED.updated_at",
                )
                .bind(&cache_key)
                .bind(body.to_vec())
                .bind(status as i32)
                .bind(timestamp)
                .execute(&data.db_pool)
                .await;

                BotAntwort::Da(body)
            } else {
                let err_msg = format!("Upstream {} returned status {}", full_url, status);
                eprintln!("Background Refresh: {}", err_msg);
                if status == 404 {
                    BotAntwort::Unbekannt
                } else {
                    BotAntwort::Fehler(err_msg)
                }
            }
        }
        Err(e) => BotAntwort::Fehler(e.to_string()),
    }
}

// Update upstream cache (bot server)
pub async fn update_upstream_cache(
    data: &AppState,
    game: GameType,
    url_path: &str,
) -> Result<Bytes, String> {
    match frage_bot(data, game, url_path).await {
        BotAntwort::Da(body) => Ok(body),
        BotAntwort::Unbekannt => Err(format!("Upstream {} returned status 404", url_path)),
        BotAntwort::Fehler(e) => Err(e),
    }
}

/// Nutzerdaten eines Bots (`/api/users/{id}`), frisch und gebremst.
///
/// Anders als `get_cached_or_update_upstream_cache` gibt es hier keinen
/// Rückfall auf den alten Stand, wenn der Bot 404 sagt: das heißt bei den Bots
/// „keine verknüpften Konten mehr“. Der alte Eintrag wird dann gelöscht —
/// sonst schrieb `/api/me/accounts` entknüpfte Konten aus dem Speicher zurück
/// nach `users`, und mit ihnen die Sicht auf deren Kickpunkte und Discord-Bezug.
pub async fn nutzer_vom_bot(data: &AppState, game: GameType, discord_id: &str) -> BotAntwort {
    let url_path = format!("/api/users/{}", discord_id);
    let jetzt = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    if !UPSTREAM_BREMSE.darf(jetzt) {
        return BotAntwort::Fehler("Abrufbremse".into());
    }
    let antwort = frage_bot(data, game, &url_path).await;
    if let BotAntwort::Unbekannt = antwort {
        let _ = sqlx::query("DELETE FROM cache WHERE key = $1")
            .bind(format!("{}:upstream:{}", get_cache_prefix(game), url_path))
            .execute(&data.db_pool)
            .await;
    }
    antwort
}

pub async fn get_cached_or_update_supercell_cache(
    data: &AppState,
    game: GameType,
    url_path: &str,
    ttl_seconds: i64,
) -> Result<Bytes, String> {
    let prefix = get_cache_prefix(game);
    let cache_key = format!("{}:supercell:{}", prefix, url_path);

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;

    let cached_result =
        sqlx::query_as::<_, (Vec<u8>, i64)>("SELECT body, updated_at FROM cache WHERE key = $1")
            .bind(&cache_key)
            .fetch_optional(&data.db_pool)
            .await;

    if let Ok(Some((body, updated_at))) = &cached_result
        && now - updated_at < ttl_seconds
    {
        return Ok(Bytes::from(body.clone()));
    }

    if !SUPERCELL_BREMSE.darf(now as u64) {
        if let Ok(Some((body, _))) = cached_result {
            return Ok(Bytes::from(body));
        }
        return Err("Abrufbremse: zu viele Abrufe, bitte gleich nochmal".into());
    }

    match update_supercell_cache(data, game, url_path).await {
        Ok(body) => Ok(body),
        Err(e) => {
            // Fallback to expired cache on error
            if let Ok(Some((body, _))) = cached_result {
                return Ok(Bytes::from(body));
            }
            Err(e)
        }
    }
}

pub async fn get_cached_or_update_upstream_cache(
    data: &AppState,
    game: GameType,
    url_path: &str,
    ttl_seconds: i64,
) -> Result<Bytes, String> {
    let prefix = get_cache_prefix(game);
    let cache_key = format!("{}:upstream:{}", prefix, url_path);

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;

    let cached_result =
        sqlx::query_as::<_, (Vec<u8>, i64)>("SELECT body, updated_at FROM cache WHERE key = $1")
            .bind(&cache_key)
            .fetch_optional(&data.db_pool)
            .await;

    if let Ok(Some((body, updated_at))) = &cached_result
        && now - updated_at < ttl_seconds
    {
        return Ok(Bytes::from(body.clone()));
    }

    if !UPSTREAM_BREMSE.darf(now as u64) {
        if let Ok(Some((body, _))) = cached_result {
            return Ok(Bytes::from(body));
        }
        return Err("Abrufbremse: zu viele Abrufe, bitte gleich nochmal".into());
    }

    match update_upstream_cache(data, game, url_path).await {
        Ok(body) => Ok(body),
        Err(e) => {
            // Fallback to expired cache on error
            if let Ok(Some((body, _))) = cached_result {
                return Ok(Bytes::from(body));
            }
            Err(e)
        }
    }
}

pub async fn forward_request(data: &AppState, game: GameType, url_path: &str) -> HttpResponse {
    forward_request_with_filter(data, game, url_path, None, &[]).await
}

pub async fn forward_request_with_filter(
    data: &AppState,
    game: GameType,
    url_path: &str,
    user_role: Option<&str>,
    exempt_tags: &[String],
) -> HttpResponse {
    // Ein geschlossener Clan verschwindet nicht nur aus der Liste: auch der
    // Direktlink auf seine Seite und seine Mitglieder soll ins Leere laufen.
    // Sonst waere er weiterhin erreichbar, nur ohne Verweis darauf.
    let teile: Vec<&str> = url_path.split('/').collect();
    if teile.len() >= 4
        && teile[1] == "api"
        && teile[2] == "clans"
        && ist_geschlossen(&data.geschlossene_clans, teile[3])
    {
        return HttpResponse::NotFound().json(ErrorResponse {
            error: "Clan not found".into(),
        });
    }

    let prefix = get_cache_prefix(game);
    // Map /members-lite request to /members cache key
    let stripped_path = url_path.replace("/members-lite", "/members");
    let cache_key = format!("{}:upstream:{}", prefix, stripped_path);

    // Serve from cache ONLY
    let result =
        sqlx::query_as::<_, (Vec<u8>, i32)>("SELECT body, status FROM cache WHERE key = $1")
            .bind(&cache_key)
            .fetch_optional(&data.db_pool)
            .await;

    match result {
        Ok(Some((body, status))) => {
            let mut body = Bytes::from(body);

            let parts: Vec<&str> = url_path.split('/').collect();
            let is_clan_path = url_path == "/api/clans"
                || (parts.len() == 4 && parts[1] == "api" && parts[2] == "clans");
            let is_member_path = (parts.len() == 5
                && parts[1] == "api"
                && parts[2] == "clans"
                && (parts[4] == "members"
                    || parts[4] == "war-members"
                    || parts[4] == "raid-members"
                    || parts[4] == "cwl-members"
                    || parts[4] == "members-lite"))
                || (parts.len() == 4 && parts[1] == "api" && parts[2] == "players");

            if is_clan_path {
                body = filter_clan_data(
                    body,
                    game,
                    !crate::auth::has_required_role(user_role, "MEMBER"),
                    &data.geschlossene_clans,
                );
                // Enrich clan list with badge data from Supercell API cache
                body = enrich_clan_badges(body, &data.db_pool, game).await;
            } else if is_member_path {
                // Kickpunkt-Zusammenfassungen nur für Vize+ oder wer selbst mit
                // einem Konto in genau dieser Liste steht — dieselbe Regel wie in
                // `get_clan_members_impl` und bei den Spieler-Kickpunkten. Bis
                // 10.12.2026 stand hier "jedes Mitglied irgendeines Clans", womit
                // über /members-lite die Kickpunkte jedes Clans offenlagen.
                let gleicher_clan = crate::auth::has_required_role(user_role, "COLEADER")
                    || (crate::auth::has_required_role(user_role, "MEMBER")
                        && konto_in_liste(&body, exempt_tags));
                body = filter_member_data(body, exempt_tags, user_role, gleicher_clan);
            }

            let status = StatusCode::from_u16(status as u16).unwrap_or(StatusCode::OK);
            HttpResponse::build(status)
                .content_type("application/json")
                .body(body)
        }
        Ok(None) => HttpResponse::ServiceUnavailable().json(ErrorResponse {
            error: "Data not yet available in cache. Background refresh is in progress.".into(),
        }),
        Err(e) => {
            error!("Database error: {}", e);
            HttpResponse::InternalServerError().json(ErrorResponse {
                error: "Internal Database Error".into(),
            })
        }
    }
}

// Update Supercell API cache
pub async fn update_supercell_cache(
    data: &AppState,
    game: GameType,
    url_path: &str,
) -> Result<Bytes, String> {
    let prefix = get_cache_prefix(game);
    let api_url = get_supercell_api_url(game);
    let token = get_supercell_token(data, game);
    let full_url = format!("{}{}", api_url, aussen_pfad(game, url_path));

    match data
        .client
        .get(&full_url)
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
    {
        Ok(res) => {
            let status = res.status().as_u16();
            let mut body = res.bytes().await.map_err(|e| e.to_string())?;

            // Brawl-Stars-Clubs auf die Clan-Form bringen, bevor sie in den
            // Cache gehen — danach ist die Herkunft nirgends mehr zu merken.
            if game == GameType::BrawlStars
                && let Ok(mut wert) = serde_json::from_slice::<serde_json::Value>(&body)
            {
                vereinheitliche_supercell_club(&mut wert);
                if let Ok(neu) = serde_json::to_vec(&wert) {
                    body = Bytes::from(neu);
                }
            }

            if status == 200 {
                let timestamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs() as i64;

                let cache_key = format!("{}:supercell:{}", prefix, url_path);

                let _ = sqlx::query(
                    "INSERT INTO cache (key, body, status, updated_at) 
                 VALUES ($1, $2, $3, $4)
                 ON CONFLICT (key) DO UPDATE SET 
                    body = EXCLUDED.body, 
                    status = EXCLUDED.status, 
                    updated_at = EXCLUDED.updated_at",
                )
                .bind(&cache_key)
                .bind(body.to_vec())
                .bind(status as i32)
                .bind(timestamp)
                .execute(&data.db_pool)
                .await;

                Ok(body)
            } else {
                let err_msg = format!("Supercell {} returned status {}", full_url, status);
                eprintln!("Background Refresh: {}", err_msg);
                Err(err_msg)
            }
        }
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Abrufbremse, clan_tag_normalisiert, ergaenze_aus_supercell, filter_clan_data,
        filter_member_data, ist_geschlossen, konto_in_liste,
    };
    use crate::models::GameType;
    use bytes::Bytes;

    #[test]
    fn tags_kommen_in_drei_schreibweisen_an() {
        // aus der URL, aus der .env, aus der Upstream-Antwort
        for eingabe in ["%232rujpg9jc", "2RUJPG9JC", "#2RUJPG9JC", " #2rujpg9jc "] {
            assert_eq!(clan_tag_normalisiert(eingabe), "#2RUJPG9JC");
        }
    }

    #[test]
    fn geschlossen_erkennt_unabhaengig_von_der_raute() {
        let geschlossene = vec!["#2RUJPG9JC".to_string()];
        assert!(ist_geschlossen(&geschlossene, "#2RUJPG9JC"));
        assert!(ist_geschlossen(&geschlossene, "%232RUJPG9JC"));
        assert!(!ist_geschlossen(&geschlossene, "#2YVPC20UY"));
        assert!(!ist_geschlossen(&[], "#2RUJPG9JC"));
    }

    #[test]
    fn geschlossener_clan_faellt_aus_der_liste() {
        let liste = br##"[{"tag":"#2YVPC20UY","nameDB":"LOST 6"},{"tag":"#2RUJPG9JC","nameDB":"LOST 8"}]"##;
        let raus = filter_clan_data(
            Bytes::from_static(liste),
            GameType::ClashOfClans,
            false,
            &["#2RUJPG9JC".to_string()],
        );
        let wert: serde_json::Value = serde_json::from_slice(&raus).unwrap();
        let tags: Vec<&str> = wert
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["tag"].as_str().unwrap())
            .collect();
        assert_eq!(tags, vec!["#2YVPC20UY"]);
    }

    #[test]
    fn ohne_eintrag_bleibt_die_liste_vollstaendig() {
        let liste = br##"[{"tag":"#2YVPC20UY","nameDB":"LOST 6"},{"tag":"#2RUJPG9JC","nameDB":"LOST 8"}]"##;
        let raus = filter_clan_data(
            Bytes::from_static(liste),
            GameType::ClashOfClans,
            false,
            &[],
        );
        let wert: serde_json::Value = serde_json::from_slice(&raus).unwrap();
        assert_eq!(wert.as_array().unwrap().len(), 2);
    }

    const LISTE: &[u8] = br##"[{"tag":"#AAA","totalKickpoints":3,"activeKickpoints":[{"amount":2}],"userId":"1"},{"tag":"#BBB","totalKickpoints":1,"activeKickpoints":[]}]"##;

    #[test]
    fn eigenes_konto_in_der_liste_wird_erkannt() {
        assert!(konto_in_liste(LISTE, &["#aaa".to_string()]));
        assert!(konto_in_liste(LISTE, &["BBB".to_string()]));
        assert!(!konto_in_liste(LISTE, &["#CCC".to_string()]));
        assert!(!konto_in_liste(LISTE, &[]));
        // Verpackt unter "members" zählt, unter "clans" nicht (fremde Clans).
        let verpackt = br##"{"members":[{"tag":"#AAA"}]}"##;
        assert!(konto_in_liste(verpackt, &["#AAA".to_string()]));
        let fremd = br##"{"clans":[{"members":[{"tag":"#AAA"}]}]}"##;
        assert!(!konto_in_liste(fremd, &["#AAA".to_string()]));
        assert!(!konto_in_liste(b"kein json", &["#AAA".to_string()]));
    }

    #[test]
    fn mitglied_eines_anderen_clans_sieht_keine_kickpunkte() {
        // So rechnet forward_request_with_filter: Mitglied, aber kein Konto in der Liste.
        let eigene = vec!["#ZZZ".to_string()];
        let gleicher_clan = konto_in_liste(LISTE, &eigene);
        assert!(!gleicher_clan);
        let raus = filter_member_data(Bytes::from_static(LISTE), &eigene, Some("MEMBER"), gleicher_clan);
        let wert: serde_json::Value = serde_json::from_slice(&raus).unwrap();
        for m in wert.as_array().unwrap() {
            assert!(m.get("totalKickpoints").is_none(), "{m}");
            assert!(m.get("activeKickpointsSum").is_none(), "{m}");
            assert!(m.get("userId").is_none(), "{m}");
        }
    }

    #[test]
    fn mitglied_desselben_clans_sieht_die_zusammenfassung() {
        let eigene = vec!["#BBB".to_string()];
        let gleicher_clan = konto_in_liste(LISTE, &eigene);
        assert!(gleicher_clan);
        let raus = filter_member_data(Bytes::from_static(LISTE), &eigene, Some("MEMBER"), gleicher_clan);
        let wert: serde_json::Value = serde_json::from_slice(&raus).unwrap();
        let aaa = &wert.as_array().unwrap()[0];
        assert_eq!(aaa["activeKickpointsSum"], 2);
        assert!(aaa.get("activeKickpoints").is_none());
        assert!(aaa.get("userId").is_none());
    }

    #[test]
    fn abrufbremse_haelt_das_fenster_ein() {
        let b = Abrufbremse::neu("probe", 3, 10);
        // drei im Fenster 100..109 erlaubt, der vierte nicht
        assert!(b.darf(100));
        assert!(b.darf(105));
        assert!(b.darf(109));
        assert!(!b.darf(109));
        assert!(!b.darf(109));
        // neues Fenster: wieder frei
        assert!(b.darf(110));
        assert!(b.darf(111));
        assert!(b.darf(119));
        assert!(!b.darf(119));
        // lange Pause dazwischen
        assert!(b.darf(10_000));
    }

    #[test]
    fn clanliste_bekommt_mitgliederzahl_aus_dem_spiel() {
        // LOST 5 am 10.12.2026: Bot-Liste 54, ingame 43
        let mut obj = serde_json::json!({"tag": "#2QC0QQPQ2", "nameDB": "LOST 5"})
            .as_object()
            .unwrap()
            .clone();
        let sc = serde_json::json!({"members": 43, "badgeUrls": {"small": "s"}});
        assert!(ergaenze_aus_supercell(&mut obj, &sc, GameType::ClashOfClans));
        assert_eq!(obj["mitgliederImSpiel"], 43);
        assert_eq!(obj["badgeUrls"]["small"], "s");
    }

    #[test]
    fn mitgliederzahl_auch_wenn_wappen_schon_da_und_bei_bs_liste() {
        let mut obj = serde_json::json!({"tag": "#X", "badgeUrls": {"small": "alt"}})
            .as_object()
            .unwrap()
            .clone();
        let sc = serde_json::json!({"members": [{"tag": "#A"}, {"tag": "#B"}], "badgeUrls": {"small": "neu"}});
        assert!(ergaenze_aus_supercell(&mut obj, &sc, GameType::BrawlStars));
        assert_eq!(obj["mitgliederImSpiel"], 2);
        assert_eq!(obj["badgeUrls"]["small"], "alt", "vorhandenes Wappen bleibt");
    }

    #[test]
    fn ohne_zahl_im_speicher_kein_feld() {
        let mut obj = serde_json::json!({"tag": "#X", "badgeUrls": {}})
            .as_object()
            .unwrap()
            .clone();
        assert!(!ergaenze_aus_supercell(&mut obj, &serde_json::json!({}), GameType::ClashOfClans));
        assert!(!obj.contains_key("mitgliederImSpiel"));
    }
}
