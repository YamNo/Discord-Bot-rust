pub mod ecosystem;

use crate::cache::{BotGuildInfo, CacheService};
use crate::commands::{
    as_command_data, build_commands, ecosystem_views, format_claim_banner, handle_slash_command,
    ok_toast, user_avatar_url, user_display_name, views,
};
use crate::database::Database;
use crate::economy::EconomyService;
use crate::games::{
    DispatchResult, arcade::ReactionPhase, handle_button as game_handle_button,
    handle_modal as game_handle_modal, handle_select as game_handle_select,
    launch_multiplayer_game, launch_solo_game, render_session, session::{GameManager, GameState, PlayerInfo},
};
use crate::guilds::GuildService;
use crate::leveling::LevelingService;
use crate::models::{
    GameCategory, GameId, LeaderboardCategory, LobbyStatus, LobbyVisibility, VexoraError,
    VexoraResult,
};
use crate::rpg::RpgBattleManager;
use crate::systems::{AntiSpamGuard, MultiplayerManager};
use crate::utils::formatting::format_coins;
use crate::utils::theme::{
    COLOR_BLUE, COLOR_PURPLE, COLOR_SUCCESS, v2_action_row, v2_btn, v2_container, v2_ephemeral,
    v2_error_ephemeral, v2_modal, v2_response, v2_response_with_attachments, v2_select_user,
    v2_text, v2_update, v2_update_with_attachments,
};
use crate::utils::validation::{MAX_TRANSFER_AMOUNT, normalize_room_code, parse_positive_amount};
use crate::utils::{Lang, format_duration_lang, tr};
use rand::RngExt;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::OnceCell;
use tracing::{error, info, warn};
use twilight_gateway::Event;
use twilight_http::Client as HttpClient;
use twilight_model::{
    application::interaction::{
        Interaction, InteractionData,
        message_component::MessageComponentInteractionData,
        modal::{ModalInteractionComponent, ModalInteractionData},
    },
    channel::message::{
        MessageFlags,
        component::{ButtonStyle, Component, TextInputStyle},
    },
    gateway::payload::incoming::GuildCreate,
    http::interaction::InteractionResponse,
    id::{
        Id,
        marker::{ApplicationMarker, GuildMarker},
    },
};

pub struct BotContext {
    pub http: Arc<HttpClient>,
    pub application_id: Id<ApplicationMarker>,
    pub dev_guild_id: Option<Id<GuildMarker>>,
    pub db: Database,
    pub cache: CacheService,
    pub games: Arc<GameManager>,
    pub rpg_battles: Arc<RpgBattleManager>,
    pub multiplayer: Arc<MultiplayerManager>,
    pub antispam: Arc<AntiSpamGuard>,
    pub admin_ids: Arc<HashSet<String>>,
    pub proof_channel_guild_id: Option<String>,
    pub commands_synced: OnceCell<()>,
}

impl BotContext {
    pub fn is_admin(&self, user_id: &str) -> bool {
        self.admin_ids.contains(user_id)
    }

    /// Registers all Slash Commands with Discord once at startup/Ready.
    pub async fn sync_commands_once(&self) {
        self.commands_synced
            .get_or_init(|| async {
                let commands = build_commands();
                let ic = self.http.interaction(self.application_id);
                if let Some(gid) = self.dev_guild_id {
                    match ic.set_guild_commands(gid, &commands).await {
                        Ok(_) => info!(guild_id = gid.get(), count = commands.len(), "Guild slash commands registered."),
                        Err(e) => error!(error = ?e, "Gagal mendaftarkan guild slash commands"),
                    }
                } else {
                    match ic.set_global_commands(&commands).await {
                        Ok(_) => info!(count = commands.len(), "Global slash commands registered."),
                        Err(e) => error!(error = ?e, "Gagal mendaftarkan global slash commands"),
                    }
                }
            })
            .await;
    }

    async fn respond(&self, interaction: &Interaction, resp: &InteractionResponse) {
        let started = Instant::now();
        if let Err(err) = self
            .http
            .interaction(self.application_id)
            .create_response(interaction.id, &interaction.token, resp)
            .await
        {
            let elapsed_ms = started.elapsed().as_millis();
            let err_str = err.to_string();
            if err_str.contains("10062") || err_str.contains("Unknown interaction") {
                warn!(
                    elapsed_ms,
                    interaction_id = interaction.id.get(),
                    "Interaction token kedaluwarsa (>3s) atau sudah di-ACK proses lain (Discord 10062)."
                );
            } else if err_str.contains("40060") || err_str.contains("already been acknowledged") {
                warn!(
                    elapsed_ms,
                    interaction_id = interaction.id.get(),
                    "Interaction sudah pernah di-ACK sebelumnya (40060) — pastikan hanya 1 instance bot berjalan."
                );
            } else {
                warn!(elapsed_ms, error = ?err, "Gagal mengirim interaction response");
            }
        }
    }
}

