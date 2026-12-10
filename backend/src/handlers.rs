use crate::auth::{AuthenticatedUser, OptionalAuthenticatedUser, has_required_role};
use crate::models::{AppState, ErrorResponse, GameType};
use crate::utils::{
    BotAntwort, encode_tag, nutzer_vom_bot, filter_member_data, forward_request, forward_request_with_filter,
    get_cached_or_update_supercell_cache, get_cached_or_update_upstream_cache,
    update_upstream_cache,
};
use actix_web::{HttpResponse, Responder, web};
use bytes::Bytes;
use futures_util::future::join_all;
use log::error;

// ============================================================================
// CLASH OF CLANS HANDLERS
// ============================================================================

// 1. Get All CoC Clans
pub async fn get_coc_clans(
    data: web::Data<AppState>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    let user_role = opt_user
        .user
        .as_ref()
        .and_then(|u| u.claims.role.as_deref());
    forward_request_with_filter(&data, GameType::ClashOfClans, "/api/clans", user_role, &[]).await
}

// 2. Get CoC Clan Info
pub async fn get_coc_clan_info(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    _opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    get_clan_info_impl(&data, &tag, GameType::ClashOfClans).await
}

// 2b. Get CoC Clan Config
pub async fn get_coc_clan_config(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    get_clan_config_impl(&data, &tag, opt_user, GameType::ClashOfClans).await
}

// 3. Get CoC Clan Members
pub async fn get_coc_clan_members(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    get_clan_members_impl(&data, &tag, opt_user, GameType::ClashOfClans).await
}

// 3b. Get CoC Clan Members Lite (No Supercell API data)
pub async fn get_coc_clan_members_lite(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    get_clan_members_lite_impl(&data, &tag, opt_user, GameType::ClashOfClans).await
}

// 4. Get CoC Clan Kickpoint Reasons
pub async fn get_coc_clan_kickpoint_reasons(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    user: AuthenticatedUser,
) -> impl Responder {
    get_clan_kickpoint_reasons_impl(&data, &tag, user, GameType::ClashOfClans).await
}

/// Die Listening Events eines Clans, samt denen seiner Nebenclans.
///
/// Bewusst ohne Zwischenspeicher: der Bot rechnet für jedes Event aus, wann es
/// das nächste Mal feuert, und das dauert rund zwei Sekunden für einen ganzen
/// Clan. Ein Zwischenspeicher würde das auf null drücken und dafür nach jeder
/// Änderung den alten Stand zeigen — genau in dem Moment, in dem jemand
/// hinsieht, um zu prüfen, ob seine Änderung angekommen ist.
pub async fn get_coc_clan_listening_events(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    user: AuthenticatedUser,
) -> impl Responder {
    // Geschlossene Clans auch hier: die Route geht am Zwischenspeicher und
    // damit an der Prüfung in `forward_request_with_filter` vorbei.
    if let Some(aus) = crate::utils::gesperrter_clan(&data.geschlossene_clans, &tag) {
        return aus;
    }
    if !has_required_role(user.claims.role.as_deref(), "COLEADER") {
        return HttpResponse::Forbidden().json(ErrorResponse {
            error: "Access denied: Requires COLEADER or higher role".into(),
        });
    }

    let encoded_tag = encode_tag(&tag);
    // Absichtlich am Zwischenspeicher vorbei: `forward_request` liest nur, was
    // der Hintergrundlauf abgelegt hat, und der holt diese Adresse gar nicht.
    // Wichtiger ist aber der Inhalt — der Bot rechnet für jedes Event aus, wann
    // es das nächste Mal feuert, und ein zwischengespeicherter Stand zeigte
    // genau dann alte Zeiten, wenn jemand nachsieht, ob seine Änderung
    // angekommen ist. Zwei Sekunden pro Aufruf sind der Preis dafür.
    match update_upstream_cache(
        &data,
        GameType::ClashOfClans,
        &format!("/api/clans/{}/listeningevents", encoded_tag),
    )
    .await
    {
        Ok(body) => HttpResponse::Ok()
            .content_type("application/json")
            .body(body),
        Err(e) => {
            log::error!("Listening Events für {} nicht abrufbar: {}", tag, e);
            HttpResponse::BadGateway().json(ErrorResponse {
                error: "Der Bot ist gerade nicht erreichbar".into(),
            })
        }
    }
}

// 5. Get CoC Clan War Members
pub async fn get_coc_clan_war_members(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    let encoded_tag = encode_tag(&tag);
    let user_role = opt_user
        .user
        .as_ref()
        .and_then(|u| u.claims.role.as_deref());
    let exempt_tags = opt_user
        .user
        .as_ref()
        .map(|u| u.linked_players.as_slice())
        .unwrap_or(&[]);
    forward_request_with_filter(
        &data,
        GameType::ClashOfClans,
        &format!("/api/clans/{}/war-members", encoded_tag),
        user_role,
        exempt_tags,
    )
    .await
}

// 6. Get CoC Raid Members
pub async fn get_coc_raid_members(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    let encoded_tag = encode_tag(&tag);
    let user_role = opt_user
        .user
        .as_ref()
        .and_then(|u| u.claims.role.as_deref());
    let exempt_tags = opt_user
        .user
        .as_ref()
        .map(|u| u.linked_players.as_slice())
        .unwrap_or(&[]);
    forward_request_with_filter(
        &data,
        GameType::ClashOfClans,
        &format!("/api/clans/{}/raid-members", encoded_tag),
        user_role,
        exempt_tags,
    )
    .await
}

// 7. Get CoC CWL Members
pub async fn get_coc_cwl_members(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    let encoded_tag = encode_tag(&tag);
    let user_role = opt_user
        .user
        .as_ref()
        .and_then(|u| u.claims.role.as_deref());
    let exempt_tags = opt_user
        .user
        .as_ref()
        .map(|u| u.linked_players.as_slice())
        .unwrap_or(&[]);
    forward_request_with_filter(
        &data,
        GameType::ClashOfClans,
        &format!("/api/clans/{}/cwl-members", encoded_tag),
        user_role,
        exempt_tags,
    )
    .await
}

// 8. Get CoC Player
pub async fn get_coc_player(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    get_player_impl(&data, &tag, opt_user, GameType::ClashOfClans).await
}

// 8b. Get CoC Player Identity
pub async fn get_coc_player_identity(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    get_player_identity_impl(&data, &tag, opt_user, GameType::ClashOfClans).await
}

// 8c. Get CoC Player Kickpoints
pub async fn get_coc_player_kickpoints(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    get_player_kickpoints_impl(&data, &tag, opt_user, GameType::ClashOfClans).await
}

// 8d. Get CoC Player Kickpoints Details
pub async fn get_coc_player_kickpoints_details(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    get_player_kickpoints_details_impl(&data, &tag, opt_user, GameType::ClashOfClans).await
}

// ============================================================================
// CLASH ROYALE HANDLERS
// ============================================================================

// 1. Get All CR Clans
pub async fn get_cr_clans(
    data: web::Data<AppState>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    let user_role = opt_user
        .user
        .as_ref()
        .and_then(|u| u.claims.role.as_deref());
    forward_request_with_filter(&data, GameType::ClashRoyale, "/api/clans", user_role, &[]).await
}

// 2. Get CR Clan Info
pub async fn get_cr_clan_info(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    _opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    get_clan_info_impl(&data, &tag, GameType::ClashRoyale).await
}

/// Die Clanfuehrung ueber alle CR-Clans hinweg (Issue #24).
///
/// Warum das noetig ist: In Clash Royale verwalten Vize und Anfuehrer alle
/// Clans gemeinsam. Die Mitgliederliste eines einzelnen Clans zeigt aber nur,
/// welcher ihrer Accounts zufaellig dort steht — bei LOST CR 4 etwa ein
/// Viertaccount als "Anfuehrer". Der CR-Manager beantwortet die Frage richtig:
/// er geht ueber die Discord-Rollen und nennt je Person ihren hoechsten
/// Account.
///
/// Angemeldet sein ist Pflicht, denn die Antwort nennt Discord-IDs. Das ist
/// dieselbe Schwelle wie bei den Mitgliederlisten, die den Discord-Bezug
/// ebenfalls nur Angemeldeten zeigen.
pub async fn get_cr_coleaders(
    data: web::Data<AppState>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    if opt_user.user.is_none() {
        return HttpResponse::Unauthorized().json(ErrorResponse {
            error: "Anmeldung erforderlich".into(),
        });
    }
    forward_request(&data, GameType::ClashRoyale, "/api/coleaders").await
}

