pub mod ecosystem_cmds;
pub mod ecosystem_views;
pub mod views;

use crate::cache::CacheService;
use crate::database::Database;
use crate::economy::EconomyService;
use crate::games::{launch_solo_game, render_session, session::PlayerInfo};
use crate::leveling::LevelingService;
use crate::models::{GameId, LeaderboardCategory, VexoraError, VexoraResult};
use crate::rpg::RpgBattleManager;
use crate::systems::MultiplayerManager;
use crate::utils::formatting::format_coins;
use crate::utils::theme::{
    COLOR_BLUE, COLOR_SUCCESS, v2_container, v2_ephemeral, v2_response,
    v2_response_with_attachments, v2_text,
};
use crate::utils::validation::{normalize_room_code, validate_wager};
use twilight_model::{
    application::{
        command::{Command, CommandType},
        interaction::{
            Interaction, InteractionData,
            application_command::{CommandData, CommandOptionValue},
        },
    },
    http::interaction::InteractionResponse,
    user::User,
};
use twilight_util::builder::command::{CommandBuilder, IntegerBuilder, StringBuilder, UserBuilder};

use crate::games::session::GameManager;

/// Builds all 11 global/guild Slash Commands required by Vexora.
pub fn build_commands() -> Vec<Command> {
    let game_choices: Vec<(&str, &str)> = GameId::ALL
        .into_iter()
        .map(|g| (g.display_name(), g.as_str()))
        .collect();

    vec![
        CommandBuilder::new(
            "help",
            "Buka panduan interaktif & daftar perintah Vexora",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "menu",
            "Buka Vexora Main Gaming Hub (Interactive UI)",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "games",
            "Buka Game Launcher atau langsung mainkan salah satu dari 21 mini games",
            CommandType::ChatInput,
        )
        .option(
            StringBuilder::new("game", "Pilih mini game yang ingin dimainkan")
                .choices(game_choices.clone()),
        )
        .option(UserBuilder::new("opponent", "Tantang pemain lain (mode multiplayer 1v1)"))
        .option(
            IntegerBuilder::new("wager", "Jumlah taruhan Vexora Coins (opsional)")
                .min_value(0)
                .max_value(100_000),
        )
        .build(),
        CommandBuilder::new(
            "profile",
            "Lihat Player Profile Card, Level, XP Progress Bar & Badges",
            CommandType::ChatInput,
        )
        .option(UserBuilder::new("user", "Pemain yang ingin dilihat profilnya"))
        .build(),
        CommandBuilder::new(
            "leaderboard",
            "Lihat papan peringkat Vexora (Richest, Level, Wins, XP, Games)",
            CommandType::ChatInput,
        )
        .option(
            StringBuilder::new("category", "Kategori peringkat awal").choices([
                ("Richest Player", "richest"),
                ("Highest Level", "level"),
                ("Most Wins", "wins"),
                ("Most Total XP", "xp"),
                ("Most Games Played", "games"),
            ]),
        )
        .build(),
        CommandBuilder::new(
            "daily",
            "Klaim bonus Vexora Coins harian & tingkatkan Daily Streak",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "balance",
            "Kelola Wallet, Bank, Deposit, Withdraw & Transfer Coin",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "shop",
            "Buka Vexora Armory & Shop untuk membeli Gear, Booster & Crate",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "inventory",
            "Lihat, pasang, atau gunakan item di Inventory milikmu",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "stats",
            "Lihat statistik kemenangan & rekor detail per mini game",
            CommandType::ChatInput,
        )
        .option(UserBuilder::new("user", "Pemain yang ingin dilihat statistiknya"))
        .build(),
        CommandBuilder::new(
            "achievements",
            "Lihat daftar Achievement Badges, progres & klaim hadiah",
            CommandType::ChatInput,
        )
        .build(),
    ];
    let _ = ();
    let mut cmds = vec![
        CommandBuilder::new(
            "help",
            "Buka panduan interaktif & daftar perintah Vexora",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "menu",
            "Buka Vexora Main Gaming Hub (Interactive UI)",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "games",
            "Buka Game Launcher atau langsung mainkan salah satu dari 21 mini games",
            CommandType::ChatInput,
        )
        .option(
            StringBuilder::new("game", "Pilih mini game yang ingin dimainkan")
                .choices(game_choices.clone()),
        )
        .option(UserBuilder::new("opponent", "Tantang pemain lain (mode multiplayer 1v1)"))
        .option(
            IntegerBuilder::new("wager", "Jumlah taruhan Vexora Coins (opsional)")
                .min_value(0)
                .max_value(100_000),
        )
        .build(),
        CommandBuilder::new(
            "profile",
            "Lihat Player Profile Card, Level, XP Progress Bar & Badges",
            CommandType::ChatInput,
        )
        .option(UserBuilder::new("user", "Pemain yang ingin dilihat profilnya"))
        .build(),
        CommandBuilder::new(
            "leaderboard",
            "Lihat papan peringkat Vexora (Richest, Level, Wins, XP, Games)",
            CommandType::ChatInput,
        )
        .option(
            StringBuilder::new("category", "Kategori peringkat awal").choices([
                ("Richest Player", "richest"),
                ("Highest Level", "level"),
                ("Most Wins", "wins"),
                ("Most Total XP", "xp"),
                ("Most Games Played", "games"),
            ]),
        )
        .build(),
        CommandBuilder::new(
            "daily",
            "Klaim bonus Vexora Coins harian & tingkatkan Daily Streak",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "balance",
            "Kelola Wallet, Bank, Deposit, Withdraw & Transfer Coin",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "shop",
            "Buka Vexora Armory & Shop untuk membeli Gear, Booster & Crate",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "inventory",
            "Lihat, pasang, atau gunakan item di Inventory milikmu",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "stats",
            "Lihat statistik kemenangan & rekor detail per mini game",
            CommandType::ChatInput,
        )
        .option(UserBuilder::new("user", "Pemain yang ingin dilihat statistiknya"))
        .build(),
        CommandBuilder::new(
            "achievements",
            "Lihat daftar Achievement Badges, progres & klaim hadiah",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "join",
            "Gabung room game multiplayer bareng teman menggunakan kode room",
            CommandType::ChatInput,
        )
        .option(StringBuilder::new("code", "Kode room multiplayer (contoh: NX4K9A)").required(true))
        .build(),
        CommandBuilder::new(
            "support",
            "Donasi via QRIS & link Discord Support Server Vexora",
            CommandType::ChatInput,
        )
        .build(),
    ];
    cmds.extend(ecosystem_cmds::build_ecosystem_commands());
    cmds
}