/// Main gateway event handler.
pub async fn handle_event(ctx: Arc<BotContext>, event: Event) -> anyhow::Result<()> {
    match event {
        Event::Ready(ready) => {
            info!(
                bot = %ready.user.name,
                guilds = ready.guilds.len(),
                "Vexora Discord Gaming Bot ONLINE!"
            );
            ctx.cache
                .seed_initial_bot_guilds(ready.guilds.iter().map(|g| g.id.to_string()));
            ctx.sync_commands_once().await;
        }
        Event::GuildCreate(guild_create) => {
            if let GuildCreate::Available(guild) = guild_create.as_ref() {
                let guild_id = guild.id.to_string();
                let icon_str = guild.icon.map(|i| i.to_string());
                let is_new_invite = ctx.cache.upsert_bot_guild(BotGuildInfo {
                    id: guild_id.clone(),
                    name: guild.name.clone(),
                    icon: icon_str.clone(),
                });
                if is_new_invite {
                    let member_count = guild.member_count.or_else(|| {
                        if guild.members.is_empty() {
                            None
                        } else {
                            Some(guild.members.len() as u64)
                        }
                    });
                    let owner_id = guild.owner_id.to_string();
                    let total_guilds = ctx.cache.bot_guild_count();
                    crate::notifications::notify_bot_guild_join(
                        Arc::clone(&ctx.http),
                        &guild_id,
                        &guild.name,
                        icon_str.as_deref(),
                        &owner_id,
                        member_count,
                        total_guilds,
                    )
                    .await;
                }
            }
        }
        Event::GuildDelete(guild_delete) => {
            if guild_delete.unavailable != Some(true) {
                let guild_id = guild_delete.id.to_string();
                let removed = ctx.cache.remove_bot_guild(&guild_id);
                let guild_name = removed
                    .as_ref()
                    .map(|g| g.name.clone())
                    .unwrap_or_else(|| format!("Server {guild_id}"));
                let icon = removed.and_then(|g| g.icon);
                let total_guilds = ctx.cache.bot_guild_count();
                crate::notifications::notify_bot_guild_leave(
                    Arc::clone(&ctx.http),
                    &guild_id,
                    &guild_name,
                    icon.as_deref(),
                    total_guilds,
                )
                .await;
            }
        }
        Event::InteractionCreate(boxed) => {
            let interaction = boxed.0;
            handle_interaction(ctx, interaction).await;
        }
        Event::MemberAdd(add) => {
            if add.member.user.bot {
                return Ok(());
            }
            let user_id = add.member.user.id.to_string();
            let display_name = crate::commands::user_display_name(&add.member.user);
            crate::notifications::notify_welcome(
                &ctx.db,
                Arc::clone(&ctx.http),
                add.guild_id,
                &user_id,
                &display_name,
            )
            .await;
        }
        _ => {}
    }
    Ok(())
}

