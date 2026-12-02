use crate::backend::{
    ApiError, AppState,
    auth::{AdminUser, AuthUser, user_can_manage_guild},
};
use crate::cache::RealtimeEvent;
use crate::cards::{CARD_CATALOG, CardService};
use crate::economy::EconomyService;
use crate::guilds::GuildService;
use crate::leveling::LevelingService;
use crate::marketplace::MarketplaceService;
use crate::models::{
    GameCategory, GameId, LeaderboardCategory, Player, RpgClass, SHOP_ITEMS, Tournament,
};
use crate::pets::{PET_SPECIES, PetService};
use crate::premium::{PremiumService, PremiumTier};
use crate::progression::{
    BattlePassService, EventService, PrestigeService, QuestService,
    events::EVENT_SHOP_ITEMS,
    quests::{QUEST_DEFS, find_quest_def},
};
use crate::rpg::RpgService;
use crate::tournaments::TournamentService;
use crate::utils::now_unix;
use axum::{
    Json,
    extract::{Path, Query, State},
};
use serde::Deserialize;

// ============================================================================
// PUBLIC ENDPOINTS
// ============================================================================

pub async fn public_stats(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if let Some(cached) = state.cache.get_json::<serde_json::Value>("pub:stats").await {
        return Ok(Json(cached));
    }

    let (total_players,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM players")
        .fetch_one(&state.db.pool)
        .await?;
    let (games_played,): (i64,) =
        sqlx::query_as("SELECT COALESCE(SUM(games_played), 0) FROM players")
            .fetch_one(&state.db.pool)
            .await?;
    let (coins_circulation,): (i64,) =
        sqlx::query_as("SELECT COALESCE(SUM(wallet + bank), 0) FROM players")
            .fetch_one(&state.db.pool)
            .await?;
    let (total_guilds,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM guilds")
        .fetch_one(&state.db.pool)
        .await?;
    let (active_tournaments,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM tournaments WHERE status IN ('registration', 'ongoing')")
            .fetch_one(&state.db.pool)
            .await?;
    let (active_listings,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM marketplace_listings WHERE status = 'active'")
            .fetch_one(&state.db.pool)
            .await?;
    let (total_pets,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM user_pets")
        .fetch_one(&state.db.pool)
        .await?;
    let (total_cards,): (i64,) =
        sqlx::query_as("SELECT COALESCE(SUM(copies), 0) FROM user_cards")
            .fetch_one(&state.db.pool)
            .await?;
    let (total_characters,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM rpg_characters")
        .fetch_one(&state.db.pool)
        .await?;
    let (servers_configured,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM server_settings")
        .fetch_one(&state.db.pool)
        .await?;

    let payload = serde_json::json!({
        "brand": "VEXORA",
        "studio": "Nusa Studios",
        "tagline": "Play • Earn • Level Up • Have Fun!",
        "uptime_secs": state.started_at.elapsed().as_secs(),
        "redis_active": state.cache.is_redis_active(),
        "total_players": total_players,
        "total_games_played": games_played,
        "total_coins_circulation": coins_circulation,
        "total_guilds": total_guilds,
        "active_tournaments": active_tournaments,
        "active_listings": active_listings,
        "total_pets": total_pets,
        "total_cards": total_cards,
        "total_characters": total_characters,
        "servers_configured": servers_configured.max(1),
        "mini_games_count": GameId::ALL.len(),
    });
    state.cache.set_json("pub:stats", &payload, 15).await;
    Ok(Json(payload))
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct GamePlayCountRow {
    game_id: String,
    matches: i64,
}

pub async fn public_games(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let popularity: Vec<GamePlayCountRow> = sqlx::query_as(
        "SELECT game_id, COUNT(*) AS matches FROM match_history GROUP BY game_id ORDER BY matches DESC",
    )
    .fetch_all(&state.db.pool)
    .await?;

    let games: Vec<serde_json::Value> = GameId::ALL
        .iter()
        .map(|g| {
            let (coins, xp) = g.base_rewards();
            let cat = match g.category() {
                GameCategory::StrategyBoard => "Strategy & Board",
                GameCategory::WordLogic => "Word & Logic",
                GameCategory::CasinoLuck => "Casino & Luck",
                GameCategory::ArcadeAdventure => "Arcade & Resource",
                GameCategory::PartySocial => "Party & Social",
            };
            let plays = popularity
                .iter()
                .find(|r| r.game_id == g.as_str())
                .map(|r| r.matches)
                .unwrap_or(0);
            serde_json::json!({
                "id": g.as_str(),
                "name": g.display_name(),
                "emoji": g.emoji(),
                "category": cat,
                "category_id": g.category().as_str(),
                "description": g.description(),
                "base_coins": coins,
                "base_xp": xp,
                "matches_played": plays,
            })
        })
        .collect();

    Ok(Json(serde_json::json!({
        "games": games,
        "rpg_classes": RpgClass::ALL.iter().map(|c| {
            let (hp, mp, s, d, a, i, skill) = c.base_stats();
            serde_json::json!({
                "id": c.as_str(),
                "name": c.title(),
                "emoji": c.emoji(),
                "hp": hp,
                "mp": mp,
                "str": s,
                "def": d,
                "agi": a,
                "int": i,
                "skill": skill,
            })
        }).collect::<Vec<_>>(),
        "pet_species_count": PET_SPECIES.len(),
        "card_catalog_count": CARD_CATALOG.len(),
    })))
}

#[derive(Deserialize)]
pub struct LeaderboardQuery {
    pub category: Option<String>,
    pub page: Option<i64>,
}

pub async fn public_leaderboard(
    State(state): State<AppState>,
    Query(q): Query<LeaderboardQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let cat_str = q.category.as_deref().unwrap_or("richest");
    let cat = match cat_str {
        "level" | "highest_level" => LeaderboardCategory::HighestLevel,
        "wins" | "most_wins" => LeaderboardCategory::MostWins,
        "xp" | "most_xp" => LeaderboardCategory::MostXp,
        "games" | "most_games" => LeaderboardCategory::MostGamesPlayed,
        _ => LeaderboardCategory::Richest,
    };
    let page = q.page.unwrap_or(1).max(1);
    let offset = (page - 1) * 15;

    let players = state.db.get_leaderboard(cat, 15, offset).await?;
    let total = state.db.count_players().await?;
    let guilds = GuildService::leaderboard(&state.db).await?;
    let tournaments = TournamentService::leaderboard(&state.db).await?;
    let prestige = PrestigeService::leaderboard(&state.db).await?;

    Ok(Json(serde_json::json!({
        "category": cat_str,
        "page": page,
        "total_players": total,
        "players": players,
        "guilds": guilds,
        "tournaments": tournaments,
        "prestige": prestige,
    })))
}

pub async fn public_events(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let active = EventService::get_active_event(&state.db).await?;
    let leaderboard = if let Some(ref ev) = active {
        EventService::leaderboard(&state.db, ev.id).await?
    } else {
        Vec::new()
    };
    Ok(Json(serde_json::json!({
        "event": active,
        "leaderboard": leaderboard,
        "shop": EVENT_SHOP_ITEMS,
    })))
}

pub async fn public_tournaments(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let list = TournamentService::list_tournaments(&state.db).await?;
    let lb = TournamentService::leaderboard(&state.db).await?;
    Ok(Json(serde_json::json!({ "tournaments": list, "leaderboard": lb })))
}

pub async fn public_guilds(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let guilds = GuildService::leaderboard(&state.db).await?;
    let wars = GuildService::list_wars(&state.db, None).await?;
    Ok(Json(serde_json::json!({ "guilds": guilds, "wars": wars })))
}

#[derive(Deserialize)]
pub struct MarketQuery {
    pub category: Option<String>,
    pub search: Option<String>,
}

pub async fn public_market(
    State(state): State<AppState>,
    Query(q): Query<MarketQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let listings =
        MarketplaceService::browse(&state.db, q.category.as_deref(), q.search.as_deref()).await?;
    let history = MarketplaceService::market_history(&state.db, None).await?;
    Ok(Json(serde_json::json!({ "listings": listings, "history": history })))
}

pub async fn public_card_banners() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "banners": CardService::banners(),
        "catalog": CARD_CATALOG.iter().map(|c| serde_json::json!({
            "card_id": c.id,
            "series": c.series,
            "name": c.name,
            "rarity": c.rarity.as_str(),
            "attack": c.attack,
            "defense": c.defense,
            "ability": c.ability,
            "artwork": c.artwork,
        })).collect::<Vec<_>>()
    }))
}

// ============================================================================
// AUTHENTICATED PLAYER DASHBOARD ENDPOINTS (/api/me/*)
// ============================================================================

#[derive(sqlx::FromRow, serde::Serialize)]
struct DailyActivityPoint {
    label: String,
    earned: i64,
    spent: i64,
}

pub async fn me_overview(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    state
        .db
        .ensure_player(
            &user.user_id,
            &user.username,
            &user.display_name,
            user.avatar.as_deref(),
        )
        .await?;
    let player = state.db.get_player(&user.user_id).await?;
    let rank = state
        .db
        .get_player_rank(&user.user_id, LeaderboardCategory::Richest)
        .await?;
    let game_stats = state.db.get_game_stats(&user.user_id).await?;
    let rpg = RpgService::get_character(&state.db, &user.user_id).await?;
    let pets = PetService::list_pets(&state.db, &user.user_id).await?;
    let cards = CardService::album_stats(&state.db, &user.user_id).await?;
    let guild = GuildService::get_user_guild(&state.db, &user.user_id).await?;
    let quests = QuestService::ensure_user_quests(&state.db, &user.user_id).await?;
    let battle_pass = BattlePassService::get_or_create(&state.db, &user.user_id).await?;
    let recent_tx = state.db.get_economy_transactions(&user.user_id, 20).await?;
    let premium_tier = PremiumService::active_tier(&state.db, &user.user_id).await;

    let activity_chart: Vec<DailyActivityPoint> = sqlx::query_as(
        r#"
        SELECT strftime('%m-%d', created_at, 'unixepoch') AS label,
               COALESCE(SUM(CASE WHEN amount > 0 THEN amount ELSE 0 END), 0) AS earned,
               COALESCE(SUM(CASE WHEN amount < 0 THEN ABS(amount) ELSE 0 END), 0) AS spent
        FROM economy_transactions
        WHERE user_id = ?
        GROUP BY label
        ORDER BY label ASC
        LIMIT 14
        "#,
    )
    .bind(&user.user_id)
    .fetch_all(&state.db.pool)
    .await?;

    Ok(Json(serde_json::json!({
        "player": player,
        "rank": rank,
        "next_level_xp": LevelingService::xp_for_next_level(player.level),
        "win_rate": player.win_rate(),
        "rpg_character": rpg,
        "pets_count": pets.len(),
        "cards_album": cards,
        "guild": guild.map(|(g, m)| serde_json::json!({ "guild": g, "membership": m })),
        "quests_completed": quests.iter().filter(|q| q.completed == 1 && q.claimed == 0).count(),
        "quests_total": quests.len(),
        "battle_pass": battle_pass,
        "game_stats": game_stats,
        "recent_transactions": recent_tx,
        "activity_chart": activity_chart,
        "premium_tier": premium_tier,
    })))
}

pub async fn me_profile(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    state
        .db
        .ensure_player(
            &user.user_id,
            &user.username,
            &user.display_name,
            user.avatar.as_deref(),
        )
        .await?;
    let player = state.db.get_player(&user.user_id).await?;
    let stats = state.db.get_game_stats(&user.user_id).await?;
    let achievements = LevelingService::get_achievement_statuses(&state.db, &user.user_id).await?;
    let settings = state
        .db
        .get_or_create_user_settings(&user.user_id)
        .await?;
    let prestige_history = sqlx::query_as::<_, crate::models::PrestigeHistory>(
        "SELECT * FROM prestige_history WHERE user_id = ? ORDER BY created_at DESC LIMIT 10",
    )
    .bind(&user.user_id)
    .fetch_all(&state.db.pool)
    .await?;

    Ok(Json(serde_json::json!({
        "player": player,
        "next_level_xp": LevelingService::xp_for_next_level(player.level),
        "win_rate": player.win_rate(),
        "game_stats": stats,
        "achievements": achievements,
        "settings": settings,
        "prestige_history": prestige_history,
    })))
}

pub async fn me_inventory(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let items = state.db.get_inventory(&user.user_id).await?;
    let equipment = RpgService::get_equipment(&state.db, &user.user_id).await?;
    let rpg_items = RpgService::get_inventory(&state.db, &user.user_id).await?;
    let catalog: Vec<serde_json::Value> = SHOP_ITEMS
        .iter()
        .map(|it| {
            serde_json::json!({
                "id": it.id,
                "name": it.name,
                "emoji": it.emoji,
                "price": it.price,
                "description": it.description,
                "category": format!("{:?}", it.kind),
            })
        })
        .collect();
    Ok(Json(serde_json::json!({
        "items": items,
        "rpg_equipment": equipment,
        "rpg_materials": rpg_items,
        "shop_catalog": catalog,
    })))
}

#[derive(Deserialize)]
pub struct ItemActionReq {
    pub item_id: String,
    pub quantity: Option<i64>,
}

pub async fn me_use_item(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<ItemActionReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let receipt = EconomyService::use_or_equip_item(&state.db, &user.user_id, &req.item_id).await?;
    Ok(Json(serde_json::json!({ "ok": true, "receipt": receipt })))
}

pub async fn me_shop_buy(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<ItemActionReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let receipt = EconomyService::buy_item(
        &state.db,
        &user.user_id,
        &req.item_id,
        req.quantity.unwrap_or(1),
    )
    .await?;
    state.cache.invalidate("pub:stats").await;
    Ok(Json(serde_json::json!({ "ok": true, "receipt": receipt })))
}

pub async fn me_pets(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let pets = PetService::list_pets(&state.db, &user.user_id).await?;
    let battles = PetService::recent_battles(&state.db, &user.user_id).await?;
    Ok(Json(serde_json::json!({
        "pets": pets,
        "recent_battles": battles,
        "species_count": PET_SPECIES.len(),
    })))
}

#[derive(Deserialize)]
pub struct PetActionReq {
    pub action: String,
    pub pet_id: Option<i64>,
    pub mode: Option<String>,
    pub target_user_id: Option<String>,
}

pub async fn me_pets_action(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<PetActionReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    match req.action.as_str() {
        "catch" => {
            let pet = PetService::catch_pet(&state.db, &user.user_id).await?;
            Ok(Json(serde_json::json!({ "ok": true, "message": format!("Berhasil menangkap {}!", pet.nickname), "pet": pet })))
        }
        "feed" => {
            let pet = PetService::feed_pet(&state.db, &user.user_id, req.pet_id).await?;
            Ok(Json(serde_json::json!({ "ok": true, "message": format!("{} selesai makan! Hunger: {}/100", pet.nickname, pet.hunger), "pet": pet })))
        }
        "train" => {
            let (pet, leveled) = PetService::train_pet(&state.db, &user.user_id, req.pet_id).await?;
            Ok(Json(serde_json::json!({ "ok": true, "leveled": leveled, "message": format!("{} selesai berlatih! (Lv.{})", pet.nickname, pet.level), "pet": pet })))
        }
        "evolve" => {
            let pet = PetService::evolve_pet(&state.db, &user.user_id, req.pet_id).await?;
            Ok(Json(serde_json::json!({ "ok": true, "message": format!("{} berevolusi ke Stage {}!", pet.nickname, pet.evolution_stage), "pet": pet })))
        }
        "set_active" => {
            let pid = req.pet_id.ok_or_else(|| ApiError::bad_request("pet_id wajib diisi."))?;
            let pet = PetService::set_active_pet(&state.db, &user.user_id, pid).await?;
            Ok(Json(serde_json::json!({ "ok": true, "message": format!("{} kini menjadi Active Pet!", pet.nickname), "pet": pet })))
        }
        "battle" => {
            let mode = req.mode.as_deref().unwrap_or("pve");
            let report = PetService::battle(
                &state.db,
                &user.user_id,
                mode,
                req.target_user_id.as_deref(),
            )
            .await?;
            Ok(Json(serde_json::json!({ "ok": true, "report": report })))
        }
        _ => Err(ApiError::bad_request("Aksi pet tidak dikenali.")),
    }
}

pub async fn me_characters(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let ch = RpgService::get_character(&state.db, &user.user_id).await?;
    let stats = match ch {
        Some(ref c) => Some(RpgService::computed_stats(&state.db, c).await?),
        None => None,
    };
    let equipment = RpgService::get_equipment(&state.db, &user.user_id).await?;
    let battles = RpgService::get_battles(&state.db, &user.user_id, 20).await?;
    Ok(Json(serde_json::json!({
        "character": ch,
        "stats": stats,
        "equipment": equipment,
        "recent_battles": battles,
    })))
}

#[derive(Deserialize)]
pub struct RpgActionReq {
    pub action: String,
    pub name: Option<String>,
    pub class_id: Option<String>,
    pub stat: Option<String>,
    pub equip_id: Option<i64>,
}

pub async fn me_characters_action(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<RpgActionReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    match req.action.as_str() {
        "create" => {
            let name = req.name.as_deref().unwrap_or(&user.display_name);
            let cls = RpgClass::from_str(req.class_id.as_deref().unwrap_or("warrior"))
                .ok_or_else(|| ApiError::bad_request("Class RPG tidak valid."))?;
            let ch = RpgService::create_character(&state.db, &user.user_id, name, cls).await?;
            Ok(Json(serde_json::json!({ "ok": true, "character": ch })))
        }
        "allocate_skill" => {
            let stat = req.stat.as_deref().ok_or_else(|| ApiError::bad_request("stat wajib diisi."))?;
            let ch = RpgService::allocate_skill_point(&state.db, &user.user_id, stat).await?;
            Ok(Json(serde_json::json!({ "ok": true, "character": ch })))
        }
        "equip" => {
            let eq_id = req.equip_id.ok_or_else(|| ApiError::bad_request("equip_id wajib diisi."))?;
            let eq = RpgService::equip_item(&state.db, &user.user_id, eq_id).await?;
            Ok(Json(serde_json::json!({ "ok": true, "equipment": eq })))
        }
        "upgrade" => {
            let eq_id = req.equip_id.ok_or_else(|| ApiError::bad_request("equip_id wajib diisi."))?;
            let (eq, cost) = RpgService::upgrade_equipment(&state.db, &user.user_id, eq_id).await?;
            Ok(Json(serde_json::json!({ "ok": true, "equipment": eq, "cost": cost })))
        }
        _ => Err(ApiError::bad_request("Aksi RPG tidak dikenali.")),
    }
}

pub async fn me_guild(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let my = GuildService::get_user_guild(&state.db, &user.user_id).await?;
    let (members, wars) = if let Some((ref g, _)) = my {
        (
            GuildService::list_members(&state.db, g.id).await?,
            GuildService::list_wars(&state.db, Some(g.id)).await?,
        )
    } else {
        (Vec::new(), Vec::new())
    };
    let all_guilds = GuildService::leaderboard(&state.db).await?;
    Ok(Json(serde_json::json!({
        "guild": my.as_ref().map(|(g, _)| g),
        "membership": my.as_ref().map(|(_, m)| m),
        "members": members,
        "wars": wars,
        "leaderboard": all_guilds,
    })))
}

#[derive(Deserialize)]
pub struct GuildActionReq {
    pub action: String,
    pub name: Option<String>,
    pub tag: Option<String>,
    pub amount: Option<i64>,
    pub announcement: Option<String>,
    pub target_guild: Option<String>,
    pub war_id: Option<i64>,
}

pub async fn me_guild_action(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<GuildActionReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    match req.action.as_str() {
        "create" => {
            let name = req.name.as_deref().ok_or_else(|| ApiError::bad_request("Nama guild wajib diisi."))?;
            let tag = req.tag.as_deref().ok_or_else(|| ApiError::bad_request("Tag guild wajib diisi."))?;
            let g = GuildService::create_guild(&state.db, &user.user_id, name, tag).await?;
            Ok(Json(serde_json::json!({ "ok": true, "guild": g })))
        }
        "join" => {
            let target = req.name.or(req.tag).ok_or_else(|| ApiError::bad_request("Nama atau tag guild wajib diisi."))?;
            let g = GuildService::join_guild(&state.db, &user.user_id, &target).await?;
            Ok(Json(serde_json::json!({ "ok": true, "guild": g })))
        }
        "leave" => {
            let msg = GuildService::leave_guild(&state.db, &user.user_id).await?;
            Ok(Json(serde_json::json!({ "ok": true, "message": msg })))
        }
        "deposit" => {
            let amt = req.amount.unwrap_or(0);
            let g = GuildService::deposit_treasury(&state.db, &user.user_id, amt).await?;
            Ok(Json(serde_json::json!({ "ok": true, "guild": g })))
        }
        "upgrade" => {
            let (g, cost) = GuildService::upgrade_guild(&state.db, &user.user_id).await?;
            Ok(Json(serde_json::json!({ "ok": true, "guild": g, "cost": cost })))
        }
        "announce" => {
            let msg = req.announcement.as_deref().unwrap_or("");
            let g = GuildService::set_announcement(&state.db, &user.user_id, msg).await?;
            Ok(Json(serde_json::json!({ "ok": true, "guild": g })))
        }
        "war_challenge" => {
            let target = req.target_guild.as_deref().ok_or_else(|| ApiError::bad_request("target_guild wajib diisi."))?;
            let war = GuildService::challenge_guild_war(&state.db, &user.user_id, target, req.amount.unwrap_or(500)).await?;
            state.cache.emit(RealtimeEvent::GuildWarUpdated {
                war_id: war.id,
                challenger_score: war.challenger_score,
                defender_score: war.defender_score,
            });
            Ok(Json(serde_json::json!({ "ok": true, "war": war })))
        }
        "war_accept" => {
            let wid = req.war_id.ok_or_else(|| ApiError::bad_request("war_id wajib diisi."))?;
            let war = GuildService::accept_guild_war(&state.db, &user.user_id, wid).await?;
            Ok(Json(serde_json::json!({ "ok": true, "war": war })))
        }
        "war_strike" => {
            let wid = req.war_id.ok_or_else(|| ApiError::bad_request("war_id wajib diisi."))?;
            let (war, dmg) = GuildService::strike_guild_war(&state.db, &user.user_id, wid).await?;
            state.cache.emit(RealtimeEvent::GuildWarUpdated {
                war_id: war.id,
                challenger_score: war.challenger_score,
                defender_score: war.defender_score,
            });
            Ok(Json(serde_json::json!({ "ok": true, "war": war, "damage": dmg })))
        }
        _ => Err(ApiError::bad_request("Aksi Guild tidak dikenali.")),
    }
}

pub async fn me_achievements(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let statuses = LevelingService::get_achievement_statuses(&state.db, &user.user_id).await?;
    Ok(Json(serde_json::json!({ "achievements": statuses })))
}

pub async fn me_achievements_claim(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let (claimed_count, coins, xp, leveled_up) =
        LevelingService::claim_all_achievements(&state.db, &user.user_id).await?;
    Ok(Json(serde_json::json!({
        "ok": true,
        "claimed_count": claimed_count,
        "coins": coins,
        "xp": xp,
        "leveled_up_to": leveled_up,
    })))
}

pub async fn me_tournaments(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let all = TournamentService::list_tournaments(&state.db).await?;
    let my_ids: Vec<(i64,)> =
        sqlx::query_as("SELECT tournament_id FROM tournament_players WHERE user_id = ?")
            .bind(&user.user_id)
            .fetch_all(&state.db.pool)
            .await?;
    let joined_ids: Vec<i64> = my_ids.into_iter().map(|(id,)| id).collect();
    let lb = TournamentService::leaderboard(&state.db).await?;
    Ok(Json(serde_json::json!({
        "tournaments": all,
        "joined_ids": joined_ids,
        "leaderboard": lb,
    })))
}

#[derive(Deserialize)]
pub struct TournamentActionReq {
    pub action: String,
    pub tournament_id: Option<i64>,
    pub name: Option<String>,
    pub game_id: Option<String>,
    pub format: Option<String>,
    pub max_players: Option<i64>,
    pub entry_fee: Option<i64>,
    pub reward_pool: Option<i64>,
}

pub async fn me_tournaments_action(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<TournamentActionReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    match req.action.as_str() {
        "join" => {
            let tid = req.tournament_id.ok_or_else(|| ApiError::bad_request("tournament_id wajib diisi."))?;
            let t = TournamentService::join_tournament(&state.db, tid, &user.user_id).await?;
            state.cache.emit(RealtimeEvent::TournamentUpdated {
                tournament_id: t.id,
                status: t.status.clone(),
            });
            Ok(Json(serde_json::json!({ "ok": true, "tournament": t })))
        }
        "leave" => {
            let tid = req.tournament_id.ok_or_else(|| ApiError::bad_request("tournament_id wajib diisi."))?;
            let refunded = TournamentService::leave_tournament(&state.db, tid, &user.user_id).await?;
            Ok(Json(serde_json::json!({ "ok": true, "refunded": refunded })))
        }
        "create" => {
            let name = req.name.as_deref().ok_or_else(|| ApiError::bad_request("Nama turnamen wajib diisi."))?;
            let game = GameId::from_str(req.game_id.as_deref().unwrap_or("tictactoe"))
                .unwrap_or(GameId::TicTacToe);
            let t = TournamentService::create_tournament(
                &state.db,
                &user.user_id,
                name,
                game,
                req.format.as_deref().unwrap_or("single_elim"),
                req.max_players.unwrap_or(8),
                req.entry_fee.unwrap_or(0),
                req.reward_pool.unwrap_or(1000),
                "Aturan standar kompetitif VEXORA Arena.",
            )
            .await?;
            state.cache.emit(RealtimeEvent::TournamentUpdated {
                tournament_id: t.id,
                status: t.status.clone(),
            });
            Ok(Json(serde_json::json!({ "ok": true, "tournament": t })))
        }
        _ => Err(ApiError::bad_request("Aksi turnamen tidak dikenali.")),
    }
}

pub async fn me_quests(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let rows = QuestService::ensure_user_quests(&state.db, &user.user_id).await?;
    let enriched: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|q| {
            let def = find_quest_def(&q.quest_id);
            serde_json::json!({
                "id": q.id,
                "quest_id": q.quest_id,
                "title": def.map(|d| d.title).unwrap_or("Quest"),
                "category": def.map(|d| d.category).unwrap_or("General"),
                "difficulty": def.map(|d| d.difficulty).unwrap_or("Easy"),
                "cadence": q.cadence,
                "progress": q.progress,
                "target": q.target,
                "completed": q.completed == 1,
                "claimed": q.claimed == 1,
                "rerolled": q.rerolled == 1,
                "reward_coins": def.map(|d| d.reward_coins).unwrap_or(0),
                "reward_xp": def.map(|d| d.reward_xp).unwrap_or(0),
                "reward_bp_exp": def.map(|d| d.reward_bp_exp).unwrap_or(0),
            })
        })
        .collect();
    Ok(Json(serde_json::json!({
        "quests": enriched,
        "definitions_count": QUEST_DEFS.len(),
    })))
}

#[derive(Deserialize)]
pub struct QuestActionReq {
    pub action: String,
}

pub async fn me_quests_action(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<QuestActionReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    match req.action.as_str() {
        "claim" => {
            let (count, coins, xp, bp) = QuestService::claim_all_completed(&state.db, &user.user_id).await?;
            Ok(Json(serde_json::json!({
                "ok": true,
                "claimed_count": count,
                "coins": coins,
                "xp": xp,
                "bp_exp": bp,
            })))
        }
        "reroll" => {
            let title = QuestService::reroll_daily(&state.db, &user.user_id).await?;
            Ok(Json(serde_json::json!({ "ok": true, "message": format!("Quest `{title}` berhasil di-reroll!") })))
        }
        _ => Err(ApiError::bad_request("Aksi Quest tidak dikenali.")),
    }
}

pub async fn me_economy(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let player = state.db.get_player(&user.user_id).await?;
    let daily_rem = state.db.remaining_cooldown(&user.user_id, "daily").await?;
    let weekly_rem = state.db.remaining_cooldown(&user.user_id, "weekly").await?;
    let work_rem = state.db.remaining_cooldown(&user.user_id, "work").await?;
    let txs = state.db.get_economy_transactions(&user.user_id, 30).await?;
    Ok(Json(serde_json::json!({
        "player": player,
        "cooldowns": {
            "daily_remaining_secs": daily_rem,
            "weekly_remaining_secs": weekly_rem,
            "work_remaining_secs": work_rem,
        },
        "recent_transactions": txs,
    })))
}

#[derive(Deserialize)]
pub struct EconomyActionReq {
    pub action: String,
    pub amount: Option<i64>,
    pub to_user_id: Option<String>,
}

pub async fn me_economy_action(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<EconomyActionReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let receipt = match req.action.as_str() {
        "daily" => EconomyService::claim_daily(&state.db, &user.user_id).await?,
        "weekly" => EconomyService::claim_weekly(&state.db, &user.user_id).await?,
        "work" => EconomyService::work(&state.db, &user.user_id).await?,
        "deposit" => EconomyService::deposit(&state.db, &user.user_id, req.amount.unwrap_or(0)).await?,
        "withdraw" => EconomyService::withdraw(&state.db, &user.user_id, req.amount.unwrap_or(0)).await?,
        "transfer" => {
            let to_id = req
                .to_user_id
                .as_deref()
                .ok_or_else(|| ApiError::bad_request("Target User ID wajib diisi."))?;
            EconomyService::transfer(
                &state.db,
                &user.user_id,
                to_id,
                to_id,
                to_id,
                req.amount.unwrap_or(0),
            )
            .await?
        }
        _ => return Err(ApiError::bad_request("Aksi ekonomi tidak dikenali.")),
    };
    state.cache.invalidate("pub:stats").await;
    Ok(Json(serde_json::json!({ "ok": true, "receipt": receipt })))
}

pub async fn me_transactions(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let economy = state.db.get_economy_transactions(&user.user_id, 60).await?;
    let market = MarketplaceService::market_history(&state.db, Some(&user.user_id)).await?;
    Ok(Json(serde_json::json!({
        "economy_transactions": economy,
        "market_transactions": market,
    })))
}

pub async fn me_battlepass(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let bp = BattlePassService::get_or_create(&state.db, &user.user_id).await?;
    Ok(Json(serde_json::json!({
        "battle_pass": bp,
        "tiers": BattlePassService::tiers(),
        "exp_per_tier": BattlePassService::EXP_PER_TIER,
        "premium_cost": BattlePassService::PREMIUM_COST,
    })))
}

#[derive(Deserialize)]
pub struct BattlePassActionReq {
    pub action: String,
}

pub async fn me_battlepass_action(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<BattlePassActionReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    match req.action.as_str() {
        "claim" => {
            let (claimed, coins, notes) =
                BattlePassService::claim_all_rewards(&state.db, &user.user_id).await?;
            Ok(Json(serde_json::json!({
                "ok": true,
                "claimed_count": claimed,
                "coins": coins,
                "notes": notes,
            })))
        }
        "unlock_premium" => {
            let bp = BattlePassService::unlock_premium(&state.db, &user.user_id).await?;
            Ok(Json(serde_json::json!({ "ok": true, "battle_pass": bp })))
        }
        _ => Err(ApiError::bad_request("Aksi Battle Pass tidak dikenali.")),
    }
}

pub async fn me_cards(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let cards = CardService::list_cards(&state.db, &user.user_id).await?;
    let album = CardService::album_stats(&state.db, &user.user_id).await?;
    let history = CardService::gacha_history(&state.db, &user.user_id).await?;
    Ok(Json(serde_json::json!({
        "cards": cards,
        "album": album,
        "history": history,
        "banners": CardService::banners(),
    })))
}

#[derive(Deserialize)]
pub struct CardActionReq {
    pub action: String,
    pub banner_id: Option<String>,
    pub count: Option<usize>,
    pub card_id: Option<String>,
}

pub async fn me_cards_action(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<CardActionReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    match req.action.as_str() {
        "gacha" => {
            let banner = req.banner_id.as_deref().unwrap_or("standard");
            let cnt = req.count.unwrap_or(1);
            let (pulls, cost, pity) =
                CardService::pull_gacha(&state.db, &user.user_id, banner, cnt).await?;
            Ok(Json(serde_json::json!({
                "ok": true,
                "pulls": pulls,
                "pity_counter": pity,
                "cost": cost,
            })))
        }
        "pack" => {
            let pulls = CardService::open_card_pack(&state.db, &user.user_id).await?;
            Ok(Json(serde_json::json!({ "ok": true, "pulls": pulls })))
        }
        "upgrade" => {
            let cid = req.card_id.as_deref().ok_or_else(|| ApiError::bad_request("card_id wajib diisi."))?;
            let card = CardService::upgrade_card(&state.db, &user.user_id, cid).await?;
            Ok(Json(serde_json::json!({ "ok": true, "card": card })))
        }
        "battle" => {
            let (won, log, coins) = CardService::card_battle(&state.db, &user.user_id).await?;
            Ok(Json(serde_json::json!({ "ok": true, "won": won, "log": log, "coins": coins })))
        }
        _ => Err(ApiError::bad_request("Aksi Card tidak dikenali.")),
    }
}

pub async fn me_prestige(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let player = state.db.get_player(&user.user_id).await?;
    let history = sqlx::query_as::<_, crate::models::PrestigeHistory>(
        "SELECT * FROM prestige_history WHERE user_id = ? ORDER BY created_at DESC LIMIT 10",
    )
    .bind(&user.user_id)
    .fetch_all(&state.db.pool)
    .await?;
    let lb = PrestigeService::leaderboard(&state.db).await?;
    Ok(Json(serde_json::json!({
        "player": player,
        "min_level": PrestigeService::MIN_PRESTIGE_LEVEL,
        "eligible": player.level >= PrestigeService::MIN_PRESTIGE_LEVEL,
        "history": history,
        "leaderboard": lb,
    })))
}

#[derive(Deserialize)]
pub struct PrestigeConfirmReq {
    pub confirmed: bool,
}

pub async fn me_prestige_confirm(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<PrestigeConfirmReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let hist = PrestigeService::perform_prestige(&state.db, &user.user_id, req.confirmed).await?;
    Ok(Json(serde_json::json!({ "ok": true, "prestige": hist })))
}

pub async fn me_get_settings(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let settings = state
        .db
        .get_or_create_user_settings(&user.user_id)
        .await?;
    Ok(Json(serde_json::json!({ "settings": settings })))
}

#[derive(Deserialize)]
pub struct UpdateUserSettingsReq {
    pub bio: String,
    pub theme_accent: String,
    pub notifications_enabled: bool,
    pub trade_enabled: bool,
    #[serde(default)]
    pub language: Option<String>,
}

pub async fn me_update_settings(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<UpdateUserSettingsReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let updated = state
        .db
        .update_user_settings(
            &user.user_id,
            &req.bio,
            &req.theme_accent,
            req.notifications_enabled,
            req.trade_enabled,
            req.language.as_deref(),
        )
        .await?;
    if let Some(ref l) = req.language {
        state
            .cache
            .set_cached_lang(&user.user_id, crate::utils::Lang::from_str(l));
    }
    Ok(Json(serde_json::json!({ "ok": true, "settings": updated })))
}

#[derive(Deserialize)]
pub struct MarketCreateReq {
    pub category: String,
    pub item_ref: String,
    pub price: i64,
}

pub async fn market_create(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<MarketCreateReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let listing = MarketplaceService::create_listing(
        &state.db,
        &user.user_id,
        &req.category,
        &req.item_ref,
        req.price,
    )
    .await?;
    state.cache.emit(RealtimeEvent::MarketUpdated {
        action: "listed".into(),
        listing_id: listing.id,
        title: listing.title.clone(),
        price: listing.price,
    });
    Ok(Json(serde_json::json!({ "ok": true, "listing": listing })))
}

#[derive(Deserialize)]
pub struct MarketIdReq {
    pub listing_id: i64,
}

pub async fn market_buy(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<MarketIdReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let tx = MarketplaceService::buy_listing(&state.db, &user.user_id, req.listing_id).await?;
    state.cache.emit(RealtimeEvent::MarketUpdated {
        action: "sold".into(),
        listing_id: tx.listing_id,
        title: tx.item_key.clone(),
        price: tx.price,
    });
    Ok(Json(serde_json::json!({ "ok": true, "transaction": tx })))
}

pub async fn market_cancel(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<MarketIdReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    MarketplaceService::cancel_listing(&state.db, &user.user_id, req.listing_id).await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

// ============================================================================
// SERVER MANAGEMENT ENDPOINTS (/api/servers/{guild_id}/*)
// ============================================================================

pub async fn server_overview(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(guild_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if !user_can_manage_guild(&state, &user.user_id, &guild_id).await {
        return Err(ApiError::forbidden(
            "Kamu memerlukan permission Manage Server / Administrator untuk server ini.",
        ));
    }
    let settings = state
        .db
        .get_or_create_server_settings(&guild_id, "VEXORA Discord Server")
        .await?;
    let (total_players,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM players")
        .fetch_one(&state.db.pool)
        .await?;
    let logs = state.db.get_audit_logs(25).await?;
    Ok(Json(serde_json::json!({
        "settings": settings,
        "ecosystem_players": total_players,
        "logs": logs,
    })))
}

#[derive(Deserialize)]
pub struct UpdateServerConfigReq {
    pub welcome_enabled: bool,
    pub welcome_channel_id: Option<String>,
    pub level_up_notify: bool,
    pub xp_multiplier: f64,
    pub economy_multiplier: f64,
    pub market_tax_bps: i64,
    #[serde(default)]
    pub reminder_enabled: Option<bool>,
    #[serde(default)]
    pub reminder_channel_id: Option<String>,
}

pub async fn server_update_config(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(guild_id): Path<String>,
    Json(req): Json<UpdateServerConfigReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if !user_can_manage_guild(&state, &user.user_id, &guild_id).await {
        return Err(ApiError::forbidden(
            "Kamu memerlukan permission Manage Server / Administrator untuk mengubah pengaturan.",
        ));
    }
    let updated = state
        .db
        .update_server_settings(
            &guild_id,
            req.welcome_enabled,
            req.welcome_channel_id.as_deref(),
            req.level_up_notify,
            req.xp_multiplier,
            req.economy_multiplier,
            req.market_tax_bps,
        )
        .await?;
    let updated = if let Some(enabled) = req.reminder_enabled {
        state
            .db
            .set_server_reminder_channel(
                &guild_id,
                enabled,
                req.reminder_channel_id.as_deref(),
            )
            .await?
    } else {
        updated
    };
    let _ = state
        .db
        .record_audit(
            &user.user_id,
            &format!("server:{guild_id}"),
            "update_config",
            Some(&format!(
                "xp={}x eco={}x tax={}bps",
                updated.xp_multiplier, updated.economy_multiplier, updated.market_tax_bps
            )),
        )
        .await;
    Ok(Json(serde_json::json!({ "ok": true, "settings": updated })))
}

pub async fn me_get_reminders(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let prefs = state.db.get_or_create_reminder_prefs(&user.user_id).await?;
    Ok(Json(serde_json::json!({ "prefs": prefs })))
}

#[derive(Deserialize)]
pub struct UpdateReminderReq {
    pub dm_enabled: Option<bool>,
    pub notify_daily: Option<bool>,
    pub notify_quests: Option<bool>,
    pub notify_events: Option<bool>,
}

pub async fn me_update_reminders(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<UpdateReminderReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let prefs = state
        .db
        .update_reminder_prefs(
            &user.user_id,
            req.dm_enabled,
            req.notify_daily,
            req.notify_quests,
            req.notify_events,
        )
        .await?;
    Ok(Json(serde_json::json!({ "ok": true, "prefs": prefs })))
}

// ============================================================================
// ADMIN DASHBOARD ENDPOINTS (/api/admin/*)
// ============================================================================

pub async fn admin_overview(
    State(state): State<AppState>,
    AdminUser(_admin): AdminUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let (total_users,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM players")
        .fetch_one(&state.db.pool)
        .await?;
    let (total_servers,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM server_settings")
        .fetch_one(&state.db.pool)
        .await?;
    let active_cutoff = now_unix() - 86_400;
    let (active_players,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM players WHERE updated_at >= ?")
            .bind(active_cutoff)
            .fetch_one(&state.db.pool)
            .await?;
    let (total_games_played,): (i64,) =
        sqlx::query_as("SELECT COALESCE(SUM(games_played), 0) FROM players")
            .fetch_one(&state.db.pool)
            .await?;
    let (economy_coins,): (i64,) =
        sqlx::query_as("SELECT COALESCE(SUM(wallet + bank), 0) FROM players")
            .fetch_one(&state.db.pool)
            .await?;
    let (transactions_count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM economy_transactions")
            .fetch_one(&state.db.pool)
            .await?;
    let (tournaments_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM tournaments")
        .fetch_one(&state.db.pool)
        .await?;
    let logs = state.db.get_audit_logs(40).await?;
    let top_players: Vec<Player> =
        sqlx::query_as("SELECT * FROM players ORDER BY total_earned DESC LIMIT 10")
            .fetch_all(&state.db.pool)
            .await?;
    let tournaments: Vec<Tournament> = TournamentService::list_tournaments(&state.db).await?;

    Ok(Json(serde_json::json!({
        "total_users": total_users,
        "total_servers": total_servers.max(1),
        "active_players_24h": active_players,
        "total_games_played": total_games_played,
        "economy_coins": economy_coins,
        "transactions_count": transactions_count,
        "tournaments_count": tournaments_count,
        "system_health": {
            "status": "healthy",
            "database": "connected",
            "redis": if state.cache.is_redis_active() { "connected" } else { "fallback_memory" },
            "uptime_secs": state.started_at.elapsed().as_secs(),
        },
        "audit_logs": logs,
        "top_players": top_players,
        "tournaments": tournaments,
    })))
}

#[derive(Deserialize)]
pub struct AdminCreateEventReq {
    pub slug: String,
    pub name: String,
    pub theme: String,
    pub description: String,
    pub currency_name: String,
    pub boss_name: String,
    pub duration_days: i64,
}

pub async fn admin_create_event(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    Json(req): Json<AdminCreateEventReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let ev = EventService::create_admin_event(
        &state.db,
        &req.slug,
        &req.name,
        &req.theme,
        &req.description,
        &req.currency_name,
        &req.boss_name,
        req.duration_days,
        &admin.user_id,
    )
    .await?;
    let _ = state
        .db
        .record_audit(
            &admin.user_id,
            "admin:events",
            "create_event",
            Some(&ev.name),
        )
        .await;
    Ok(Json(serde_json::json!({ "ok": true, "event": ev })))
}

pub async fn admin_start_tournament(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    Path(tournament_id): Path<i64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let matches = TournamentService::start_tournament(&state.db, tournament_id).await?;
    let _ = state
        .db
        .record_audit(
            &admin.user_id,
            "admin:tournament",
            "start_tournament",
            Some(&format!("id={tournament_id}")),
        )
        .await;
    state.cache.emit(RealtimeEvent::TournamentUpdated {
        tournament_id,
        status: "ongoing".into(),
    });
    Ok(Json(serde_json::json!({ "ok": true, "matches": matches })))
}

pub async fn admin_cancel_tournament(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    Path(tournament_id): Path<i64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let refunds =
        TournamentService::cancel_tournament(&state.db, tournament_id, &admin.user_id).await?;
    let _ = state
        .db
        .record_audit(
            &admin.user_id,
            "admin:tournament",
            "cancel_tournament",
            Some(&format!("id={tournament_id} refunded={refunds}")),
        )
        .await;
    state.cache.emit(RealtimeEvent::TournamentUpdated {
        tournament_id,
        status: "cancelled".into(),
    });
    Ok(Json(serde_json::json!({ "ok": true, "refunded_players": refunds })))
}

pub async fn admin_trigger_backup(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let url = state.backup_webhook_url.as_deref().ok_or_else(|| {
        ApiError::service_unavailable("DB_BACKUP_WEBHOOK_URL belum dikonfigurasi di .env.")
    })?;
    let summary = crate::systems::backup::send_backup_to_webhook(&state.db, &state.http_client, url)
        .await
        .map_err(|e| ApiError::internal(format!("Backup webhook gagal: {e}")))?;
    let _ = state
        .db
        .record_audit(
            &admin.user_id,
            "admin:backup",
            "manual_backup",
            Some(&summary.file_name),
        )
        .await;
    Ok(Json(serde_json::json!({
        "ok": true,
        "file_name": summary.file_name,
        "total_tables": summary.total_tables,
        "total_rows": summary.total_rows,
        "bytes": summary.file_bytes.len(),
    })))
}

// ============================================================================
// PREMIUM MEMBERSHIP (PUBLIC TIERS, PLAYER PURCHASES, ADMIN APPROVAL, TOP.GG)
// ============================================================================

pub async fn public_premium_tiers(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let proof_channel_id = crate::premium::proof_channel_id();
    let proof_channel_url =
        crate::premium::proof_channel_url(state.proof_channel_guild_id.as_deref());
    let (paypal_me_url, paypal_email) = crate::premium::paypal_info();
    Ok(Json(serde_json::json!({
        "tiers": PremiumService::tiers(),
        "period_days": crate::premium::PREMIUM_PERIOD_SECS / 86_400,
        "vote_bonus_hours": crate::premium::VOTE_BONUS_SECS / 3_600,
        "vote_cooldown_hours": crate::premium::VOTE_COOLDOWN_SECS / 3_600,
        "payment_methods": ["qris", "paypal"],
        "payment_method": "qris_manual",
        "merchant": "FAHPS",
        "nmid": "ID1026576996890",
        "qris_path": "/assets/qris.png",
        "paypal_qr_path": "/assets/paypal.png",
        "paypal_me_url": paypal_me_url,
        "paypal_email": paypal_email,
        "proof_channel_id": proof_channel_id,
        "proof_channel_url": proof_channel_url,
    })))
}

#[derive(Deserialize, Default)]
pub struct PremiumScopeQuery {
    pub guild_id: Option<String>,
}

pub async fn me_premium(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Query(q): Query<PremiumScopeQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let guild_id = q
        .guild_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let active = PremiumService::active_tier_for(&state.db, guild_id, None).await;
    let entitlement = PremiumService::active_entitlement_for(&state.db, guild_id, None).await?;
    let mut purchases = if let Some(gid) = guild_id {
        PremiumService::list_server_purchases(&state.db, gid, 20).await?
    } else {
        Vec::new()
    };
    let user_purchases = PremiumService::list_user_purchases(&state.db, &user.user_id, 20).await?;
    for p in user_purchases {
        if !purchases.iter().any(|existing| existing.id == p.id) {
            purchases.push(p);
        }
    }
    purchases.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(Json(serde_json::json!({
        "guild_id": guild_id,
        "active_tier": active,
        "entitlement": entitlement,
        "purchases": purchases,
    })))
}

#[derive(Deserialize)]
pub struct PremiumCreateReq {
    pub tier: String,
    #[serde(default)]
    pub payment_method: Option<String>,
    #[serde(default)]
    pub guild_id: Option<String>,
}

pub async fn me_premium_create(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<PremiumCreateReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let tier = PremiumTier::from_str(&req.tier)
        .ok_or_else(|| ApiError::bad_request("Rank premium tidak valid (basic/pro/elite)."))?;
    let guild_id = req
        .guild_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::bad_request("Pilih Server Discord (guild_id) terlebih dahulu."))?;
    if !guild_id.chars().all(|c| c.is_ascii_digit()) {
        return Err(ApiError::bad_request("Discord Server ID (guild_id) harus berupa angka."));
    }
    let method = req.payment_method.as_deref().unwrap_or("qris");
    let purchase = PremiumService::create_purchase_for_server(
        &state.db,
        &user.user_id,
        Some(guild_id),
        tier,
        method,
    )
    .await?;
    let http_bot = state.discord_http.clone();
    let http_client = state.http_client.clone();
    let p = purchase.clone();
    tokio::spawn(async move {
        let _ = crate::notifications::notify_premium_qris_with_image(
            http_bot,
            http_client,
            p,
            None,
            None,
        )
        .await;
    });
    Ok(Json(serde_json::json!({
        "ok": true,
        "purchase": purchase,
        "proof_channel_id": crate::premium::proof_channel_id(),
        "proof_channel_url": crate::premium::proof_channel_url(state.proof_channel_guild_id.as_deref()),
    })))
}

#[derive(Deserialize)]
pub struct PremiumProofReq {
    pub purchase_id: i64,
    #[serde(default)]
    pub guild_id: Option<String>,
    #[serde(default)]
    pub proof: String,
    #[serde(default)]
    pub image_data_url: Option<String>,
    #[serde(default)]
    pub skip_discord: bool,
}

pub async fn me_premium_submit_proof(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<PremiumProofReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let target_guild = req
        .guild_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(gid) = target_guild {
        if !gid.chars().all(|c| c.is_ascii_digit()) {
            return Err(ApiError::bad_request(
                "Discord Server ID harus berupa angka.",
            ));
        }
    }

    let uploaded_image = match req
        .image_data_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(data_url) => Some(crate::notifications::decode_proof_image_data_url(
            data_url,
            req.purchase_id,
            5 * 1024 * 1024,
        )?),
        None => None,
    };

    let trimmed_proof = req.proof.trim();
    let stored_proof = match (trimmed_proof.is_empty(), &uploaded_image, target_guild) {
        (true, Some(img), Some(gid)) => {
            format!("Server ID: {gid} | SS: {}", img.filename)
        }
        (true, Some(img), None) => format!("Screenshot bukti transfer ({})", img.filename),
        (false, Some(img), _) => format!("{trimmed_proof} | SS: {}", img.filename),
        (false, None, _) => trimmed_proof.to_string(),
        (true, None, Some(gid)) => format!("Server ID: {gid}"),
        (true, None, None) => {
            return Err(ApiError::bad_request(
                "Upload screenshot bukti transfer atau isi ID Server Discord terlebih dahulu.",
            ));
        }
    };

    let purchase = PremiumService::submit_proof_with_server(
        &state.db,
        req.purchase_id,
        &user.user_id,
        target_guild,
        &stored_proof,
    )
    .await?;
    let (discord_delivered, discord_via, discord_error) = if req.skip_discord {
        (true, Some("web_webhook"), None)
    } else {
        let delivery = tokio::time::timeout(
            std::time::Duration::from_secs(15),
            crate::notifications::notify_premium_qris_with_image(
                state.discord_http.clone(),
                state.http_client.clone(),
                purchase.clone(),
                None,
                uploaded_image,
            ),
        )
        .await;
        match delivery {
            Ok(Ok(via)) => (true, Some(via), None),
            Ok(Err(err)) => (false, None, Some(err)),
            Err(_) => (false, None, Some("Timeout mengirim ke Discord (>15s).".into())),
        }
    };
    Ok(Json(serde_json::json!({
        "ok": true,
        "purchase": purchase,
        "discord_delivered": discord_delivered,
        "discord_via": discord_via,
        "discord_error": discord_error,
        "proof_channel_id": crate::premium::proof_channel_id(),
        "proof_channel_url": crate::premium::proof_channel_url(state.proof_channel_guild_id.as_deref()),
    })))
}

pub async fn admin_premium_purchases(
    State(state): State<AppState>,
    AdminUser(_admin): AdminUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let pending = PremiumService::list_pending_purchases(&state.db).await?;
    let (approved,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM premium_purchases WHERE status = 'approved'",
    )
    .fetch_one(&state.db.pool)
    .await?;
    let (rejected,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM premium_purchases WHERE status = 'rejected'",
    )
    .fetch_one(&state.db.pool)
    .await?;
    Ok(Json(serde_json::json!({
        "pending": pending,
        "pending_count": pending.len(),
        "approved_count": approved,
        "rejected_count": rejected,
    })))
}

#[derive(Deserialize)]
pub struct PremiumReviewReq {
    pub note: Option<String>,
}

pub async fn admin_premium_approve(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    Path(purchase_id): Path<i64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let purchase = PremiumService::approve_purchase(&state.db, purchase_id, &admin.user_id).await?;
    let _ = state
        .db
        .record_audit(
            &admin.user_id,
            "admin:premium",
            "approve_purchase",
            Some(&format!("id={purchase_id} tier={}", purchase.tier)),
        )
        .await;
    if let Some(http) = state.discord_http.clone() {
        let p = purchase.clone();
        tokio::spawn(async move {
            crate::notifications::notify_premium_decision(http, p).await;
        });
    }
    Ok(Json(serde_json::json!({ "ok": true, "purchase": purchase })))
}

pub async fn admin_premium_reject(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    Path(purchase_id): Path<i64>,
    Json(req): Json<PremiumReviewReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let purchase = PremiumService::reject_purchase(
        &state.db,
        purchase_id,
        &admin.user_id,
        req.note.as_deref(),
    )
    .await?;
    let _ = state
        .db
        .record_audit(
            &admin.user_id,
            "admin:premium",
            "reject_purchase",
            Some(&format!("id={purchase_id}")),
        )
        .await;
    if let Some(http) = state.discord_http.clone() {
        let p = purchase.clone();
        tokio::spawn(async move {
            crate::notifications::notify_premium_decision(http, p).await;
        });
    }
    Ok(Json(serde_json::json!({ "ok": true, "purchase": purchase })))
}

#[derive(Deserialize)]
pub struct AdminPremiumGrantReq {
    #[serde(default)]
    pub guild_id: Option<String>,
    #[serde(default)]
    pub user_id: Option<String>,
    pub tier: String,
    pub days: Option<i64>,
}

pub async fn admin_premium_grant(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    Json(req): Json<AdminPremiumGrantReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let tier = PremiumTier::from_str(&req.tier)
        .ok_or_else(|| ApiError::bad_request("Rank premium tidak valid (basic/pro/elite)."))?;
    let guild_id = req
        .guild_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::bad_request("Discord Server ID (guild_id) wajib diisi."))?
        .to_string();
    if !guild_id.chars().all(|c| c.is_ascii_digit()) {
        return Err(ApiError::bad_request("Discord Server ID tidak valid."));
    }
    let duration_secs = match req.days.map(|d| d.clamp(1, 36500)) {
        Some(d) => d * 86_400,
        None if tier.is_permanent() => crate::premium::PREMIUM_PERMANENT_SECS,
        None => crate::premium::PREMIUM_PERIOD_SECS,
    };
    let owner_id = req
        .user_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&admin.user_id)
        .to_string();
    if state.db.find_player(&owner_id).await?.is_none() {
        state
            .db
            .ensure_player(&owner_id, &owner_id, &owner_id, None)
            .await?;
    }
    let ent = PremiumService::grant_tier_for_server(
        &state.db,
        &owner_id,
        Some(&guild_id),
        tier,
        "admin_grant",
        duration_secs,
    )
    .await?;
    let _ = state
        .db
        .record_audit(
            &admin.user_id,
            "admin:premium",
            "grant_server_tier",
            Some(&format!(
                "guild={guild_id} tier={} secs={duration_secs}",
                tier.as_str()
            )),
        )
        .await;
    Ok(Json(serde_json::json!({ "ok": true, "entitlement": ent })))
}

#[derive(Deserialize)]
pub struct TopGgWebhookQuery {
    #[serde(default)]
    pub r#type: Option<String>,
}

#[derive(Deserialize)]
pub struct TopGgWebhookBody {
    #[serde(default)]
    pub r#type: Option<String>,
    #[serde(default)]
    pub user: Option<String>,
    #[serde(default)]
    pub query: Option<String>,
}

/// Receives top.gg vote webhooks and grants 1 hour of Basic Premium (once per 12h).
pub async fn topgg_vote_webhook(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Query(q): Query<TopGgWebhookQuery>,
    Json(body): Json<TopGgWebhookBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let secret = std::env::var("TOPGG_WEBHOOK_SECRET")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| ApiError::service_unavailable("TOPGG_WEBHOOK_SECRET belum dikonfigurasi."))?;
    let provided = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if provided != secret {
        return Err(ApiError::unauthorized("top.gg webhook secret tidak cocok."));
    }
    let kind = q
        .r#type
        .or(body.r#type)
        .or(body.query)
        .unwrap_or_else(|| "upvote".to_string());
    if kind != "upvote" && kind != "test" {
        return Ok(Json(serde_json::json!({ "ok": true, "ignored": kind })));
    }
    let user_id = match body.user {
        Some(u) if kind == "upvote" => u,
        _ => {
            return Ok(Json(serde_json::json!({ "ok": true, "ignored": "no_user" })));
        }
    };
    if state.db.find_player(&user_id).await?.is_none() {
        state.db.ensure_player(&user_id, &user_id, &user_id, None).await?;
    }
    match PremiumService::handle_topgg_vote(&state.db, &user_id).await? {
        Some(ent) => Ok(Json(serde_json::json!({
            "ok": true,
            "granted": true,
            "tier": ent.tier,
            "expires_at": ent.expires_at,
        }))),
        None => Ok(Json(serde_json::json!({
            "ok": true,
            "granted": false,
            "reason": "cooldown",
        }))),
    }
}

/// Backfills a top.gg vote via the REST API (for users whose webhook was missed).
pub async fn me_premium_claim_vote(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let bot_id = std::env::var("TOPGG_BOT_ID")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let token = std::env::var("TOPGG_TOKEN")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let (Some(bot_id), Some(token)) = (bot_id, token) else {
        return Err(ApiError::service_unavailable(
            "Fitur cek vote top.gg belum dikonfigurasi (TOPGG_BOT_ID / TOPGG_TOKEN).",
        ));
    };
    let client = crate::premium::topgg::TopGgClient::new(bot_id, token, state.http_client.clone());
    let granted = crate::premium::topgg::backfill_vote(&state.db, &client, &user.user_id)
        .await
        .map_err(|e| ApiError::internal(format!("{e}")))?;
    match granted {
        Some(ent) => Ok(Json(serde_json::json!({
            "ok": true,
            "granted": true,
            "tier": ent.tier,
            "expires_at": ent.expires_at,
        }))),
        None => Ok(Json(serde_json::json!({
            "ok": true,
            "granted": false,
            "reason": "no_recent_vote_or_cooldown",
        }))),
    }
}