// 2b. Get CR Clan Config
pub async fn get_cr_clan_config(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    get_clan_config_impl(&data, &tag, opt_user, GameType::ClashRoyale).await
}

// 3. Get CR Clan Members
pub async fn get_cr_clan_members(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    get_clan_members_impl(&data, &tag, opt_user, GameType::ClashRoyale).await
}

// 3b. Get CR Clan Members Lite (No Supercell API data)
pub async fn get_cr_clan_members_lite(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    get_clan_members_lite_impl(&data, &tag, opt_user, GameType::ClashRoyale).await
}

// 4. Get CR Clan Kickpoint Reasons
pub async fn get_cr_clan_kickpoint_reasons(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    user: AuthenticatedUser,
) -> impl Responder {
    get_clan_kickpoint_reasons_impl(&data, &tag, user, GameType::ClashRoyale).await
}

// 5. Get CR Player
pub async fn get_cr_player(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    get_player_impl(&data, &tag, opt_user, GameType::ClashRoyale).await
}

// 5b. Get CR Player Identity
pub async fn get_cr_player_identity(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    get_player_identity_impl(&data, &tag, opt_user, GameType::ClashRoyale).await
}

// 5c. Get CR Player Kickpoints
pub async fn get_cr_player_kickpoints(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    get_player_kickpoints_impl(&data, &tag, opt_user, GameType::ClashRoyale).await
}

// 5d. Get CR Player Kickpoints Details
pub async fn get_cr_player_kickpoints_details(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    get_player_kickpoints_details_impl(&data, &tag, opt_user, GameType::ClashRoyale).await
}

// ============================================================================
// BRAWL STARS HANDLERS
// ============================================================================

/// Ist der Brawl-Stars-Bot nicht konfiguriert, sagen die BS-Routen das klar,
/// statt eine leere Adresse anzurufen und mit einem Netzwerkfehler zu enden.
fn bs_nicht_konfiguriert(data: &web::Data<AppState>) -> Option<HttpResponse> {
    if data.upstream_bs_url.is_none() {
        return Some(HttpResponse::ServiceUnavailable().json(ErrorResponse {
            error: "Brawl Stars ist auf diesem Server nicht konfiguriert".into(),
        }));
    }
    None
}

// 1. Get All BS Clubs
pub async fn get_bs_clans(
    data: web::Data<AppState>,
    opt_user: OptionalAuthenticatedUser,
) -> HttpResponse {
    if let Some(aus) = bs_nicht_konfiguriert(&data) {
        return aus;
    }
    let user_role = opt_user
        .user
        .as_ref()
        .and_then(|u| u.claims.role.as_deref());
    forward_request_with_filter(&data, GameType::BrawlStars, "/api/clans", user_role, &[]).await
}

// 2. Get BS Club Info
pub async fn get_bs_clan_info(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    _opt_user: OptionalAuthenticatedUser,
) -> HttpResponse {
    if let Some(aus) = bs_nicht_konfiguriert(&data) {
        return aus;
    }
    get_clan_info_impl(&data, &tag, GameType::BrawlStars).await
}