async fn handle_interaction(ctx: Arc<BotContext>, interaction: Interaction) {
    let Some(actor) = interaction.author() else {
        return;
    };
    let actor_id = actor.id.to_string();
    let lang = ctx
        .db
        .get_user_language_cached(&ctx.cache, &actor_id)
        .await;

    if let Err(err) = ctx.antispam.check(&actor_id) {
        ctx.respond(&interaction, &error_to_response(&err, lang)).await;
        return;
    }

    let result: VexoraResult<()> = match interaction.data.as_ref() {
        Some(InteractionData::ApplicationCommand(_)) => {
            if let Some(cmd_data) = as_command_data(&interaction) {
                match handle_slash_command(&ctx, &interaction, cmd_data).await {
                    Ok(resp) => {
                        ctx.respond(&interaction, &resp).await;
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            } else {
                Ok(())
            }
        }
        Some(InteractionData::MessageComponent(comp_data)) => {
            let data = comp_data.clone();
            handle_component_interaction(ctx.clone(), &interaction, &data, lang).await
        }
        Some(InteractionData::ModalSubmit(modal_data)) => {
            let data = modal_data.clone();
            handle_modal_interaction(ctx.clone(), &interaction, &data, lang).await
        }
        _ => Ok(()),
    };

    if let Err(err) = result {
        ctx.respond(&interaction, &error_to_response(&err, lang)).await;
    }
}

fn error_to_response(err: &VexoraError, lang: Lang) -> InteractionResponse {
    match err {
        VexoraError::CooldownActive { remaining_secs } => v2_error_ephemeral(
            tr(lang, "Cooldown Active", "Cooldown Aktif"),
            &match lang {
                Lang::En => format!(
                    "⏳ Please wait **{}** before using this feature again.",
                    format_duration_lang(*remaining_secs, lang)
                ),
                Lang::Id => format!(
                    "⏳ Tunggu **{}** lagi sebelum menggunakan fitur ini.",
                    format_duration_lang(*remaining_secs, lang)
                ),
            },
        ),
        VexoraError::InsufficientFunds { needed, available } => v2_error_ephemeral(
            tr(lang, "Insufficient Balance", "Saldo Tidak Mencukupi"),
            &match lang {
                Lang::En => format!(
                    "🪙 You need **{} Coins**, but your Wallet only has **{} Coins**.\nUse `/daily` or withdraw from your Bank in `/balance`!",
                    format_coins(*needed),
                    format_coins(*available)
                ),
                Lang::Id => format!(
                    "🪙 Kamu butuh **{} Coins**, tetapi Wallet kamu hanya memiliki **{} Coins**.\nGunakan `/daily` atau tarik saldo dari Bank di `/balance`!",
                    format_coins(*needed),
                    format_coins(*available)
                ),
            },
        ),
        VexoraError::UnauthorizedAction => v2_error_ephemeral(
            tr(lang, "Access Denied", "Akses Ditolak"),
            tr(
                lang,
                "It's not your turn or this interaction belongs to another player.",
                "Bukan giliranmu atau interaksi ini milik pemain lain.",
            ),
        ),
        VexoraError::RateLimited => v2_error_ephemeral(
            "Anti-Spam",
            tr(
                lang,
                "Too many interactions in a row! Please wait 1-2 seconds.",
                "Terlalu banyak interaksi berturut-turut! Tunggu 1-2 detik.",
            ),
        ),
        VexoraError::SessionEnded => v2_error_ephemeral(
            tr(lang, "Session Ended", "Sesi Berakhir"),
            tr(
                lang,
                "This game session has ended. Start a new game via `/games`!",
                "Sesi permainan ini sudah berakhir. Mulai game baru lewat `/games`!",
            ),
        ),
        _ => v2_error_ephemeral(
            tr(lang, "An Error Occurred", "Terjadi Kesalahan"),
            &err.to_string(),
        ),
    }
}

/// Checks if the message behind a component interaction is already using Components V2.
fn message_is_v2(interaction: &Interaction) -> bool {
    interaction
        .message
        .as_ref()
        .and_then(|m| m.flags)
        .is_some_and(|f| f.contains(MessageFlags::IS_COMPONENTS_V2))
}

fn smart_v2_reply(interaction: &Interaction, comps: Vec<Component>) -> InteractionResponse {
    if message_is_v2(interaction) {
        v2_update(comps)
    } else {
        // Legacy Embed message (e.g., /help) cannot be edited into V2 directly, send new V2 card.
        v2_response(comps)
    }
}

/// Notifies guild channels about level-ups once per session, without blocking the interaction ACK.
async fn spawn_level_up_notifications(
    ctx: &Arc<BotContext>,
    arc: &Arc<tokio::sync::Mutex<crate::games::session::GameSession>>,
) {
    let pending: Vec<(String, String, i64, String)> = {
        let mut guard = arc.lock().await;
        let Some(guild_id) = guard.guild_id.clone() else {
            return;
        };
        if !guard.finished {
            return;
        }
        let mut pending = Vec::new();
        let rewards: Vec<(String, Option<i64>)> = guard
            .last_rewards
            .iter()
            .map(|(user_id, summary)| (user_id.clone(), summary.leveled_up_to))
            .collect();
        for (user_id, level_opt) in rewards {
            let Some(level) = level_opt else {
                continue;
            };
            let key = format!("{user_id}:{level}");
            if !guard.rewarded_levels.insert(key) {
                continue;
            }
            let name = guard.player_name(&user_id);
            pending.push((user_id, name, level, guild_id.clone()));
        }
        pending
    };

    for (user_id, display_name, level, guild_id) in pending {
        let Some(gid) = guild_id.parse::<u64>().ok().map(Id::new) else {
            continue;
        };
        let db = ctx.db.clone();
        let http = Arc::clone(&ctx.http);
        tokio::spawn(async move {
            crate::notifications::notify_level_up(&db, http, gid, &user_id, &display_name, level)
                .await;
        });
    }
}

async fn handle_component_interaction(
    ctx: Arc<BotContext>,
    interaction: &Interaction,
    data: &MessageComponentInteractionData,
    lang: Lang,
) -> VexoraResult<()> {
    let actor = interaction
        .author()
        .ok_or_else(|| VexoraError::Internal("User not found.".into()))?;
    let user_id = actor.id.to_string();
    let display_name = user_display_name(actor);
    let avatar_url = user_avatar_url(actor);
    let player = ctx
        .db
        .ensure_player_cached(&ctx.cache, &user_id, &actor.name, &display_name, Some(&avatar_url))
        .await?;

    let cid = data.custom_id.as_str();

    // Language selector buttons: lang:set:<en|id>
    if let Some(target_lang) = cid.strip_prefix("lang:set:") {
        let new_lang = Lang::from_str(target_lang);
        ctx.db.set_user_language(&ctx.cache, &user_id, new_lang).await?;
        ctx.respond(interaction, &v2_update(views::render_lang_v2(new_lang, true)))
            .await;
        return Ok(());
    }

    // 0. VEXORA Ecosystem Interactions (RPG, Pets, Cards, Guilds, Tournaments, Market, Quests, BP, Events, Prestige)
    if ecosystem::handle_eco_component(&ctx, interaction, data, &user_id, &player, lang).await? {
        return Ok(());
    }

    // 1. Help Select Menu
    if cid == "help:topic" {
        let topic = data.values.first().map(String::as_str).unwrap_or("overview");
        let mut resp = views::render_help(topic, lang);
        resp.kind = twilight_model::http::interaction::InteractionResponseType::UpdateMessage;
        ctx.respond(interaction, &resp).await;
        return Ok(());
    }

    // 2. Navigation Buttons
    if let Some(target) = cid.strip_prefix("nav:") {
        if target == "support" {
            let (discord_url, web_url) = views::support_urls();
            let comps = views::render_support_v2(&discord_url, &web_url, lang);
            let atts = vec![
                views::support_qris_attachment(),
                views::support_paypal_attachment(),
            ];
            let resp = if message_is_v2(interaction) {
                v2_update_with_attachments(comps, atts)
            } else {
                v2_response_with_attachments(comps, atts)
            };
            ctx.respond(interaction, &resp).await;
            return Ok(());
        }
        let comps = match target {
            "menu" => views::render_main_menu_v2(&player, lang),
            "lang" => views::render_lang_v2(lang, false),
            "games" => views::render_games_launcher_v2(None, lang),
            "mp_hub" => views::render_multiplayer_hub_v2(None, lang),
            "profile" => {
                let rank = ctx
                    .db
                    .get_player_rank(&user_id, LeaderboardCategory::HighestLevel)
                    .await?;
                let unlocked = ctx.db.get_achievements(&user_id).await?;
                let badges: Vec<String> = unlocked
                    .iter()
                    .filter_map(|ua| {
                        crate::models::ACHIEVEMENTS
                            .iter()
                            .find(|a| a.id == ua.achievement_id)
                            .map(|a| a.badge.to_string())
                    })
                    .collect();
                let guild_str = interaction.guild_id.map(|g| g.get().to_string());
                let premium_badge = crate::premium::PremiumService::active_tier_for(
                    &ctx.db,
                    guild_str.as_deref(),
                    Some(&user_id),
                )
                .await
                .map(|t| t.badge);
                views::render_profile_card_v2(&player, rank, &badges, true, premium_badge.as_deref(), lang)
            }
            "leaderboard" => {
                let total = ctx.db.count_players().await?;
                let total_pages = (total as usize).div_ceil(10).max(1);
                let entries = ctx
                    .db
                    .get_leaderboard(LeaderboardCategory::Richest, 10, 0)
                    .await?;
                let rank = ctx
                    .db
                    .get_player_rank(&user_id, LeaderboardCategory::Richest)
                    .await?;
                views::render_leaderboard_v2(
                    LeaderboardCategory::Richest,
                    &entries,
                    0,
                    total_pages,
                    rank,
                    lang,
                )
            }
            "balance" => {
                let d = ctx.db.remaining_cooldown(&user_id, "daily").await?;
                let w = ctx.db.remaining_cooldown(&user_id, "weekly").await?;
                let wk = ctx.db.remaining_cooldown(&user_id, "work").await?;
                views::render_balance_v2(&player, d, w, wk, None, lang)
            }
            "shop" => views::render_shop_v2(&player, None, None, lang),
            "inventory" => {
                let items = ctx.db.get_inventory(&user_id).await?;
                views::render_inventory_v2(&player, &items, None, lang)
            }
            "stats" => {
                let stats = ctx.db.get_game_stats(&user_id).await?;
                views::render_stats_v2(&player, &stats, None, lang)
            }
            "achievements" => {
                let _ = LevelingService::evaluate_achievements(&ctx.db, &user_id).await?;
                let st = LevelingService::get_achievement_statuses(&ctx.db, &user_id).await?;
                views::render_achievements_v2(&st, 0, None, lang)
            }
            _ => views::render_main_menu_v2(&player, lang),
        };
        ctx.respond(interaction, &smart_v2_reply(interaction, comps))
            .await;
        return Ok(());
    }

    // 3. Games Launcher Select & Replay
    if cid == "games:cat" {
        let val = data.values.first().map(String::as_str).unwrap_or("all");
        let cat = if val == "all" { None } else { GameCategory::from_str(val) };
        ctx.respond(interaction, &v2_update(views::render_games_launcher_v2(cat, lang)))
            .await;
        return Ok(());
    }
    if cid == "games:launch" {
        let g_str = data.values.first().map(String::as_str).unwrap_or("");
        let game = GameId::from_str(g_str)
            .ok_or_else(|| VexoraError::Validation(tr(lang, "Invalid game.", "Game tidak valid.").into()))?;
        let sid = launch_solo_game(
            &ctx.db,
            &ctx.games,
            game,
            PlayerInfo {
                user_id,
                name: display_name,
            },
            0,
            interaction.guild_id.map(|g| g.get().to_string()),
        )
        .await?;
        let arc = ctx.games.get_session(&sid)?;
        let mut guard = arc.lock().await;
        guard.lang = lang;
        ctx.respond(interaction, &v2_response(render_session(&guard)))
            .await;
        return Ok(());
    }
    if let Some(game_str) = cid.strip_prefix("game:replay:") {
        let game = GameId::from_str(game_str)
            .ok_or_else(|| VexoraError::Validation(tr(lang, "Invalid game.", "Game tidak valid.").into()))?;
        let sid = launch_solo_game(
            &ctx.db,
            &ctx.games,
            game,
            PlayerInfo {
                user_id,
                name: display_name,
            },
            0,
            interaction.guild_id.map(|g| g.get().to_string()),
        )
        .await?;
        let arc = ctx.games.get_session(&sid)?;
        let mut guard = arc.lock().await;
        guard.lang = lang;
        ctx.respond(interaction, &v2_response(render_session(&guard)))
            .await;
        return Ok(());
    }

    // 4. Active Game Session Interactions: g:<session_id>:<action>
    if let Some(rest) = cid.strip_prefix("g:") {
        let mut parts = rest.splitn(2, ':');
        let sid = parts.next().unwrap_or("");
        let action = parts.next().unwrap_or("");
        let arc = ctx.games.get_session(sid)?;

        let dispatch = {
            let mut guard = arc.lock().await;
            if !data.values.is_empty() {
                let val = data.values[0].as_str();
                game_handle_select(&ctx.db, &mut guard, &user_id, action, val).await?
            } else {
                game_handle_button(&ctx.db, &mut guard, &user_id, action).await?
            }
        };

        match dispatch {
            DispatchResult::UpdateBoard(comps) => {
                spawn_level_up_notifications(&ctx, &arc).await;
                ctx.respond(interaction, &v2_update(comps)).await;
            }
            DispatchResult::Ephemeral(resp) => {
                ctx.respond(interaction, &resp).await;
            }
            DispatchResult::Modal(resp) => {
                ctx.respond(interaction, &resp).await;
            }
            DispatchResult::SpawnReactionTimer => {
                let waiting_comps = {
                    let guard = arc.lock().await;
                    render_session(&guard)
                };
                ctx.respond(interaction, &v2_update(waiting_comps)).await;

                let http = Arc::clone(&ctx.http);
                let app_id = ctx.application_id;
                let token = interaction.token.clone();
                let session_arc = Arc::clone(&arc);
                let delay_ms = {
                    let mut rng = rand::rng();
                    rng.random_range(1600..=3600)
                };
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                    let comps_opt = {
                        let mut guard = session_arc.lock().await;
                        if guard.finished {
                            None
                        } else if let GameState::ReactionTest(st) = &mut guard.state {
                            if matches!(st.phase, ReactionPhase::WaitingRed) {
                                st.phase = ReactionPhase::Green {
                                    shown_at: Instant::now(),
                                };
                                Some(render_session(&guard))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    };
                    if let Some(comps) = comps_opt {
                        if let Err(e) = http
                            .interaction(app_id)
                            .update_response(&token)
                            .flags(MessageFlags::IS_COMPONENTS_V2)
                            .components(Some(&comps))
                            .await
                        {
                            warn!(error = ?e, "Gagal mengubah Reaction Test ke fase hijau");
                        }
                    }
                });
            }
        }
        return Ok(());
    }

    // 5. Leaderboard Category & Pagination
    if cid == "lb:cat" {
        let cat = data
            .values
            .first()
            .map(|s| LeaderboardCategory::from_str(s))
            .unwrap_or(LeaderboardCategory::Richest);
        let total = ctx.db.count_players().await?;
        let total_pages = (total as usize).div_ceil(10).max(1);
        let entries = ctx.db.get_leaderboard(cat, 10, 0).await?;
        let rank = ctx.db.get_player_rank(&user_id, cat).await?;
        ctx.respond(
            interaction,
            &v2_update(views::render_leaderboard_v2(
                cat,
                &entries,
                0,
                total_pages,
                rank,
                lang,
            )),
        )
        .await;
        return Ok(());
    }
    if let Some(rest) = cid.strip_prefix("lb:page:") {
        let mut parts = rest.split(':');
        let cat = LeaderboardCategory::from_str(parts.next().unwrap_or("richest"));
        let page: usize = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let total = ctx.db.count_players().await?;
        let total_pages = (total as usize).div_ceil(10).max(1);
        let safe_page = page.min(total_pages - 1);
        let entries = ctx
            .db
            .get_leaderboard(cat, 10, (safe_page * 10) as i64)
            .await?;
        let rank = ctx.db.get_player_rank(&user_id, cat).await?;
        ctx.respond(
            interaction,
            &v2_update(views::render_leaderboard_v2(
                cat,
                &entries,
                safe_page,
                total_pages,
                rank,
                lang,
            )),
        )
        .await;
        return Ok(());
    }

    // 6. Economy Actions & Modals
    if cid == "econ:daily" || cid == "econ:weekly" || cid == "econ:work" {
        let guild_str = interaction.guild_id.map(|g| g.get().to_string());
        let receipt = match cid {
            "econ:daily" => {
                EconomyService::claim_daily_in_guild(&ctx.db, &user_id, guild_str.as_deref(), lang)
                    .await?
            }
            "econ:weekly" => EconomyService::claim_weekly_lang(&ctx.db, &user_id, lang).await?,
            _ => EconomyService::work_lang(&ctx.db, &user_id, lang).await?,
        };
        let updated = ctx.db.get_player(&user_id).await?;
        let d = ctx.db.remaining_cooldown(&user_id, "daily").await?;
        let w = ctx.db.remaining_cooldown(&user_id, "weekly").await?;
        let wk = ctx.db.remaining_cooldown(&user_id, "work").await?;
        let banner = format!("### ✅ {}\n{}", receipt.title, receipt.description);
        ctx.respond(
            interaction,
            &v2_update(views::render_balance_v2(&updated, d, w, wk, Some(&banner), lang)),
        )
        .await;
        return Ok(());
    }
    if cid == "econ:deposit_modal" {
        let modal = v2_modal(
            "econ:modal:deposit",
            tr(lang, "Deposit Vexora Coins to Bank", "Deposit Vexora Coins ke Bank"),
            vec![(
                "amount",
                tr(lang, "Coin amount to deposit", "Jumlah Coin yang ingin disimpan"),
                Some(tr(lang, "Example: 500", "Contoh: 500")),
                true,
                1,
                10,
                TextInputStyle::Short,
            )],
        );
        ctx.respond(interaction, &modal).await;
        return Ok(());
    }
    if cid == "econ:withdraw_modal" {
        let modal = v2_modal(
            "econ:modal:withdraw",
            tr(lang, "Withdraw Vexora Coins from Bank", "Tarik Vexora Coins dari Bank"),
            vec![(
                "amount",
                tr(lang, "Coin amount to withdraw", "Jumlah Coin yang ingin ditarik"),
                Some(tr(lang, "Example: 500", "Contoh: 500")),
                true,
                1,
                10,
                TextInputStyle::Short,
            )],
        );
        ctx.respond(interaction, &modal).await;
        return Ok(());
    }
    if cid == "econ:transfer_pick" {
        let resp = v2_ephemeral(vec![v2_container(
            COLOR_BLUE,
            vec![
                v2_text(tr(
                    lang,
                    "### 🤝 Transfer Coins\nSelect a recipient from the dropdown below:",
                    "### 🤝 Transfer Coin\nPilih pemain tujuan dari dropdown di bawah:",
                )),
                v2_action_row(vec![v2_select_user(
                    "econ:transfer_user",
                    tr(lang, "Choose recipient...", "Pilih penerima transfer..."),
                    false,
                )]),
            ],
        )]);
        ctx.respond(interaction, &resp).await;
        return Ok(());
    }
    if cid == "econ:transfer_user" {
        let target_id_str = data
            .values
            .first()
            .ok_or_else(|| VexoraError::Validation(tr(lang, "Select a recipient first.", "Pilih penerima terlebih dahulu.").into()))?;
        if target_id_str == &user_id {
            return Err(VexoraError::Validation(
                tr(lang, "You cannot transfer coins to yourself.", "Tidak bisa transfer ke dirimu sendiri.").into(),
            ));
        }
        if let Some(resolved) = &data.resolved {
            if let Ok(uid) = target_id_str.parse::<u64>() {
                if let Some(u) = resolved.users.get(&Id::new(uid)) {
                    if u.bot {
                        return Err(VexoraError::Validation(
                            tr(lang, "Cannot transfer coins to a Bot!", "Tidak bisa transfer coin ke Bot!").into(),
                        ));
                    }
                    let u_disp = user_display_name(u);
                    let u_av = user_avatar_url(u);
                    ctx.db
                        .ensure_player(target_id_str, &u.name, &u_disp, Some(&u_av))
                        .await?;
                }
            }
        }
        let modal = v2_modal(
            format!("econ:modal:transfer:{target_id_str}"),
            "Transfer Vexora Coins",
            vec![(
                "amount",
                tr(lang, "Coin amount to send", "Jumlah Coin yang akan dikirim"),
                Some(tr(lang, "Example: 250", "Contoh: 250")),
                true,
                1,
                10,
                TextInputStyle::Short,
            )],
        );
        ctx.respond(interaction, &modal).await;
        return Ok(());
    }

    // 7. Shop & Inventory
    if cid == "shop:buy_select" {
        let item_id = data.values.first().map(String::as_str).unwrap_or("");
        let receipt = EconomyService::buy_item_lang(&ctx.db, &user_id, item_id, 1, lang).await?;
        let updated = ctx.db.get_player(&user_id).await?;
        let notice = format!("### ✅ {}\n{}", receipt.title, receipt.description);
        ctx.respond(
            interaction,
            &v2_update(views::render_shop_v2(&updated, Some(item_id), Some(&notice), lang)),
        )
        .await;
        return Ok(());
    }
    if let Some(item_id) = cid.strip_prefix("shop:buy1:") {
        let receipt = EconomyService::buy_item_lang(&ctx.db, &user_id, item_id, 1, lang).await?;
        let updated = ctx.db.get_player(&user_id).await?;
        let notice = format!("### ✅ {}\n{}", receipt.title, receipt.description);
        ctx.respond(
            interaction,
            &v2_update(views::render_shop_v2(&updated, Some(item_id), Some(&notice), lang)),
        )
        .await;
        return Ok(());
    }
    if let Some(item_id) = cid.strip_prefix("shop:buy5:") {
        let receipt = EconomyService::buy_item_lang(&ctx.db, &user_id, item_id, 5, lang).await?;
        let updated = ctx.db.get_player(&user_id).await?;
        let notice = format!("### ✅ {}\n{}", receipt.title, receipt.description);
        ctx.respond(
            interaction,
            &v2_update(views::render_shop_v2(&updated, Some(item_id), Some(&notice), lang)),
        )
        .await;
        return Ok(());
    }
    if cid == "inv:use" {
        let item_id = data.values.first().map(String::as_str).unwrap_or("");
        let receipt = EconomyService::use_or_equip_item_lang(&ctx.db, &user_id, item_id, lang).await?;
        let updated = ctx.db.get_player(&user_id).await?;
        let items = ctx.db.get_inventory(&user_id).await?;
        let notice = format!("### ✅ {}\n{}", receipt.title, receipt.description);
        ctx.respond(
            interaction,
            &v2_update(views::render_inventory_v2(&updated, &items, Some(&notice), lang)),
        )
        .await;
        return Ok(());
    }

    // 8. Stats & Achievements
    if cid == "stats:filter" {
        let val = data.values.first().map(String::as_str).unwrap_or("all");
        let filter = if val == "all" { None } else { Some(val) };
        let stats = ctx.db.get_game_stats(&user_id).await?;
        ctx.respond(
            interaction,
            &v2_update(views::render_stats_v2(&player, &stats, filter, lang)),
        )
        .await;
        return Ok(());
    }
    if cid == "ach:claim" {
        let (cnt, coins, xp, lvl) =
            LevelingService::claim_all_achievements(&ctx.db, &user_id).await?;
        let st = LevelingService::get_achievement_statuses(&ctx.db, &user_id).await?;
        let banner = if cnt > 0 {
            format_claim_banner(cnt, coins, xp, lvl, lang)
        } else {
            tr(
                lang,
                "No achievement rewards ready to claim right now.",
                "Tidak ada hadiah achievement yang siap diklaim saat ini.",
            )
            .to_string()
        };
        ctx.respond(
            interaction,
            &v2_update(views::render_achievements_v2(&st, 0, Some(&banner), lang)),
        )
        .await;
        return Ok(());
    }
    if let Some(p_str) = cid.strip_prefix("ach:page:") {
        let page: usize = p_str.split(':').next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let st = LevelingService::get_achievement_statuses(&ctx.db, &user_id).await?;
        ctx.respond(
            interaction,
            &v2_update(views::render_achievements_v2(&st, page, None, lang)),
        )
        .await;
        return Ok(());
    }

    // 9. Multiplayer Hub, Lobbies, Matchmaking, Challenges
    if cid == "mp:create_public" || cid == "mp:create_private" {
        let g_str = data.values.first().map(String::as_str).unwrap_or("");
        let game = GameId::from_str(g_str)
            .ok_or_else(|| VexoraError::Validation(tr(lang, "Invalid multiplayer game.", "Game multiplayer tidak valid.").into()))?;
        let vis = if cid == "mp:create_private" {
            LobbyVisibility::Private
        } else {
            LobbyVisibility::Public
        };
        let channel_id = interaction.channel.as_ref().map(|c| c.id.get()).unwrap_or(0);
        let room = ctx
            .multiplayer
            .create_lobby(game, user_id, display_name, channel_id, vis, 0)?;
        ctx.respond(interaction, &v2_response(views::render_lobby_v2(&room, lang)))
            .await;
        return Ok(());
    }
    if cid == "mp:join_modal" {
        let modal = v2_modal(
            "mp:modal:join",
            tr(lang, "Join Private / Public Room", "Gabung Private / Public Room"),
            vec![(
                "code",
                tr(lang, "Enter Room Code (6 characters)", "Masukkan Kode Room (6 karakter)"),
                Some(tr(lang, "Example: NX4K9A", "Contoh: NX4K9A")),
                true,
                4,
                8,
                TextInputStyle::Short,
            )],
        );
        ctx.respond(interaction, &modal).await;
        return Ok(());
    }
    if cid == "mp:matchmake" {
        let g_str = data.values.first().map(String::as_str).unwrap_or("");
        let game = GameId::from_str(g_str)
            .ok_or_else(|| VexoraError::Validation(tr(lang, "Invalid matchmaking game.", "Game matchmaking tidak valid.").into()))?;
        let channel_id = interaction.channel.as_ref().map(|c| c.id.get()).unwrap_or(0);
        match ctx
            .multiplayer
            .enqueue_or_match(game, user_id.clone(), display_name.clone(), channel_id)?
        {
            Ok((opp, mine)) => {
                let players = vec![
                    PlayerInfo {
                        user_id: opp.user_id,
                        name: opp.display_name,
                    },
                    PlayerInfo {
                        user_id: mine.user_id,
                        name: mine.display_name,
                    },
                ];
                let sid = launch_multiplayer_game(
                    &ctx.db,
                    &ctx.games,
                    game,
                    players,
                    0,
                    interaction.guild_id.map(|g| g.get().to_string()),
                )
                .await?;
                let arc = ctx.games.get_session(&sid)?;
                let mut guard = arc.lock().await;
                guard.lang = lang;
                ctx.respond(interaction, &v2_response(render_session(&guard)))
                    .await;
            }
            Err(q_len) => {
                let resp = v2_response(vec![v2_container(
                    COLOR_PURPLE,
                    vec![
                        v2_text(format!("## ⚡ Matchmaking — {} {}", game.emoji(), game.display_name())),
                        v2_text(match lang {
                            Lang::En => format!(
                                "🔍 **{}** entered the matchmaking queue! (Current queue: **{q_len}** player(s))\nThe next player clicking Quick Match for **{}** will be paired automatically!",
                                display_name,
                                game.display_name()
                            ),
                            Lang::Id => format!(
                                "🔍 **{}** masuk antrean matchmaking! (Antrean saat ini: **{q_len}** pemain)\nPemain berikutnya yang klik Quick Match untuk **{}** akan langsung dipasangkan!",
                                display_name,
                                game.display_name()
                            ),
                        }),
                        v2_action_row(vec![v2_btn(
                            format!("mp:cancel:{}", game.as_str()),
                            tr(lang, "❌ Leave Queue", "❌ Keluar Antrean"),
                            ButtonStyle::Danger,
                            false,
                        )]),
                    ],
                )]);
                ctx.respond(interaction, &resp).await;
            }
        }
        return Ok(());
    }
    if let Some(g_str) = cid.strip_prefix("mp:cancel:") {
        let game = GameId::from_str(g_str)
            .ok_or_else(|| VexoraError::Validation(tr(lang, "Invalid game.", "Game tidak valid.").into()))?;
        ctx.multiplayer.leave_queue(game, &user_id);
        ctx.respond(
            interaction,
            &v2_update(vec![v2_container(
                COLOR_BLUE,
                vec![
                    v2_text(match lang {
                        Lang::En => format!("❌ **{}** left the matchmaking queue.", display_name),
                        Lang::Id => format!("❌ **{}** keluar dari antrean matchmaking.", display_name),
                    }),
                    v2_action_row(vec![v2_btn("nav:mp_hub", tr(lang, "🌐 Back to Hub", "🌐 Kembali ke Hub"), ButtonStyle::Primary, false)]),
                ],
            )]),
        )
        .await;
        return Ok(());
    }

    if let Some(rest) = cid.strip_prefix("lobby:") {
        let mut parts = rest.splitn(2, ':');
        let code = parts.next().unwrap_or("");
        let action = parts.next().unwrap_or("");
        match action {
            "join" => {
                let room = ctx
                    .multiplayer
                    .join_lobby(code, user_id, display_name, false)?;
                ctx.respond(interaction, &v2_update(views::render_lobby_v2(&room, lang)))
                    .await;
            }
            "leave" => {
                let room = ctx.multiplayer.leave_lobby(code, &user_id)?;
                ctx.respond(interaction, &v2_update(views::render_lobby_v2(&room, lang)))
                    .await;
            }
            "spec" => {
                let (room, _) = ctx.multiplayer.toggle_spectator(code, user_id)?;
                ctx.respond(interaction, &v2_update(views::render_lobby_v2(&room, lang)))
                    .await;
            }
            "invite" => {
                let friend_id = data
                    .values
                    .first()
                    .ok_or_else(|| VexoraError::Validation(tr(lang, "Select a friend to invite.", "Pilih teman untuk diundang.").into()))?;
                let room = ctx.multiplayer.invite_friend(code, friend_id.clone())?;
                ctx.respond(interaction, &v2_update(views::render_lobby_v2(&room, lang)))
                    .await;
            }
            "start" => {
                let room = ctx
                    .multiplayer
                    .lobbies
                    .get(code)
                    .map(|r| r.value().clone())
                    .ok_or_else(|| VexoraError::NotFound(tr(lang, "Lobby not found.", "Lobby tidak ditemukan.").into()))?;
                if room.host_id != user_id {
                    return Err(VexoraError::Validation(
                        tr(lang, "Only the Host can start the game!", "Hanya Host yang dapat memulai game!").into(),
                    ));
                }
                if room.status != LobbyStatus::Waiting {
                    return Err(VexoraError::SessionEnded);
                }
                let players: Vec<PlayerInfo> = room
                    .players
                    .iter()
                    .map(|p| PlayerInfo {
                        user_id: p.user_id.clone(),
                        name: p.display_name.clone(),
                    })
                    .collect();
                let sid = launch_multiplayer_game(
                    &ctx.db,
                    &ctx.games,
                    room.game,
                    players,
                    room.wager,
                    interaction.guild_id.map(|g| g.get().to_string()),
                )
                .await?;
                let _ = ctx.multiplayer.mark_in_game(code);
                let arc = ctx.games.get_session(&sid)?;
                let mut guard = arc.lock().await;
                guard.lang = lang;
                guard.spectators.extend(room.spectators);
                ctx.respond(interaction, &v2_update(render_session(&guard)))
                    .await;
            }
            _ => {}
        }
        return Ok(());
    }

    if let Some(rest) = cid.strip_prefix("chal:") {
        let mut parts = rest.splitn(2, ':');
        let chal_id = parts.next().unwrap_or("");
        let action = parts.next().unwrap_or("");
        let invite = ctx
            .multiplayer
            .challenges
            .get(chal_id)
            .map(|e| e.value().clone())
            .ok_or_else(|| VexoraError::NotFound(tr(lang, "Challenge has expired.", "Tantangan sudah kedaluwarsa.").into()))?;

        if user_id != invite.target_id && !(action == "decline" && user_id == invite.challenger_id) {
            return Err(VexoraError::Validation(match lang {
                Lang::En => format!("Only **{}** can respond to this challenge!", invite.target_name),
                Lang::Id => format!("Hanya **{}** yang bisa merespons tantangan ini!", invite.target_name),
            }));
        }
        let invite = ctx.multiplayer.take_challenge(chal_id)?;
        if action == "decline" {
            ctx.respond(
                interaction,
                &v2_update(views::render_challenge_v2(
                    &invite,
                    Some(tr(lang, "❌ **Challenge declined.**", "❌ **Tantangan ditolak.**")),
                    true,
                    lang,
                )),
            )
            .await;
            return Ok(());
        }

        let players = vec![
            PlayerInfo {
                user_id: invite.challenger_id.clone(),
                name: invite.challenger_name.clone(),
            },
            PlayerInfo {
                user_id: invite.target_id.clone(),
                name: invite.target_name.clone(),
            },
        ];
        let sid = launch_multiplayer_game(
            &ctx.db,
            &ctx.games,
            invite.game,
            players,
            invite.wager,
            interaction.guild_id.map(|g| g.get().to_string()),
        )
        .await?;
        let arc = ctx.games.get_session(&sid)?;
        let mut guard = arc.lock().await;
        guard.lang = lang;
        ctx.respond(interaction, &v2_update(render_session(&guard)))
            .await;
        return Ok(());
    }

    Ok(())
}

/// Recursively extracts the first matching TextInput value from Twilight's modal payload.
fn extract_modal_input(components: &[ModalInteractionComponent], field_id: &str) -> Option<String> {
    for c in components {
        match c {
            ModalInteractionComponent::TextInput(ti) if ti.custom_id == field_id => {
                return Some(ti.value.clone());
            }
            ModalInteractionComponent::Label(lbl) => {
                if let Some(v) = extract_modal_input(std::slice::from_ref(&lbl.component), field_id)
                {
                    return Some(v);
                }
            }
            ModalInteractionComponent::ActionRow(row) => {
                if let Some(v) = extract_modal_input(&row.components, field_id) {
                    return Some(v);
                }
            }
            _ => {}
        }
    }
    None
}

async fn handle_modal_interaction(
    ctx: Arc<BotContext>,
    interaction: &Interaction,
    data: &ModalInteractionData,
    lang: Lang,
) -> VexoraResult<()> {
    let actor = interaction
        .author()
        .ok_or_else(|| VexoraError::Internal("User not found.".into()))?;
    let user_id = actor.id.to_string();
    let display_name = user_display_name(actor);
    let avatar_url = user_avatar_url(actor);
    ctx.db
        .ensure_player_cached(&ctx.cache, &user_id, &actor.name, &display_name, Some(&avatar_url))
        .await?;

    let cid = data.custom_id.as_str();

    // Game modals: gm:<session_id>:<kind>
    if let Some(rest) = cid.strip_prefix("gm:") {
        let mut parts = rest.splitn(2, ':');
        let sid = parts.next().unwrap_or("");
        let kind = parts.next().unwrap_or("");
        let input = extract_modal_input(&data.components, "guess")
            .ok_or_else(|| VexoraError::Validation(tr(lang, "Input cannot be empty.", "Input tidak boleh kosong.").into()))?;
        let arc = ctx.games.get_session(sid)?;
        let comps = {
            let mut guard = arc.lock().await;
            game_handle_modal(&ctx.db, &mut guard, &user_id, kind, &input).await?
        };
        ctx.respond(interaction, &v2_update(comps)).await;
        return Ok(());
    }

    // Economy modals
    if cid == "econ:modal:deposit" {
        let raw = extract_modal_input(&data.components, "amount").unwrap_or_default();
        let amount = parse_positive_amount(&raw, MAX_TRANSFER_AMOUNT)?;
        let receipt = EconomyService::deposit_lang(&ctx.db, &user_id, amount, lang).await?;
        let updated = ctx.db.get_player(&user_id).await?;
        let d = ctx.db.remaining_cooldown(&user_id, "daily").await?;
        let w = ctx.db.remaining_cooldown(&user_id, "weekly").await?;
        let wk = ctx.db.remaining_cooldown(&user_id, "work").await?;
        let banner = format!("### ✅ {}\n{}", receipt.title, receipt.description);
        ctx.respond(
            interaction,
            &v2_update(views::render_balance_v2(&updated, d, w, wk, Some(&banner), lang)),
        )
        .await;
        return Ok(());
    }
    if cid == "econ:modal:withdraw" {
        let raw = extract_modal_input(&data.components, "amount").unwrap_or_default();
        let amount = parse_positive_amount(&raw, MAX_TRANSFER_AMOUNT)?;
        let receipt = EconomyService::withdraw_lang(&ctx.db, &user_id, amount, lang).await?;
        let updated = ctx.db.get_player(&user_id).await?;
        let d = ctx.db.remaining_cooldown(&user_id, "daily").await?;
        let w = ctx.db.remaining_cooldown(&user_id, "weekly").await?;
        let wk = ctx.db.remaining_cooldown(&user_id, "work").await?;
        let banner = format!("### ✅ {}\n{}", receipt.title, receipt.description);
        ctx.respond(
            interaction,
            &v2_update(views::render_balance_v2(&updated, d, w, wk, Some(&banner), lang)),
        )
        .await;
        return Ok(());
    }
    if let Some(target_id) = cid.strip_prefix("econ:modal:transfer:") {
        let raw = extract_modal_input(&data.components, "amount").unwrap_or_default();
        let amount = parse_positive_amount(&raw, MAX_TRANSFER_AMOUNT)?;
        let target_player = ctx
            .db
            .find_player(target_id)
            .await?
            .ok_or_else(|| VexoraError::NotFound(tr(lang, "Recipient is not registered on Vexora.", "Penerima belum terdaftar di Vexora.").into()))?;
        let receipt = EconomyService::transfer_lang(
            &ctx.db,
            &user_id,
            target_id,
            &target_player.username,
            &target_player.display_name,
            amount,
            lang,
        )
        .await?;
        ctx.respond(
            interaction,
            &ok_toast(&format!("### ✅ {}\n{}", receipt.title, receipt.description)),
        )
        .await;
        return Ok(());
    }

    // Multiplayer Join by Code Modal
    if cid == "mp:modal:join" {
        let raw = extract_modal_input(&data.components, "code").unwrap_or_default();
        let code = normalize_room_code(&raw)?;
        let room = ctx
            .multiplayer
            .join_lobby(&code, user_id, display_name, true)?;
        ctx.respond(interaction, &v2_response(views::render_lobby_v2(&room, lang)))
            .await;
        return Ok(());
    }

    // Guild Treasury Deposit Modal
    if cid == "eco:modal:guild_deposit" {
        let raw = extract_modal_input(&data.components, "amount").unwrap_or_default();
        let amount = parse_positive_amount(&raw, MAX_TRANSFER_AMOUNT)?;
        let g = GuildService::deposit_treasury(&ctx.db, &user_id, amount).await?;
        let g_info = GuildService::get_user_guild(&ctx.db, &user_id).await?;
        let mems = GuildService::list_members(&ctx.db, g.id).await?;
        let wars = GuildService::list_wars(&ctx.db, Some(g.id)).await?;
        let notice = match lang {
            Lang::En => format!("🪙 Donated **+{} Coins** to Guild Treasury!", format_coins(amount)),
            Lang::Id => format!("🪙 Donasi **+{} Coins** masuk ke Treasury Guild!", format_coins(amount)),
        };
        ctx.respond(
            interaction,
            &v2_update(ecosystem_views::render_guild_v2(
                g_info.as_ref(),
                &mems,
                &wars,
                Some(&notice),
                lang,
            )),
        )
        .await;
        return Ok(());
    }

    if let Some(rest) = cid.strip_prefix("eco:modal:prem_proof:") {
        if let Ok(purchase_id) = rest.parse::<i64>() {
            let proof = extract_modal_input(&data.components, "proof").unwrap_or_default();
            if ecosystem::handle_premium_proof_modal(&ctx, interaction, purchase_id, &user_id, &proof, lang).await? {
                return Ok(());
            }
        }
    }

    let _ = COLOR_SUCCESS;
    Ok(())
}
