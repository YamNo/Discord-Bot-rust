pub mod ecosystem_cmds;
pub mod ecosystem_views;
pub mod views;

use crate::database::Database;
use crate::economy::EconomyService;
use crate::games::{launch_solo_game, render_session, session::PlayerInfo};
use crate::handlers::BotContext;
use crate::leveling::LevelingService;
use crate::models::{GameId, LeaderboardCategory, VexoraError, VexoraResult};
use crate::utils::formatting::format_coins;
use crate::utils::theme::{
    COLOR_BLUE, COLOR_SUCCESS, v2_container, v2_ephemeral, v2_response,
    v2_response_with_attachments, v2_text,
};
use crate::utils::now_unix;
use twilight_model::guild::Permissions;
use crate::utils::validation::{normalize_room_code, validate_wager};
use crate::utils::{Lang, tr};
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
use twilight_util::builder::command::{
    BooleanBuilder, ChannelBuilder, CommandBuilder, IntegerBuilder, SubCommandBuilder, StringBuilder,
    UserBuilder,
};

/// Builds all Slash Commands required by Vexora.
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
            "Open Vexora interactive guide & command list",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "menu",
            "Open Vexora Main Gaming Hub (Interactive UI)",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "games",
            "Open Game Launcher or play one of 21 mini games",
            CommandType::ChatInput,
        )
        .option(
            StringBuilder::new("game", "Choose a mini game to play")
                .choices(game_choices.clone()),
        )
        .option(UserBuilder::new("opponent", "Challenge another player (1v1 multiplayer)"))
        .option(
            IntegerBuilder::new("wager", "Vexora Coins wager amount (optional)")
                .min_value(0)
                .max_value(100_000),
        )
        .build(),
        CommandBuilder::new(
            "profile",
            "View Player Profile Card, Level, XP Progress Bar & Badges",
            CommandType::ChatInput,
        )
        .option(UserBuilder::new("user", "Player whose profile to view"))
        .build(),
        CommandBuilder::new(
            "leaderboard",
            "View Vexora rankings (Richest, Level, Wins, XP, Games)",
            CommandType::ChatInput,
        )
        .option(
            StringBuilder::new("category", "Initial leaderboard category").choices([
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
            "Claim daily Vexora Coins bonus & build your Daily Streak",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "balance",
            "Manage Wallet, Bank, Deposit, Withdraw & Coin Transfers",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "shop",
            "Open Vexora Armory & Shop for Gear, Boosters & Crates",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "inventory",
            "View, equip, or use items in your Inventory",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "stats",
            "View detailed win records & stats per mini game",
            CommandType::ChatInput,
        )
        .option(UserBuilder::new("user", "Player whose stats to view"))
        .build(),
        CommandBuilder::new(
            "achievements",
            "View Achievement Badges, progress & claim rewards",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "join",
            "Join a friend's multiplayer game room using a room code",
            CommandType::ChatInput,
        )
        .option(StringBuilder::new("code", "Multiplayer room code (e.g. NX4K9A)").required(true))
        .build(),
        CommandBuilder::new(
            "lang",
            "Change bot language / Ubah bahasa bot (English / Bahasa Indonesia)",
            CommandType::ChatInput,
        )
        .option(
            StringBuilder::new("language", "Select bot language / Pilih bahasa bot").choices([
                ("🇺🇸 English (Default)", "en"),
                ("🇮🇩 Bahasa Indonesia", "id"),
            ]),
        )
        .build(),
        CommandBuilder::new(
            "support",
            "Donate via QRIS & get the Vexora Discord Support Server link",
            CommandType::ChatInput,
        )
        .build(),
        CommandBuilder::new(
            "reminder",
            "Opt-in reminders for daily rewards, quests, and events (DM & server channel)",
            CommandType::ChatInput,
        )
        .option(
            SubCommandBuilder::new("on", "Enable personal DM reminders")
                .option(BooleanBuilder::new("daily", "Remind me about daily rewards"))
                .option(BooleanBuilder::new("quests", "Remind me about claimable quests"))
                .option(BooleanBuilder::new("events", "Remind me about active events")),
        )
        .option(SubCommandBuilder::new("off", "Disable all personal DM reminders"))
        .option(SubCommandBuilder::new("status", "Show your reminder preferences"))
        .option(
            SubCommandBuilder::new("channel", "Set the server reminder channel (Manage Server only)")
                .option(ChannelBuilder::new("channel", "Channel for reminder announcements").required(true)),
        )
        .option(SubCommandBuilder::new("test", "Send a test reminder to yourself"))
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
    ctx: &BotContext,
    interaction: &Interaction,
    data: &CommandData,
) -> VexoraResult<InteractionResponse> {
    let db = &ctx.db;
    let cache = &ctx.cache;
    let games = &ctx.games;
    let mp = &ctx.multiplayer;

    let actor = interaction
        .author()
        .ok_or_else(|| VexoraError::Internal("User tidak ditemukan.".into()))?;
    let actor_id = actor.id.to_string();
    let actor_display = user_display_name(actor);
    let actor_avatar = user_avatar_url(actor);

    let player = db
        .ensure_player_cached(cache, &actor_id, &actor.name, &actor_display, Some(&actor_avatar))
        .await?;
    let lang = db.get_user_language_cached(cache, &actor_id).await;

    if let Some(eco_resp) =
        ecosystem_cmds::handle_ecosystem_command(ctx, interaction, data, &actor_id, &player, lang)
            .await?
    {
        return Ok(eco_resp);
    }

    match data.name.as_str() {
        "help" => Ok(views::render_help("overview", lang)),

        "menu" => Ok(v2_response(views::render_main_menu_v2(&player, lang))),

        "lang" => {
            if let Some(raw) = opt_str(data, "language") {
                let new_lang = Lang::from_str(raw);
                db.set_user_language(cache, &actor_id, new_lang).await?;
                Ok(v2_response(views::render_lang_v2(new_lang, true)))
            } else {
                Ok(v2_response(views::render_lang_v2(lang, false)))
            }
        }

        "games" => {
            let game_opt = opt_str(data, "game").and_then(GameId::from_str);
            let opp_opt = opt_user(data, "opponent");
            let wager = opt_int(data, "wager").unwrap_or(0);
            validate_wager(wager, true)?;

            match (game_opt, opp_opt) {
                (Some(game), Some(opp)) => {
                    if opp.bot {
                        return Err(VexoraError::Validation(
                            tr(
                                lang,
                                "You cannot challenge a Bot account! Leave opponent empty to play against Vexora AI.",
                                "Tidak bisa menantang akun Bot! Kosongkan opsi opponent untuk bermain melawan AI Vexora.",
                            )
                            .into(),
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
                    Ok(v2_response(views::render_challenge_v2(&invite, None, false, lang)))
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
                        interaction.guild_id.map(|g| g.get().to_string()),
                    )
                    .await?;
                    let arc = games.get_session(&sid)?;
                    let mut guard = arc.lock().await;
                    guard.lang = lang;
                    Ok(v2_response(render_session(&guard)))
                }
                (None, _) => Ok(v2_response(views::render_games_launcher_v2(None, lang))),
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
            let guild_str = interaction.guild_id.map(|g| g.get().to_string());
            let premium_badge = crate::premium::PremiumService::active_tier_for(
                db,
                guild_str.as_deref(),
                Some(&tid),
            )
            .await
            .map(|t| t.badge);
            Ok(v2_response(views::render_profile_card_v2(
                &tp,
                rank,
                &badges,
                tid == actor_id,
                premium_badge.as_deref(),
                lang,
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
                lang,
            )))
        }

        "daily" => {
            let guild_str = interaction.guild_id.map(|g| g.get().to_string());
            let receipt = EconomyService::claim_daily_in_guild(
                db,
                &actor_id,
                guild_str.as_deref(),
                lang,
            )
            .await?;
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
                lang,
            )))
        }

        "balance" => {
            let daily_cd = db.remaining_cooldown(&actor_id, "daily").await?;
            let weekly_cd = db.remaining_cooldown(&actor_id, "weekly").await?;
            let work_cd = db.remaining_cooldown(&actor_id, "work").await?;
            Ok(v2_response(views::render_balance_v2(
                &player, daily_cd, weekly_cd, work_cd, None, lang,
            )))
        }

        "shop" => Ok(v2_response(views::render_shop_v2(&player, None, None, lang))),

        "inventory" => {
            let items = db.get_inventory(&actor_id).await?;
            Ok(v2_response(views::render_inventory_v2(&player, &items, None, lang)))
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
            Ok(v2_response(views::render_stats_v2(&tp, &stats, None, lang)))
        }

        "achievements" => {
            let _ = LevelingService::evaluate_achievements(db, &actor_id).await?;
            let statuses = LevelingService::get_achievement_statuses(db, &actor_id).await?;
            Ok(v2_response(views::render_achievements_v2(&statuses, 0, None, lang)))
        }

        "join" => {
            let raw = opt_str(data, "code").unwrap_or_default();
            let code = normalize_room_code(raw)?;
            let room = mp.join_lobby(&code, actor_id, actor_display, true)?;
            Ok(v2_response(views::render_lobby_v2(&room, lang)))
        }

        "support" => {
            let (discord_url, web_url) = views::support_urls();
            Ok(v2_response_with_attachments(
                views::render_support_v2(&discord_url, &web_url, lang),
                vec![
                    views::support_qris_attachment(),
                    views::support_paypal_attachment(),
                ],
            ))
        }

        "reminder" => handle_reminder_command(db, interaction, data, &actor_id, lang).await,

        other => Ok(v2_ephemeral(vec![v2_container(
            COLOR_BLUE,
            vec![v2_text(match lang {
                Lang::En => format!("Unknown command `/{other}`."),
                Lang::Id => format!("Perintah `/{other}` tidak dikenal."),
            })],
        )])),
    }
}

/// Handles `/reminder` subcommands for personal DM opt-in and server channel setup.
async fn handle_reminder_command(
    db: &Database,
    interaction: &Interaction,
    data: &CommandData,
    actor_id: &str,
    lang: Lang,
) -> VexoraResult<InteractionResponse> {
    let Some(opt) = data.options.first() else {
        return Ok(v2_ephemeral(vec![v2_container(
            COLOR_BLUE,
            vec![v2_text(
                tr(lang, "Choose a `/reminder` subcommand.", "Pilih subcommand `/reminder`.").to_string(),
            )],
        )]));
    };
    let (sub, opts) = match &opt.value {
        CommandOptionValue::SubCommand(inner) => (opt.name.as_str(), inner.as_slice()),
        _ => ("", &[][..]),
    };
    let sub_bool = |name: &str| -> Option<bool> {
        opts.iter().find(|o| o.name == name).and_then(|o| match &o.value {
            CommandOptionValue::Boolean(b) => Some(*b),
            _ => None,
        })
    };

    match sub {
        "on" => {
            let prefs = db
                .update_reminder_prefs(
                    actor_id,
                    Some(true),
                    sub_bool("daily"),
                    sub_bool("quests"),
                    sub_bool("events"),
                )
                .await?;
            Ok(v2_ephemeral(vec![v2_container(
                COLOR_SUCCESS,
                vec![v2_text(render_reminder_status_text(&prefs, lang))],
            )]))
        }
        "off" => {
            let prefs = db.update_reminder_prefs(actor_id, Some(false), None, None, None).await?;
            Ok(v2_ephemeral(vec![v2_container(
                COLOR_BLUE,
                vec![v2_text(render_reminder_status_text(&prefs, lang))],
            )]))
        }
        "status" => {
            let prefs = db.get_or_create_reminder_prefs(actor_id).await?;
            Ok(v2_ephemeral(vec![v2_container(
                COLOR_BLUE,
                vec![v2_text(render_reminder_status_text(&prefs, lang))],
            )]))
        }
        "channel" => {
            let can_manage = interaction
                .member
                .as_ref()
                .map(|m| {
                    m.permissions.is_some_and(|p| {
                        p.contains(Permissions::MANAGE_GUILD)
                            || p.contains(Permissions::ADMINISTRATOR)
                    })
                })
                .unwrap_or(false);
            if !can_manage {
                return Err(VexoraError::UnauthorizedAction);
            }
            let guild_id = interaction
                .guild_id
                .ok_or_else(|| VexoraError::Validation("Command ini hanya bisa dipakai di server.".into()))?;
            let channel_id = opts.iter().find_map(|o| match &o.value {
                CommandOptionValue::Channel(id) => Some(id.get().to_string()),
                _ => None,
            });
            let Some(channel_id) = channel_id else {
                return Err(VexoraError::Validation("Pilih channel tujuan.".into()));
            };
            db.set_server_reminder_channel(&guild_id.get().to_string(), true, Some(&channel_id))
                .await?;
            Ok(v2_ephemeral(vec![v2_container(
                COLOR_SUCCESS,
                vec![v2_text(match lang {
                    Lang::En => format!("🔔 Server reminders will be posted in <#{channel_id}>."),
                    Lang::Id => format!("🔔 Pengingat server akan dikirim ke <#{channel_id}>."),
                })],
            )]))
        }
        "test" => {
            let now = now_unix();
            let key = format!("test:{actor_id}:{now}");
            db.enqueue_notification(
                actor_id,
                interaction.guild_id.map(|g| g.get().to_string()).as_deref(),
                "test",
                "dm",
                &key,
                match lang {
                    Lang::En => "🔔 Test reminder from VEXORA! Your daily reward is ready.",
                    Lang::Id => "🔔 Pengingat uji dari VEXORA! Hadiah harianmu sudah siap.",
                },
            )
            .await?;
            Ok(v2_ephemeral(vec![v2_container(
                COLOR_SUCCESS,
                vec![v2_text(match lang {
                    Lang::En => "✅ Test reminder queued. It will be delivered shortly.".to_string(),
                    Lang::Id => "✅ Pengingat uji diantrekan. Akan dikirim sebentar lagi.".to_string(),
                })],
            )]))
        }
        _ => Err(VexoraError::Validation(
            tr(lang, "Invalid Reminder subcommand.", "Subcommand Reminder tidak valid.").to_string(),
        )),
    }
}

fn render_reminder_status_text(prefs: &crate::models::ReminderPref, lang: Lang) -> String {
    let yn = |v: i64| if v != 0 { "on" } else { "off" };
    match lang {
        Lang::En => format!(
            "## 🔔 Reminder Preferences\nDM reminders: **{}**\n• Daily: **{}**\n• Quests: **{}**\n• Events: **{}**",
            yn(prefs.dm_enabled),
            yn(prefs.notify_daily),
            yn(prefs.notify_quests),
            yn(prefs.notify_events)
        ),
        Lang::Id => format!(
            "## 🔔 Preferensi Pengingat\nPengingat DM: **{}**\n• Harian: **{}**\n• Quest: **{}**\n• Event: **{}**",
            yn(prefs.dm_enabled),
            yn(prefs.notify_daily),
            yn(prefs.notify_quests),
            yn(prefs.notify_events)
        ),
    }
}

/// Helper to build achievement claim notification string.
pub fn format_claim_banner(count: usize, coins: i64, xp: i64, lvl: Option<i64>, lang: Lang) -> String {
    let mut s = match lang {
        Lang::En => format!(
            "🎉 Claimed **{count} Achievement(s)** → **+{}🪙** & **+{} XP**!",
            format_coins(coins),
            format_coins(xp)
        ),
        Lang::Id => format!(
            "🎉 Berhasil mengklaim **{count} Achievement** → **+{}🪙** & **+{} XP**!",
            format_coins(coins),
            format_coins(xp)
        ),
    };
    if let Some(l) = lvl {
        s.push_str(&match lang {
            Lang::En => format!("\n🎊 **LEVEL UP to Level {l}!**"),
            Lang::Id => format!("\n🎊 **LEVEL UP ke Level {l}!**"),
        });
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