pub fn user_avatar_url(user: &User) -> String {
    match &user.avatar {
        Some(hash) => {
            let ext = if hash.is_animated() { "gif" } else { "png" };
            format!("https://cdn.discordapp.com/avatars/{}/{hash}.{ext}", user.id)
        }
        None => {
            let idx = (user.id.get() >> 22) % 6;
            format!("https://cdn.discordapp.com/embed/avatars/{idx}.png")
        }
    }
}

pub fn user_display_name(user: &User) -> String {
    user.global_name
        .clone()
        .unwrap_or_else(|| user.name.clone())
}

fn opt_str<'a>(data: &'a CommandData, name: &str) -> Option<&'a str> {
    data.options.iter().find(|o| o.name == name).and_then(|o| {
        if let CommandOptionValue::String(s) = &o.value {
            Some(s.as_str())
        } else {
            None
        }
    })
}

fn opt_int(data: &CommandData, name: &str) -> Option<i64> {
    data.options.iter().find(|o| o.name == name).and_then(|o| {
        if let CommandOptionValue::Integer(i) = &o.value {
            Some(*i)
        } else {
            None
        }
    })
}

fn opt_user<'a>(data: &'a CommandData, name: &str) -> Option<&'a User> {
    let uid = data.options.iter().find(|o| o.name == name).and_then(|o| {
        if let CommandOptionValue::User(id) = &o.value {
            Some(*id)
        } else {
            None
        }
    })?;
    data.resolved.as_ref()?.users.get(&uid)
}