// 2b. Get BS Club Config
pub async fn get_bs_clan_config(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> HttpResponse {
    if let Some(aus) = bs_nicht_konfiguriert(&data) {
        return aus;
    }
    get_clan_config_impl(&data, &tag, opt_user, GameType::BrawlStars).await
}

// 3. Get BS Club Members
pub async fn get_bs_clan_members(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> HttpResponse {
    if let Some(aus) = bs_nicht_konfiguriert(&data) {
        return aus;
    }
    get_clan_members_impl(&data, &tag, opt_user, GameType::BrawlStars).await
}

// 3b. Get BS Club Members Lite (No Supercell API data)
pub async fn get_bs_clan_members_lite(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> HttpResponse {
    if let Some(aus) = bs_nicht_konfiguriert(&data) {
        return aus;
    }
    get_clan_members_lite_impl(&data, &tag, opt_user, GameType::BrawlStars).await
}

// 4. Get BS Club Kickpoint Reasons
pub async fn get_bs_clan_kickpoint_reasons(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    user: AuthenticatedUser,
) -> HttpResponse {
    if let Some(aus) = bs_nicht_konfiguriert(&data) {
        return aus;
    }
    get_clan_kickpoint_reasons_impl(&data, &tag, user, GameType::BrawlStars).await
}

// 5. Get BS Player
pub async fn get_bs_player(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> HttpResponse {
    if let Some(aus) = bs_nicht_konfiguriert(&data) {
        return aus;
    }
    get_player_impl(&data, &tag, opt_user, GameType::BrawlStars).await
}

// 5b. Get BS Player Identity
pub async fn get_bs_player_identity(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> HttpResponse {
    if let Some(aus) = bs_nicht_konfiguriert(&data) {
        return aus;
    }
    get_player_identity_impl(&data, &tag, opt_user, GameType::BrawlStars).await
}

// 5c. Get BS Player Kickpoints
pub async fn get_bs_player_kickpoints(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> HttpResponse {
    if let Some(aus) = bs_nicht_konfiguriert(&data) {
        return aus;
    }
    get_player_kickpoints_impl(&data, &tag, opt_user, GameType::BrawlStars).await
}

// 5d. Get BS Player Kickpoints Details
pub async fn get_bs_player_kickpoints_details(
    data: web::Data<AppState>,
    tag: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> HttpResponse {
    if let Some(aus) = bs_nicht_konfiguriert(&data) {
        return aus;
    }
    get_player_kickpoints_details_impl(&data, &tag, opt_user, GameType::BrawlStars).await
}

// ============================================================================
// SHARED IMPLEMENTATION FUNCTIONS
// ============================================================================

fn get_cache_prefix(game: GameType) -> &'static str {
    match game {
        GameType::ClashOfClans => "coc",
        GameType::ClashRoyale => "cr",
        GameType::BrawlStars => "bs",
    }
}

fn normalize_tag(tag: &str) -> String {
    tag.trim().trim_start_matches('#').to_uppercase()
}

fn get_game_linked_tags(user: Option<&AuthenticatedUser>, game: GameType) -> &[String] {
    user.map(|u| match game {
        GameType::ClashRoyale => u.linked_cr_players.as_slice(),
        GameType::BrawlStars => u.linked_bs_players.as_slice(),
        GameType::ClashOfClans => u.linked_players.as_slice(),
    })
    .unwrap_or(&[])
}

async fn get_player_clan_tag(
    data: &web::Data<AppState>,
    player_tag: &str,
    game: GameType,
) -> Option<String> {
    let encoded_tag = encode_tag(player_tag);
    let supercell_url_path = format!("/players/{}", encoded_tag);

    if let Ok(body) =
        get_cached_or_update_supercell_cache(data, game, &supercell_url_path, 300).await
        && let Ok(player_json) = serde_json::from_slice::<serde_json::Value>(&body)
        && let Some(clan_tag) = player_json
            .get("clan")
            .and_then(|clan| clan.get("tag"))
            .and_then(|tag| tag.as_str())
    {
        return Some(clan_tag.to_string());
    }

    let upstream_url_path = format!("/api/players/{}", encoded_tag);
    if let Ok(body) = get_cached_or_update_upstream_cache(data, game, &upstream_url_path, 300).await
        && let Ok(player_json) = serde_json::from_slice::<serde_json::Value>(&body)
        && let Some(clan_tag) = player_json
            .get("clan")
            .and_then(|clan| clan.get("tag"))
            .and_then(|tag| tag.as_str())
    {
        return Some(clan_tag.to_string());
    }

    None
}

async fn user_has_linked_player_in_clan(
    data: &web::Data<AppState>,
    linked_tags: &[String],
    clan_tag: &str,
    game: GameType,
) -> bool {
    let normalized_clan_tag = normalize_tag(clan_tag);
    if normalized_clan_tag.is_empty() {
        return false;
    }

    let clan_checks = linked_tags.iter().map(|linked_tag| {
        let data = data.clone();
        let linked_tag = linked_tag.clone();
        let normalized_clan_tag = normalized_clan_tag.clone();
        async move {
            get_player_clan_tag(&data, &linked_tag, game)
                .await
                .map(|linked_clan_tag| normalize_tag(&linked_clan_tag) == normalized_clan_tag)
                .unwrap_or(false)
        }
    });

    join_all(clan_checks)
        .await
        .into_iter()
        .any(|is_match| is_match)
}

async fn can_view_player_kickpoints(
    data: &web::Data<AppState>,
    user: Option<&AuthenticatedUser>,
    player_tag: &str,
    player_clan_tag: Option<&str>,
    game: GameType,
) -> bool {
    let user_role = user.and_then(|u| u.claims.role.as_deref());
    if has_required_role(user_role, "COLEADER") {
        return true;
    }

    let linked_tags = get_game_linked_tags(user, game);
    let normalized_player_tag = normalize_tag(player_tag);
    if linked_tags
        .iter()
        .any(|linked_tag| normalize_tag(linked_tag) == normalized_player_tag)
    {
        return true;
    }

    let Some(player_clan_tag) = player_clan_tag else {
        return false;
    };

    user_has_linked_player_in_clan(data, linked_tags, player_clan_tag, game).await
}

async fn get_clan_info_impl(data: &web::Data<AppState>, tag: &str, game: GameType) -> HttpResponse {
    if let Some(aus) = crate::utils::gesperrter_clan(&data.geschlossene_clans, tag) {
        return aus;
    }
    let encoded_tag = encode_tag(tag);
    let supercell_url_path = format!("/clans/{}", encoded_tag);

    // 1. Get from Supercell cache (or update if missing/expired)
    // We use a relatively long TTL (1 hour) because background task should keep it fresh
    let sc_res = get_cached_or_update_supercell_cache(data, game, &supercell_url_path, 3600).await;

    let mut clan_json = match sc_res {
        Ok(body) => {
            serde_json::from_slice::<serde_json::Value>(&body).unwrap_or(serde_json::Value::Null)
        }
        Err(e) => {
            error!("Error fetching clan info: {}", e);
            return HttpResponse::NotFound().json(serde_json::json!({ "error": "Clan not found" }));
        }
    };

    // 2. Get from Upstream cache and merge
    let upstream_url_path = format!("/api/clans/{}", encoded_tag);
    let up_res = get_cached_or_update_upstream_cache(data, game, &upstream_url_path, 3600).await;

    if let Ok(up_body) = up_res
        && let Ok(up_json) = serde_json::from_slice::<serde_json::Value>(&up_body)
        && let (Some(sc_obj), Some(up_obj)) = (clan_json.as_object_mut(), up_json.as_object())
    {
        // Fields to merge from upstream (override or add)
        let fields_to_merge = [
            "nameDB",
            "index",
            "description",
            "maxKickpoints",
            "minSeasonWins",
            "kickpointsExpireAfterDays",
            "kickpointReasons",
        ];

        for field in &fields_to_merge {
            if let Some(val) = up_obj.get(*field) {
                sc_obj.insert((*field).to_string(), val.clone());
            }
        }
    }

    // Fix badgeUrl mismatch (singular vs plural)
    if let Some(obj) = clan_json.as_object_mut()
        && !obj.contains_key("badgeUrls")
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
    if let Some(obj) = clan_json.as_object_mut()
        && !obj.contains_key("badgeUrls")
        && let Some(badge_id) = obj.get("badgeId").and_then(|v| v.as_i64())
    {
        if let Some(url) = crate::utils::badge_url_from_id(badge_id, game) {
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

    HttpResponse::Ok().json(clan_json)
}

async fn get_clan_config_impl(
    data: &web::Data<AppState>,
    tag: &str,
    opt_user: OptionalAuthenticatedUser,
    game: GameType,
) -> HttpResponse {
    if let Some(aus) = crate::utils::gesperrter_clan(&data.geschlossene_clans, tag) {
        return aus;
    }
    let user_role = opt_user
        .user
        .as_ref()
        .and_then(|u| u.claims.role.as_deref());
    if !has_required_role(user_role, "MEMBER") {
        return HttpResponse::Forbidden().json(ErrorResponse {
            error: "Access denied: Requires MEMBER role".into(),
        });
    }

    let encoded_tag = encode_tag(tag);
    let prefix = get_cache_prefix(game);
    let upstream_url_path = format!("/api/clans/{}", encoded_tag);
    let cache_key = format!("{}:upstream:{}", prefix, upstream_url_path);

    let upstream_res = sqlx::query_as::<_, (Vec<u8>,)>("SELECT body FROM cache WHERE key = $1")
        .bind(&cache_key)
        .fetch_optional(&data.db_pool)
        .await;

    match upstream_res {
        Ok(Some((body,))) => {
            let json: serde_json::Value =
                serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null);
            if let Some(obj) = json.as_object() {
                let mut config = serde_json::Map::new();
                let fields = [
                    "maxKickpoints",
                    "minSeasonWins",
                    "kickpointsExpireAfterDays",
                    "kickpointReasons",
                ];
                for f in fields {
                    if let Some(v) = obj.get(f) {
                        config.insert(f.to_string(), v.clone());
                    }
                }
                return HttpResponse::Ok().json(config);
            }
            HttpResponse::NotFound().json(serde_json::json!({ "error": "Clan config not found" }))
        }
        _ => HttpResponse::NotFound()
            .json(serde_json::json!({ "error": "Clan config not found in cache" })),
    }
}

async fn get_clan_members_impl(
    data: &web::Data<AppState>,
    tag: &str,
    opt_user: OptionalAuthenticatedUser,
    game: GameType,
) -> HttpResponse {
    if let Some(aus) = crate::utils::gesperrter_clan(&data.geschlossene_clans, tag) {
        return aus;
    }
    let encoded_tag = encode_tag(tag);
    let prefix = get_cache_prefix(game);
    let user = opt_user.user.as_ref();
    let user_role = user.and_then(|u| u.claims.role.as_deref());
    let exempt_tags = get_game_linked_tags(user, game);

    let supercell_url_path = format!("/clans/{}", encoded_tag);
    let upstream_url_path = format!("/api/clans/{}/members", encoded_tag);

    // Get bodies from cache (or update if missing/expired)
    let supercell_res =
        get_cached_or_update_supercell_cache(data, game, &supercell_url_path, 3600).await;

    let upstream_res =
        get_cached_or_update_upstream_cache(data, game, &upstream_url_path, 3600).await;

    let mut supercell_members = match supercell_res {
        Ok(body) => {
            let json: serde_json::Value =
                serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null);
            json["memberList"].as_array().cloned().unwrap_or_default()
        }
        _ => vec![],
    };

    let upstream_body = match upstream_res {
        Ok(body) => body,
        _ => Bytes::new(),
    };

    let upstream_members_unfiltered: Vec<serde_json::Value> =
        serde_json::from_slice(&upstream_body).unwrap_or_default();

    let can_view_clan_kickpoints = has_required_role(user_role, "COLEADER")
        || exempt_tags.iter().any(|linked_tag| {
            let normalized_linked_tag = normalize_tag(linked_tag);

            supercell_members.iter().any(|member| {
                member
                    .get("tag")
                    .and_then(|tag| tag.as_str())
                    .map(|tag| normalize_tag(tag) == normalized_linked_tag)
                    .unwrap_or(false)
            }) || upstream_members_unfiltered.iter().any(|member| {
                member
                    .get("tag")
                    .and_then(|tag| tag.as_str())
                    .map(|tag| normalize_tag(tag) == normalized_linked_tag)
                    .unwrap_or(false)
            })
        });

    // Filter upstream members first (privacy logic)
    let filtered_upstream_body = filter_member_data(
        upstream_body,
        exempt_tags,
        user_role,
        can_view_clan_kickpoints,
    );
    let upstream_members: Vec<serde_json::Value> =
        serde_json::from_slice(&filtered_upstream_body).unwrap_or_default();

    // Helper to normalize tags for comparison (handle casing and # prefix)
    let normalize_member_tag = |t: &str| normalize_tag(t);

    // Track tags already processed from supercell
    let supercell_tags: Vec<String> = supercell_members
        .iter()
        .filter_map(|m| {
            m.get("tag")
                .and_then(|t| t.as_str())
                .map(&normalize_member_tag)
        })
        .collect();

    // Merge upstream data into supercell list
    for s_member in &mut supercell_members {
        if let Some(obj) = s_member.as_object_mut() {
            obj.insert("in_supercell".to_string(), serde_json::Value::Bool(true));
        }

        if let Some(tag_ref) = s_member.get("tag").and_then(|t| t.as_str()) {
            let member_tag = tag_ref.to_string();
            let norm_tag = normalize_member_tag(&member_tag);

            // Find matching upstream member
            if let Some(u_member) = upstream_members.iter().find(|m| {
                m.get("tag")
                    .and_then(|t| t.as_str())
                    .map(&normalize_member_tag)
                    == Some(norm_tag.clone())
            }) {
                if let (Some(s_obj), Some(u_obj)) = (s_member.as_object_mut(), u_member.as_object())
                {
                    s_obj.insert("in_upstream".to_string(), serde_json::Value::Bool(true));
                    let mut is_dirty = false;
                    for (k, v) in u_obj {
                        if !s_obj.contains_key(k) {
                            s_obj.insert(k.clone(), v.clone());
                        } else if k != "tag" {
                            // Check for differences in common fields
                            if k == "name" || k == "role" || k == "expLevel" {
                                let s_val = s_obj.get(k);

                                let is_truly_diff = match (k.as_str(), s_val, Some(v)) {
                                    ("name", Some(sv), Some(uv)) => sv.as_str() != uv.as_str(),
                                    ("role", Some(sv), Some(uv)) => {
                                        let s_role = sv.as_str().unwrap_or("").to_lowercase();
                                        let u_role = uv.as_str().unwrap_or("").to_lowercase();
                                        // Normalize roles: leader, coleader, admin/elder, member
                                        let norm_s = if s_role == "admin" || s_role == "elder" {
                                            "admin"
                                        } else {
                                            &s_role
                                        };
                                        let norm_u = if u_role == "admin" || u_role == "elder" {
                                            "admin"
                                        } else {
                                            &u_role
                                        };
                                        norm_s != norm_u
                                    }
                                    ("expLevel", Some(sv), Some(uv)) => {
                                        // Compare numeric values regardless of JSON type (string vs number)
                                        let s_num = sv
                                            .as_i64()
                                            .or_else(|| sv.as_str().and_then(|s| s.parse().ok()));
                                        let u_num = uv
                                            .as_i64()
                                            .or_else(|| uv.as_str().and_then(|s| s.parse().ok()));
                                        s_num != u_num
                                    }
                                    _ => false,
                                };

                                if is_truly_diff {
                                    is_dirty = true;
                                }
                            }
                            s_obj.insert(format!("upstream_{}", k), v.clone());
                        }
                    }
                    s_obj.insert("is_dirty".to_string(), serde_json::Value::Bool(is_dirty));
                    s_obj.insert("is_diff".to_string(), serde_json::Value::Bool(is_dirty));
                    s_obj.insert("is_new".to_string(), serde_json::Value::Bool(false));
                    s_obj.insert("is_left".to_string(), serde_json::Value::Bool(false));
                }
            } else if let Some(obj) = s_member.as_object_mut() {
                obj.insert("in_upstream".to_string(), serde_json::Value::Bool(false));
                obj.insert("is_dirty".to_string(), serde_json::Value::Bool(false));
                obj.insert("is_diff".to_string(), serde_json::Value::Bool(true));
                obj.insert("is_new".to_string(), serde_json::Value::Bool(true));
                obj.insert("is_left".to_string(), serde_json::Value::Bool(false));
            }

            // For CoC: Try to get additional data from player cache
            if game == GameType::ClashOfClans {
                let player_cache_key =
                    format!("{}:supercell:/players/{}", prefix, encode_tag(&member_tag));
                let player_res =
                    sqlx::query_as::<_, (Vec<u8>,)>("SELECT body FROM cache WHERE key = $1")
                        .bind(&player_cache_key)
                        .fetch_optional(&data.db_pool)
                        .await;

                if let Ok(Some((p_body,))) = player_res
                    && let Ok(p_json) = serde_json::from_slice::<serde_json::Value>(&p_body)
                    && let (Some(s_obj), Some(p_obj)) =
                        (s_member.as_object_mut(), p_json.as_object())
                {
                    if let Some(stars) = p_obj.get("warStars") {
                        s_obj.insert("warStars".to_string(), stars.clone());
                    }
                    if let Some(heroes) = p_obj.get("heroes") {
                        s_obj.insert("heroes".to_string(), heroes.clone());
                    }
                    if let Some(league) = p_obj.get("league") {
                        s_obj.insert("league".to_string(), league.clone());
                    }
                }
            }
        }
    }

    // Add members that are only in upstream (Left members)
    let mut final_members = supercell_members;
    for u_member in upstream_members {
        if let Some(u_tag) = u_member.get("tag").and_then(|t| t.as_str())
            && !supercell_tags.contains(&normalize_member_tag(u_tag))
        {
            let mut mixed_member = u_member.clone();
            if let Some(obj) = mixed_member.as_object_mut() {
                obj.insert("in_supercell".to_string(), serde_json::Value::Bool(false));
                obj.insert("in_upstream".to_string(), serde_json::Value::Bool(true));
                obj.insert("is_dirty".to_string(), serde_json::Value::Bool(false));
                obj.insert("is_diff".to_string(), serde_json::Value::Bool(true));
                obj.insert("is_new".to_string(), serde_json::Value::Bool(false));
                obj.insert("is_left".to_string(), serde_json::Value::Bool(true));

                // Cache check for left members to get their name/TH if bot is missing it
                let player_cache_key =
                    format!("{}:supercell:/players/{}", prefix, encode_tag(u_tag));
                let player_res =
                    sqlx::query_as::<_, (Vec<u8>,)>("SELECT body FROM cache WHERE key = $1")
                        .bind(&player_cache_key)
                        .fetch_optional(&data.db_pool)
                        .await;

                if let Ok(Some((p_body,))) = player_res
                    && let Ok(p_json) = serde_json::from_slice::<serde_json::Value>(&p_body)
                    && let Some(p_obj) = p_json.as_object()
                {
                    for (pk, pv) in p_obj {
                        if !obj.contains_key(pk) {
                            obj.insert(pk.clone(), pv.clone());
                        }
                    }
                }

                // Map upstream data to standard fields if still missing
                if !obj.contains_key("name") {
                    if let Some(un) = obj.get("upstream_name").or_else(|| obj.get("nickname")) {
                        obj.insert("name".to_string(), un.clone());
                    } else {
                        obj.insert(
                            "name".to_string(),
                            serde_json::Value::String(u_tag.to_string()),
                        );
                    }
                }
                if !obj.contains_key("role") {
                    if let Some(ur) = obj.get("upstream_role") {
                        obj.insert("role".to_string(), ur.clone());
                    } else {
                        obj.insert(
                            "role".to_string(),
                            serde_json::Value::String("member".to_string()),
                        );
                    }
                }
            }
            final_members.push(mixed_member);
        }
    }

    HttpResponse::Ok().json(final_members)
}

async fn get_clan_members_lite_impl(
    data: &web::Data<AppState>,
    tag: &str,
    opt_user: OptionalAuthenticatedUser,
    game: GameType,
) -> HttpResponse {
    let encoded_tag = encode_tag(tag);
    let user_role = opt_user
        .user
        .as_ref()
        .and_then(|u| u.claims.role.as_deref());
    let exempt_tags = get_game_linked_tags(opt_user.user.as_ref(), game);

    let upstream_url_path = format!("/api/clans/{}/members-lite", encoded_tag);
    forward_request_with_filter(data, game, &upstream_url_path, user_role, exempt_tags).await
}

async fn get_clan_kickpoint_reasons_impl(
    data: &web::Data<AppState>,
    tag: &str,
    user: AuthenticatedUser,
    game: GameType,
) -> HttpResponse {
    if !has_required_role(user.claims.role.as_deref(), "COLEADER") {
        return HttpResponse::Forbidden().json(ErrorResponse {
            error: "Access denied: Requires COLEADER or higher role".into(),
        });
    }

    let encoded_tag = encode_tag(tag);
    forward_request(
        data,
        game,
        &format!("/api/clans/{}/kickpoint-reasons", encoded_tag),
    )
    .await
}

async fn get_player_impl(
    data: &web::Data<AppState>,
    tag: &str,
    opt_user: OptionalAuthenticatedUser,
    game: GameType,
) -> HttpResponse {
    let encoded_tag = encode_tag(tag);
    let supercell_url_path = format!("/players/{}", encoded_tag);
    let upstream_url_path = format!("/api/players/{}", encoded_tag);

    // Get cached or update (5min TTL)
    let supercell_res =
        get_cached_or_update_supercell_cache(data, game, &supercell_url_path, 300).await;
    let upstream_res =
        get_cached_or_update_upstream_cache(data, game, &upstream_url_path, 300).await;

    let mut player_json = match supercell_res {
        Ok(body) => {
            serde_json::from_slice::<serde_json::Value>(&body).unwrap_or(serde_json::Value::Null)
        }
        _ => return HttpResponse::NotFound().finish(),
    };

    // Fetch upstream summary if user is authorized
    let user = opt_user.user.as_ref();
    let tag_str = player_json
        .get("tag")
        .and_then(|t| t.as_str())
        .unwrap_or("");
    let player_clan_tag = player_json
        .get("clan")
        .and_then(|clan| clan.get("tag"))
        .and_then(|tag| tag.as_str());
    let can_view_kickpoints =
        can_view_player_kickpoints(data, user, tag_str, player_clan_tag, game).await;

    if can_view_kickpoints
        && let Ok(u_body) = upstream_res
        && let Ok(u_json) = serde_json::from_slice::<serde_json::Value>(&u_body)
        && let Some(obj) = player_json.as_object_mut()
    {
        // Only merge kickpoint summaries, NOT identity
        if let Some(akp) = u_json.get("activeKickpoints").and_then(|v| v.as_array()) {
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
        if let Some(total) = u_json.get("totalKickpoints") {
            obj.insert("totalKickpoints".to_string(), total.clone());
        }
    }

    HttpResponse::Ok().json(player_json)
}

async fn get_player_identity_impl(
    data: &web::Data<AppState>,
    tag: &str,
    opt_user: OptionalAuthenticatedUser,
    game: GameType,
) -> HttpResponse {
    let encoded_tag = encode_tag(tag);
    let upstream_url_path = format!("/api/players/{}", encoded_tag);

    let user_role = opt_user
        .user
        .as_ref()
        .and_then(|u| u.claims.role.as_deref());
    let exempt_tags = get_game_linked_tags(opt_user.user.as_ref(), game);
    let tag_str = if tag.starts_with('#') {
        tag.to_string()
    } else {
        format!("#{}", tag)
    };
    let is_exempt = exempt_tags.iter().any(|et| et == &tag_str);

    if !has_required_role(user_role, "MEMBER") && !is_exempt {
        return HttpResponse::Forbidden().json(ErrorResponse {
            error: "Access denied: Requires MEMBER role".into(),
        });
    }

    // Get cached or update (5min TTL)
    let upstream_res =
        get_cached_or_update_upstream_cache(data, game, &upstream_url_path, 300).await;

    match upstream_res {
        Ok(body) => {
            let u_json: serde_json::Value =
                serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null);
            if let Some(obj) = u_json.as_object() {
                let mut identity = serde_json::Map::new();

                // Public-ish for members
                if let Some(nick) = obj.get("nickname") {
                    identity.insert("nickname".to_string(), nick.clone());
                }
                if let Some(gn) = obj.get("global_name") {
                    identity.insert("global_name".to_string(), gn.clone());
                }
                if let Some(un) = obj.get("username") {
                    identity.insert("username".to_string(), un.clone());
                }
                if let Some(av) = obj.get("avatar") {
                    identity.insert("avatar".to_string(), av.clone());
                }

                // Sensitive - COLEADER+ or self
                if has_required_role(user_role, "COLEADER") || is_exempt {
                    if let Some(uid) = obj.get("userId") {
                        identity.insert("userId".to_string(), uid.clone());
                    }
                    if let Some(did) = obj.get("discordId") {
                        identity.insert("discordId".to_string(), did.clone());
                    }
                    if let Some(accs) = obj.get("playerAccounts") {
                        identity.insert("playerAccounts".to_string(), accs.clone());
                    }
                }

                return HttpResponse::Ok().json(identity);
            }
            HttpResponse::NotFound().json(serde_json::json!({ "error": "Identity not found" }))
        }
        _ => HttpResponse::NotFound()
            .json(serde_json::json!({ "error": "Identity not found in cache" })),
    }
}

async fn get_player_kickpoints_impl(
    data: &web::Data<AppState>,
    tag: &str,
    opt_user: OptionalAuthenticatedUser,
    game: GameType,
) -> HttpResponse {
    let encoded_tag = encode_tag(tag);
    let upstream_url_path = format!("/api/players/{}", encoded_tag);

    // Get cached or update (5min TTL)
    let upstream_res =
        get_cached_or_update_upstream_cache(data, game, &upstream_url_path, 300).await;

    let u_json = match upstream_res {
        Ok(body) => {
            serde_json::from_slice::<serde_json::Value>(&body).unwrap_or(serde_json::Value::Null)
        }
        _ => return HttpResponse::NotFound().finish(),
    };

    let tag_str = u_json.get("tag").and_then(|t| t.as_str()).unwrap_or("");
    let resolved_player_clan_tag = get_player_clan_tag(data, tag_str, game).await;
    let can_view_kickpoints = can_view_player_kickpoints(
        data,
        opt_user.user.as_ref(),
        tag_str,
        resolved_player_clan_tag.as_deref(),
        game,
    )
    .await;

    if !can_view_kickpoints {
        return HttpResponse::Forbidden().json(ErrorResponse {
            error: "Access denied: Requires same clan access".into(),
        });
    }

    let active_count = u_json
        .get("activeKickpoints")
        .and_then(|v| v.as_array())
        .map(|v| v.len())
        .unwrap_or(0);
    let active_sum: i64 = u_json
        .get("activeKickpoints")
        .and_then(|v| v.as_array())
        .map(|v| {
            v.iter()
                .filter_map(|kp| kp.get("amount").and_then(|a| a.as_i64()))
                .sum()
        })
        .unwrap_or(0);
    let total = u_json
        .get("totalKickpoints")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);

    HttpResponse::Ok().json(serde_json::json!({
        "total": total,
        "activeCount": active_count,
        "activeSum": active_sum,
    }))
}

async fn get_player_kickpoints_details_impl(
    data: &web::Data<AppState>,
    tag: &str,
    opt_user: OptionalAuthenticatedUser,
    game: GameType,
) -> HttpResponse {
    let encoded_tag = encode_tag(tag);
    let upstream_url_path = format!("/api/players/{}", encoded_tag);

    // Get cached or update (5min TTL)
    let upstream_res =
        get_cached_or_update_upstream_cache(data, game, &upstream_url_path, 300).await;

    let mut u_json = match upstream_res {
        Ok(body) => {
            serde_json::from_slice::<serde_json::Value>(&body).unwrap_or(serde_json::Value::Null)
        }
        _ => return HttpResponse::NotFound().finish(),
    };

    let tag_str = u_json.get("tag").and_then(|t| t.as_str()).unwrap_or("");
    let resolved_player_clan_tag = get_player_clan_tag(data, tag_str, game).await;
    let can_view_kickpoints = can_view_player_kickpoints(
        data,
        opt_user.user.as_ref(),
        tag_str,
        resolved_player_clan_tag.as_deref(),
        game,
    )
    .await;

    if !can_view_kickpoints {
        return HttpResponse::Forbidden().json(ErrorResponse {
            error: "Access denied: Requires same clan access".into(),
        });
    }

    if let Some(akp) = u_json
        .get_mut("activeKickpoints")
        .and_then(|v| v.as_array_mut())
    {
        return HttpResponse::Ok().json(akp);
    }

    HttpResponse::Ok().json(serde_json::Value::Array(vec![]))
}

// ============================================================================
// USER/PROFILE HANDLERS
// ============================================================================

/// Eine Discord-ID (Snowflake) besteht nur aus Ziffern. Die ID aus der Adresse
/// geht ungeprüft in die Adresse an die Bots (`/api/users/{id}`); `web::Path`
/// dekodiert dabei auch `%2F` und `%3F`, womit `../` oder eine angehängte Query
/// beim Bot ankämen. Deshalb vorher hart auf Ziffern prüfen.
fn ist_discord_id(id: &str) -> bool {
    (1..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

// Get User
pub async fn get_user(
    data: web::Data<AppState>,
    user_id: web::Path<String>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    if !ist_discord_id(&user_id) {
        return HttpResponse::BadRequest().json(ErrorResponse {
            error: "Ungültige Discord-ID".into(),
        });
    }
    let is_self = opt_user
        .user
        .as_ref()
        .map(|u| u.claims.sub == *user_id)
        .unwrap_or(false);
    let is_coleader = opt_user
        .user
        .as_ref()
        .and_then(|u| u.claims.role.as_deref())
        .map(|r| crate::auth::get_role_priority(r) >= crate::auth::get_role_priority("COLEADER"))
        .unwrap_or(false);

    if !is_self && !is_coleader {
        return HttpResponse::Forbidden().json(ErrorResponse {
            error: "Access denied: You can only view your own profile or require COLEADER role"
                .into(),
        });
    }

    let url_path = format!("/api/users/{}", user_id);

    // Alle Bots auffrischen, die es gibt. Sagt einer 404 (keine Konten mehr),
    // fliegt sein alter Eintrag aus dem Speicher, statt unten weiter zu zählen.
    let _ = nutzer_vom_bot(&data, GameType::ClashOfClans, &user_id).await;
    let _ = nutzer_vom_bot(&data, GameType::ClashRoyale, &user_id).await;
    if data.upstream_bs_url.is_some() {
        let _ = nutzer_vom_bot(&data, GameType::BrawlStars, &user_id).await;
    }

    // Reihenfolge ist Absicht: CoC ist die Grundlage, die anderen ergaenzen sie.
    // Das Feld sagt, wohin die verknuepften Spieler des jeweiligen Bots gehoeren
    // — die Tags der drei Spiele duerfen nicht in einen Topf.
    let quellen = [
        ("coc", "linkedPlayers"),
        ("cr", "linkedPlayers"),
        ("bs", "linkedBsPlayers"),
    ];

    let mut zusammen: Option<serde_json::Value> = None;

    for (prefix, konten_feld) in quellen {
        let res = sqlx::query_as::<_, (Vec<u8>,)>("SELECT body FROM cache WHERE key = $1")
            .bind(format!("{}:upstream:{}", prefix, url_path))
            .fetch_optional(&data.db_pool)
            .await;

        let Ok(Some((body,))) = res else { continue };
        let Ok(wert) = serde_json::from_slice::<serde_json::Value>(&body) else {
            continue;
        };

        match zusammen.as_mut() {
            None => zusammen = Some(wert),
            Some(basis) => merge_user_metadata(basis, &wert, konten_feld),
        }
    }

    match zusammen {
        Some(wert) => HttpResponse::Ok().json(wert),
        None => HttpResponse::NotFound().json(ErrorResponse {
            error: "User not found in any upstream bot".into(),
        }),
    }
}

/// Fuehrt die Nutzerdaten eines weiteren Bots in die bereits vorhandenen ein.
///
/// `konten_feld` bestimmt, unter welchem Schluessel dessen verknuepfte Spieler
/// landen. Fuer Clash Royale ist das wie bisher `linkedPlayers` — die Website
/// hat CoC- und CR-Tags an dieser Stelle schon immer gemeinsam gefuehrt. Brawl
/// Stars bekommt ein eigenes Feld, damit die Tags nicht vermischt werden.
fn merge_user_metadata(
    basis: &mut serde_json::Value,
    weiterer: &serde_json::Value,
    konten_feld: &str,
) {
    let (Some(b), Some(w)) = (basis.as_object_mut(), weiterer.as_object()) else {
        return;
    };

    // Admin: wer es bei einem Bot ist, ist es hier
    let admin = b.get("admin").and_then(|v| v.as_bool()).unwrap_or(false)
        || w.get("admin").and_then(|v| v.as_bool()).unwrap_or(false);
    b.insert("admin".to_string(), serde_json::json!(admin));

    // Hoechste Rolle: das Maximum ueber alle Bots
    let b_rolle = b
        .get("highestRole")
        .and_then(|v| v.as_str())
        .unwrap_or("NOTMEMBER")
        .to_string();
    if let Some(w_rolle) = w.get("highestRole").and_then(|v| v.as_str())
        && crate::auth::get_role_priority(w_rolle) > crate::auth::get_role_priority(&b_rolle)
    {
        b.insert("highestRole".to_string(), serde_json::json!(w_rolle));
    }

    // Verknuepfte Spieler zusammenfuehren, ohne Doppelte
    for (quell_feld, ziel_feld) in [
        ("linkedPlayers", konten_feld),
        ("linkedCrPlayers", "linkedCrPlayers"),
    ] {
        let Some(weitere) = w.get(quell_feld).and_then(|v| v.as_array()) else {
            continue;
        };
        let mut konten = b
            .get(ziel_feld)
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        for tag in weitere {
            if !konten.contains(tag) {
                konten.push(tag.clone());
            }
        }
        b.insert(ziel_feld.to_string(), serde_json::json!(konten));
    }

    // Spitzname: der erste, der einen hat
    if b.get("nickname").is_none_or(|v| v.is_null())
        && let Some(nick) = w.get("nickname")
    {
        b.insert("nickname".to_string(), nick.clone());
    }
}

/// Holt die Spielerdaten eines Spiels: Supercell-Stand plus das, was der Bot
/// dazu weiss. Vorher stand dieser Block zweimal wortgleich da, einmal je Spiel
/// — mit Brawl Stars waere er dreimal dagestanden.
async fn spieler_konten(
    data: &web::Data<AppState>,
    game: GameType,
    tags: Vec<String>,
) -> Vec<serde_json::Value> {
    let spiel_kuerzel = get_cache_prefix(game);
    let mut futures = Vec::new();

    for tag in tags {
        let data = data.clone();
        futures.push(async move {
            let encoded_tag = encode_tag(&tag);
            let supercell_url_path = format!("/players/{}", encoded_tag);
            let upstream_url_path = format!("/api/players/{}", encoded_tag);

            let supercell_res =
                get_cached_or_update_supercell_cache(&data, game, &supercell_url_path, 300).await;
            let upstream_res =
                get_cached_or_update_upstream_cache(&data, game, &upstream_url_path, 300).await;

            if let Ok(supercell_body) = supercell_res
                && let Ok(mut player_json) =
                    serde_json::from_slice::<serde_json::Value>(&supercell_body)
            {
                if let Some(player_obj) = player_json.as_object_mut() {
                    player_obj.insert(
                        "gameType".to_string(),
                        serde_json::json!(spiel_kuerzel),
                    );

                    if let Ok(u_body) = upstream_res
                        && let Ok(u_json) = serde_json::from_slice::<serde_json::Value>(&u_body)
                        && let Some(u_obj) = u_json.as_object()
                    {
                        // Explicitly mark upstream clan to differentiate from supercell clan
                        if let Some(upstream_clan) = u_obj.get("clan") {
                            player_obj.insert("upstream_clan".to_string(), upstream_clan.clone());
                        }

                        for (k, v) in u_obj {
                            if !player_obj.contains_key(k) {
                                player_obj.insert(k.clone(), v.clone());
                            } else if k != "tag" {
                                player_obj.insert(format!("upstream_{}", k), v.clone());
                            }
                        }
                        if let Some(akp) = player_obj
                            .get("activeKickpoints")
                            .and_then(|v| v.as_array())
                        {
                            let sum: i64 = akp
                                .iter()
                                .filter_map(|kp| kp.get("amount").and_then(|a| a.as_i64()))
                                .sum();
                            player_obj.insert(
                                "activeKickpointsCount".to_string(),
                                serde_json::json!(akp.len()),
                            );
                            player_obj
                                .insert("activeKickpointsSum".to_string(), serde_json::json!(sum));
                        }
                    }
                    return Some(player_json);
                }
            }
            None
        });
    }

    join_all(futures).await.into_iter().flatten().collect()
}

// Helper for Player Aggregation - CoC, CR und BS
async fn fetch_aggregated_player_accounts(
    data: &web::Data<AppState>,
    coc_linked_players: Vec<String>,
    cr_linked_players: Vec<String>,
    bs_linked_players: Vec<String>,
) -> serde_json::Value {
    let coc_players_data = spieler_konten(data, GameType::ClashOfClans, coc_linked_players).await;
    let cr_players_data = spieler_konten(data, GameType::ClashRoyale, cr_linked_players).await;
    let bs_players_data = if data.upstream_bs_url.is_some() {
        spieler_konten(data, GameType::BrawlStars, bs_linked_players).await
    } else {
        Vec::new()
    };

    serde_json::json!({
        "coc": coc_players_data,
        "cr": cr_players_data,
        "bs": bs_players_data
    })
}

// Sync user accounts from upstreams and update DB
async fn sync_user_accounts(
    data: &AppState,
    discord_id: &str,
    current_coc: Vec<String>,
    current_cr: Vec<String>,
    current_bs: Vec<String>,
) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut coc_players = current_coc;
    let mut cr_players = current_cr;
    let mut bs_players = current_bs;
    let mut modified = false;

    // 1. Frisch von den Bots. Ein 404 heißt dort „keine verknüpften Konten“
    // und zählt als Antwort (leere Listen); nur ein Ausfall lässt den
    // bisherigen Stand stehen. Früher kam bei 404 der alte Speicherstand
    // zurück und schrieb gerade entknüpfte Konten wieder nach `users`.
    let als_json = |a: BotAntwort| -> Result<serde_json::Value, ()> {
        match a {
            BotAntwort::Da(body) => serde_json::from_slice(&body).map_err(|_| ()),
            BotAntwort::Unbekannt => Ok(serde_json::json!({})),
            BotAntwort::Fehler(_) => Err(()),
        }
    };
    let coc_bot_res = als_json(nutzer_vom_bot(data, GameType::ClashOfClans, discord_id).await);
    let cr_bot_res = als_json(nutzer_vom_bot(data, GameType::ClashRoyale, discord_id).await);
    let bs_bot_res = if data.upstream_bs_url.is_some() {
        als_json(nutzer_vom_bot(data, GameType::BrawlStars, discord_id).await)
    } else {
        Err(())
    };

    /// Liest die Tags aus einem Feld der Bot-Antwort.
    fn tags_aus(json: &serde_json::Value, feld: &str) -> Vec<String> {
        json.get(feld)
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default()
    }

    let mut bot_a_coc = Vec::new();
    let mut bot_a_cr = Vec::new();
    let mut bot_a_success = false;

    if let Ok(json) = coc_bot_res {
        bot_a_coc = tags_aus(&json, "linkedPlayers");
        bot_a_cr = tags_aus(&json, "linkedCrPlayers");
        bot_a_success = true;
    }

    let mut bot_b_cr = Vec::new();
    let mut bot_b_success = false;

    if let Ok(json) = cr_bot_res {
        // CR bot: both fields are typically CR players
        let mut tags = tags_aus(&json, "linkedPlayers");
        tags.extend(tags_aus(&json, "linkedCrPlayers"));
        tags.sort();
        tags.dedup();
        bot_b_cr = tags;
        bot_b_success = true;
    }

    // 2. Reconcile CoC (Authority is Bot A)
    if bot_a_success && coc_players != bot_a_coc {
        coc_players = bot_a_coc;
        modified = true;
    }

    // 3. Reconcile CR (Authority is Union of Bot A and Bot B if both present)
    if bot_a_success && bot_b_success {
        // Both bots reachable: union is the true state
        let mut final_bot_cr = bot_a_cr;
        for t in bot_b_cr {
            if !final_bot_cr.contains(&t) {
                final_bot_cr.push(t);
            }
        }
        final_bot_cr.sort();

        let mut sorted_current = cr_players.clone();
        sorted_current.sort();

        if sorted_current != final_bot_cr {
            cr_players = final_bot_cr;
            modified = true;
        }
    } else if bot_a_success {
        // Only Bot A up: ensure its contributions are present
        for tag in bot_a_cr {
            if !cr_players.contains(&tag) {
                cr_players.push(tag);
                modified = true;
            }
        }
    } else if bot_b_success {
        // Only Bot B up: ensure its contributions are present
        for tag in bot_b_cr {
            if !cr_players.contains(&tag) {
                cr_players.push(tag);
                modified = true;
            }
        }
    }

    // 4. Brawl Stars: hier gibt es nur einen Bot, der davon weiss — er ist
    // damit alleinige Wahrheit. Antwortet er nicht, bleibt der letzte Stand
    // stehen, statt die Verknuepfungen zu loeschen.
    if let Ok(json) = bs_bot_res {
        let mut bot_bs = tags_aus(&json, "linkedPlayers");
        bot_bs.sort();

        let mut sorted_current = bs_players.clone();
        sorted_current.sort();

        if sorted_current != bot_bs {
            bs_players = bot_bs;
            modified = true;
        }
    }

    if modified {
        let _ = sqlx::query(
            "UPDATE users SET linked_players = $1, linked_cr_players = $2, linked_bs_players = $3 WHERE discord_id = $4",
        )
        .bind(serde_json::to_string(&coc_players).unwrap_or_else(|_| "[]".to_string()))
        .bind(serde_json::to_string(&cr_players).unwrap_or_else(|_| "[]".to_string()))
        .bind(serde_json::to_string(&bs_players).unwrap_or_else(|_| "[]".to_string()))
        .bind(discord_id)
        .execute(&data.db_pool)
        .await;
    }

    (coc_players, cr_players, bs_players)
}

// Get My Player Accounts
pub async fn get_my_player_accounts(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
) -> impl Responder {
    let (coc_players, cr_players, bs_players) = sync_user_accounts(
        &data,
        &user.claims.sub,
        user.linked_players.clone(),
        user.linked_cr_players.clone(),
        user.linked_bs_players.clone(),
    )
    .await;

    let players_data =
        fetch_aggregated_player_accounts(&data, coc_players, cr_players, bs_players).await;
    HttpResponse::Ok().json(players_data)
}

// Get Another User's Player Accounts
pub async fn get_user_player_accounts(
    data: web::Data<AppState>,
    user_id: web::Path<String>,
    auth_user: AuthenticatedUser,
) -> impl Responder {
    if !has_required_role(auth_user.claims.role.as_deref(), "ADMIN") {
        return HttpResponse::Forbidden().json(ErrorResponse {
            error: "Access denied: Requires ADMIN role".into(),
        });
    }

    let uid = user_id.into_inner();
    if !ist_discord_id(&uid) {
        return HttpResponse::BadRequest().json(ErrorResponse {
            error: "Ungültige Discord-ID".into(),
        });
    }

    // Try local DB first
    let user_db = sqlx::query_as::<_, (String, String, String)>(
        "SELECT COALESCE(linked_players, '[]'), COALESCE(linked_cr_players, '[]'), COALESCE(linked_bs_players, '[]') FROM users WHERE discord_id = $1",
    )
    .bind(&uid)
    .fetch_optional(&data.db_pool)
    .await;

    let (coc_linked, cr_linked, bs_linked): (Vec<String>, Vec<String>, Vec<String>) = match user_db {
        Ok(Some((lp_json, cr_json, bs_json))) => (
            serde_json::from_str(&lp_json).unwrap_or_default(),
            serde_json::from_str(&cr_json).unwrap_or_default(),
            serde_json::from_str(&bs_json).unwrap_or_default(),
        ),
        _ => (Vec::new(), Vec::new(), Vec::new()),
    };

    let (coc_linked, cr_linked, bs_linked) =
        sync_user_accounts(&data, &uid, coc_linked, cr_linked, bs_linked).await;

    if coc_linked.is_empty() && cr_linked.is_empty() && bs_linked.is_empty() {
        return HttpResponse::NotFound()
            .json(serde_json::json!({ "error": "User not found in local DB or any upstream" }));
    }

    let players_data =
        fetch_aggregated_player_accounts(&data, coc_linked, cr_linked, bs_linked).await;
    HttpResponse::Ok().json(players_data)
}

// ============================================================================
// GUILD/ADMIN HANDLERS
// ============================================================================

// Get Guild Info
/// Die Kanäle, in die der Bot schreiben kann — für die Kanalauswahl der
/// Listening Events. Nur ab Vize, weil die Liste die komplette Kanalstruktur
/// des Discords offenlegt, einschließlich interner Kanäle.
pub async fn get_guild_channels(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
) -> impl Responder {
    if !has_required_role(user.claims.role.as_deref(), "COLEADER") {
        return HttpResponse::Forbidden().json(ErrorResponse {
            error: "Access denied: Requires COLEADER or higher role".into(),
        });
    }

    match update_upstream_cache(&data, GameType::ClashOfClans, "/api/guild/channels").await {
        Ok(body) => HttpResponse::Ok()
            .content_type("application/json")
            .body(body),
        Err(e) => {
            log::error!("Kanalliste nicht abrufbar: {}", e);
            HttpResponse::BadGateway().json(ErrorResponse {
                error: "Der Bot ist gerade nicht erreichbar".into(),
            })
        }
    }
}

pub async fn get_guild_info(
    data: web::Data<AppState>,
    opt_user: OptionalAuthenticatedUser,
) -> impl Responder {
    let user_role = opt_user
        .user
        .as_ref()
        .and_then(|u| u.claims.role.as_deref());

    let result =
        sqlx::query_as::<_, (Vec<u8>, i32)>("SELECT body, status FROM cache WHERE key = $1")
            .bind("coc:upstream:/api/guild")
            .fetch_optional(&data.db_pool)
            .await;

    match result {
        Ok(Some((body, status))) => {
            let json: serde_json::Value =
                serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null);

            if !has_required_role(user_role, "ADMIN")
                && let Some(obj) = json.as_object()
            {
                let mut summary = serde_json::Map::new();
                if let Some(count) = obj.get("membercount") {
                    summary.insert("membercount".to_string(), count.clone());
                }
                if let Some(name) = obj.get("name") {
                    summary.insert("name".to_string(), name.clone());
                }
                if let Some(icon) = obj.get("icon") {
                    summary.insert("icon".to_string(), icon.clone());
                }
                return HttpResponse::Ok().json(summary);
            }

            let status = actix_web::http::StatusCode::from_u16(status as u16)
                .unwrap_or(actix_web::http::StatusCode::OK);
            HttpResponse::build(status).json(json)
        }
        _ => HttpResponse::ServiceUnavailable().finish(),
    }
}

// Uptime stats helper
async fn get_uptime_stats(pool: &sqlx::PgPool, api_name: &str) -> (i32, i32) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let one_day_ago = now - 24 * 60 * 60;

    let rows = sqlx::query_as::<_, (i32,)>(
        "SELECT latency_ms FROM latency_measurements 
         WHERE api_name = $1 AND timestamp > $2 
         ORDER BY timestamp DESC",
    )
    .bind(api_name)
    .bind(one_day_ago)
    .fetch_all(pool)
    .await;

    match rows {
        Ok(data) if !data.is_empty() => {
            let successes = data.iter().filter(|r| r.0 != -1).count() as i32;
            let current_latency = data[0].0;
            (current_latency, successes)
        }
        _ => (-1, 0),
    }
}

// Get Admin Status
pub async fn get_admin_status(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
) -> impl Responder {
    if !has_required_role(user.claims.role.as_deref(), "ADMIN") {
        return HttpResponse::Forbidden().json(ErrorResponse {
            error: "Access denied: Requires ADMIN role".into(),
        });
    }

    let (coc_upstream_latency, coc_upstream_minutes) =
        get_uptime_stats(&data.db_pool, "upstream_coc").await;
    let (cr_upstream_latency, cr_upstream_minutes) =
        get_uptime_stats(&data.db_pool, "upstream_cr").await;
    let (coc_api_latency, coc_api_minutes) = get_uptime_stats(&data.db_pool, "supercell_coc").await;
    let (cr_api_latency, cr_api_minutes) = get_uptime_stats(&data.db_pool, "supercell_cr").await;
    let (website_latency, website_uptime_minutes) =
        get_uptime_stats(&data.db_pool, "website").await;

    HttpResponse::Ok().json(serde_json::json!({
        "upstream_coc": {
            "status": if coc_upstream_latency != -1 { "ONLINE" } else { "OFFLINE" },
            "latency": if coc_upstream_latency != -1 { coc_upstream_latency } else { 0 },
            "uptime_minutes": coc_upstream_minutes
        },
        "upstream_cr": {
            "status": if cr_upstream_latency != -1 { "ONLINE" } else { "OFFLINE" },
            "latency": if cr_upstream_latency != -1 { cr_upstream_latency } else { 0 },
            "uptime_minutes": cr_upstream_minutes
        },
        "supercell_coc": {
            "status": if coc_api_latency != -1 { "ONLINE" } else { "OFFLINE" },
            "latency": if coc_api_latency != -1 { coc_api_latency } else { 0 },
            "uptime_minutes": coc_api_minutes
        },
        "supercell_cr": {
            "status": if cr_api_latency != -1 { "ONLINE" } else { "OFFLINE" },
            "latency": if cr_api_latency != -1 { cr_api_latency } else { 0 },
            "uptime_minutes": cr_api_minutes
        },
        "website": {
            "status": if website_latency != -1 { "ONLINE" } else { "OFFLINE" },
            "latency": if website_latency != -1 { website_latency } else { 0 },
            "uptime_minutes": website_uptime_minutes
        }
    }))
}

// Get Latency History
pub async fn get_latency_history(
    data: web::Data<AppState>,
    user: AuthenticatedUser,
) -> impl Responder {
    if !has_required_role(user.claims.role.as_deref(), "ADMIN") {
        return HttpResponse::Forbidden().json(ErrorResponse {
            error: "Access denied: Requires ADMIN role".into(),
        });
    }

    let measurements = sqlx::query_as::<_, (String, i32, i64)>(
        "SELECT api_name, latency_ms, timestamp FROM latency_measurements ORDER BY timestamp ASC",
    )
    .fetch_all(&data.db_pool)
    .await;

    match measurements {
        Ok(rows) => {
            let data: Vec<serde_json::Value> = rows
                .into_iter()
                .map(|(api_name, latency_ms, timestamp)| {
                    serde_json::json!({
                        "api": api_name,
                        "latency": latency_ms,
                        "timestamp": timestamp
                    })
                })
                .collect();
            HttpResponse::Ok().json(data)
        }
        Err(e) => {
            error!("Database error fetching latency: {:?}", e);
            HttpResponse::InternalServerError().finish()
        }
    }
}

pub async fn get_side_clans(data: web::Data<AppState>) -> impl Responder {
    use crate::models::{SideClan, SideClanCWLStats, SideClanCwlHistory};

    let clans_query =
        sqlx::query_as::<_, SideClan>("SELECT clan_tag, name, belongs_to, display_index, badge_url FROM side_clans ORDER BY CASE WHEN display_index = 0 THEN 1 ELSE 0 END, display_index ASC, name ASC")
            .fetch_all(&data.db_pool)
            .await;

    match clans_query {
        Ok(clans) => {
            let mut results = Vec::new();
            for clan in clans {
                // Auch hier filtern und nicht nur beim Abgleich: sonst bliebe
                // ein gerade geschlossener Clan bis zum naechsten Durchlauf
                // des Hintergrunddienstes sichtbar.
                if crate::utils::ist_geschlossen(&data.geschlossene_clans, &clan.clan_tag)
                    || clan.belongs_to.as_deref().is_some_and(|b| {
                        crate::utils::ist_geschlossen(&data.geschlossene_clans, b)
                    })
                {
                    continue;
                }

                let history = sqlx::query_as::<_, SideClanCWLStats>(
                    "SELECT clan_tag, season, league_id, league_name, league_badge_url, rank FROM side_clans_cwl_stats WHERE clan_tag = $1 ORDER BY season DESC"
                )
                .bind(&clan.clan_tag)
                .fetch_all(&data.db_pool)
                .await
                .unwrap_or_default();

                results.push(SideClanCwlHistory { clan, history });
            }
            HttpResponse::Ok().json(results)
        }
        Err(e) => {
            error!("Database error fetching side clans: {:?}", e);
            HttpResponse::InternalServerError().finish()
        }
    }
}

#[cfg(test)]
mod discord_id_tests {
    use super::ist_discord_id;

    #[test]
    fn nur_ziffern_sind_eine_discord_id() {
        assert!(ist_discord_id("733857906117574717"));
        assert!(ist_discord_id("1"));
        assert!(!ist_discord_id(""));
        assert!(!ist_discord_id("../clans/%23ABC/members"));
        assert!(!ist_discord_id("123?admin=1"));
        assert!(!ist_discord_id("123/../.."));
        assert!(!ist_discord_id("١٢٣")); // keine Unicode-Ziffern
        assert!(!ist_discord_id(&"9".repeat(21)));
    }
}