pub async fn handle_slash_command(
    db: &Database,
    cache: &CacheService,
    games: &GameManager,
    mp: &MultiplayerManager,
    rpg_mgr: &RpgBattleManager,
    interaction: &Interaction,
    data: &CommandData,
) -> VexoraResult<InteractionResponse> {
    let actor = interaction
        .author()
        .ok_or_else(|| VexoraError::Internal("User tidak ditemukan.".into()))?;
    let actor_id = actor.id.to_string();
    let actor_display = user_display_name(actor);
    let actor_avatar = user_avatar_url(actor);

    let player = db
        .ensure_player_cached(cache, &actor_id, &actor.name, &actor_display, Some(&actor_avatar))
        .await?;

    if let Some(eco_resp) =
        ecosystem_cmds::handle_ecosystem_command(db, rpg_mgr, interaction, data, &actor_id, &player)
            .await?
    {
        return Ok(eco_resp);
    }

    match data.name.as_str() {
        "help" => Ok(views::render_help("overview")),

        "menu" => Ok(v2_response(views::render_main_menu_v2(&player))),

        "games" => {
            let game_opt = opt_str(data, "game").and_then(GameId::from_str);
            let opp_opt = opt_user(data, "opponent");
            let wager = opt_int(data, "wager").unwrap_or(0);
            validate_wager(wager, true)?;

            match (game_opt, opp_opt) {
                (Some(game), Some(opp)) => {
                    if opp.bot {
                        return Err(VexoraError::Validation(
                            "Tidak bisa menantang akun Bot! Kosongkan opsi opponent untuk bermain melawan AI Vexora.".into(),
                        ));
                    }
                    let opp_id = opp.id.to_string();
                    let opp_display = user_display_name(opp);
                    let opp_avatar = user_avatar_url(opp);
                    db.ensure_player(&opp_id, &opp.name, &opp_display, Some(&opp_avatar))
                        .await?;

                    let channel_id = interaction.channel.as_ref().map(|c| c.id.get()).unwrap_or(0);
                    let invite = mp.create_challenge(
                        game,
                        actor_id,
                        actor_display,
                        opp_id,
                        opp_display,
                        wager,
                        channel_id,
                    )?;
                    Ok(v2_response(views::render_challenge_v2(&invite, None, false)))
                }
                (Some(game), None) => {
                    let sid = launch_solo_game(
                        db,
                        games,
                        game,
                        PlayerInfo {
                            user_id: actor_id,
                            name: actor_display,
                        },
                        wager,
                    )
                    .await?;
                    let arc = games.get_session(&sid)?;
                    let guard = arc.lock().await;
                    Ok(v2_response(render_session(&guard)))
                }
                (None, _) => Ok(v2_response(views::render_games_launcher_v2(None))),
            }
        }

        "profile" => {
            let target = opt_user(data, "user").unwrap_or(actor);
            let tid = target.id.to_string();
            let t_disp = user_display_name(target);
            let t_av = user_avatar_url(target);
            let tp = db
                .ensure_player(&tid, &target.name, &t_disp, Some(&t_av))
                .await?;
            let rank = db
                .get_player_rank(&tid, LeaderboardCategory::HighestLevel)
                .await?;
            let unlocked = db.get_achievements(&tid).await?;
            let badges: Vec<String> = unlocked
                .iter()
                .filter_map(|ua| {
                    crate::models::ACHIEVEMENTS
                        .iter()
                        .find(|a| a.id == ua.achievement_id)
                        .map(|a| a.badge.to_string())
                })
                .collect();
            Ok(v2_response(views::render_profile_card_v2(
                &tp,
                rank,
                &badges,
                tid == actor_id,
            )))
        }

        "leaderboard" => {
            let cat = opt_str(data, "category")
                .map(LeaderboardCategory::from_str)
                .unwrap_or(LeaderboardCategory::Richest);
            let total = db.count_players().await?;
            let total_pages = (total as usize).div_ceil(10).max(1);
            let entries = db.get_leaderboard(cat, 10, 0).await?;
            let rank = db.get_player_rank(&actor_id, cat).await?;
            Ok(v2_response(views::render_leaderboard_v2(
                cat,
                &entries,
                0,
                total_pages,
                rank,
            )))
        }

        "daily" => {
            let receipt = EconomyService::claim_daily(db, &actor_id).await?;
            let updated = db.get_player(&actor_id).await?;
            let weekly_cd = db.remaining_cooldown(&actor_id, "weekly").await?;
            let work_cd = db.remaining_cooldown(&actor_id, "work").await?;
            let banner = format!("### ✅ {}\n{}", receipt.title, receipt.description);
            Ok(v2_response(views::render_balance_v2(
                &updated,
                crate::economy::DAILY_COOLDOWN_SECS,
                weekly_cd,
                work_cd,
                Some(&banner),
            )))
        }

        "balance" => {
            let daily_cd = db.remaining_cooldown(&actor_id, "daily").await?;
            let weekly_cd = db.remaining_cooldown(&actor_id, "weekly").await?;
            let work_cd = db.remaining_cooldown(&actor_id, "work").await?;
            Ok(v2_response(views::render_balance_v2(
                &player, daily_cd, weekly_cd, work_cd, None,
            )))
        }

        "shop" => Ok(v2_response(views::render_shop_v2(&player, None, None))),

        "inventory" => {
            let items = db.get_inventory(&actor_id).await?;
            Ok(v2_response(views::render_inventory_v2(&player, &items, None)))
        }

        "stats" => {
            let target = opt_user(data, "user").unwrap_or(actor);
            let tid = target.id.to_string();
            let t_disp = user_display_name(target);
            let t_av = user_avatar_url(target);
            let tp = db
                .ensure_player(&tid, &target.name, &t_disp, Some(&t_av))
                .await?;
            let stats = db.get_game_stats(&tid).await?;
            Ok(v2_response(views::render_stats_v2(&tp, &stats, None)))
        }

        "achievements" => {
            let _ = LevelingService::evaluate_achievements(db, &actor_id).await?;
            let statuses = LevelingService::get_achievement_statuses(db, &actor_id).await?;
            Ok(v2_response(views::render_achievements_v2(&statuses, 0, None)))
        }

        "join" => {
            let raw = opt_str(data, "code").unwrap_or_default();
            let code = normalize_room_code(raw)?;
            let room = mp.join_lobby(&code, actor_id, actor_display, true)?;
            Ok(v2_response(views::render_lobby_v2(&room)))
        }

        "support" => {
            let (discord_url, web_url) = views::support_urls();
            Ok(v2_response_with_attachments(
                views::render_support_v2(&discord_url, &web_url),
                vec![views::support_qris_attachment()],
            ))
        }

        other => Ok(v2_ephemeral(vec![v2_container(
            COLOR_BLUE,
            vec![v2_text(format!("Perintah `/{other}` tidak dikenal."))],
        )])),
    }
}

/// Helper to build achievement claim notification string.
pub fn format_claim_banner(count: usize, coins: i64, xp: i64, lvl: Option<i64>) -> String {
    let mut s = format!(
        "🎉 Berhasil mengklaim **{count} Achievement** → **+{}🪙** & **+{} XP**!",
        format_coins(coins),
        format_coins(xp)
    );
    if let Some(l) = lvl {
        s.push_str(&format!("\n🎊 **LEVEL UP ke Level {l}!**"));
    }
    s
}

/// Helper for quick success ephemeral toast.
pub fn ok_toast(msg: &str) -> InteractionResponse {
    v2_ephemeral(vec![v2_container(COLOR_SUCCESS, vec![v2_text(msg.to_string())])])
}

/// Helper to extract CommandData from Interaction if present.
pub fn as_command_data(interaction: &Interaction) -> Option<&CommandData> {
    match &interaction.data {
        Some(InteractionData::ApplicationCommand(d)) => Some(d),
        _ => None,
    }
}
