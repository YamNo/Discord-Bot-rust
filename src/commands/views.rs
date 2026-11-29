use crate::leveling::LevelingService;
use crate::models::{
    AchievementStatus, ChallengeInvite, GameCategory, GameId, GameStat, InventoryEntry,
    LeaderboardCategory, LeaderboardEntry, LobbyRoom, LobbyStatus, LobbyVisibility, Player,
    SHOP_ITEMS, find_shop_item,
};
use crate::utils::formatting::{
    format_coins, format_duration, mini_progress_bar, xp_progress_bar,
};
use crate::utils::now_unix;
use crate::utils::theme::{
    COLOR_BLUE, COLOR_CYAN, COLOR_GOLD, COLOR_PURPLE, COLOR_SUCCESS, embed_response, vexora_embed,
    v2_action_row, v2_btn, v2_container, v2_divider, v2_link_btn, v2_media_gallery, v2_raw_btn,
    v2_section_btn, v2_section_thumb, v2_select_option, v2_select_text, v2_select_user, v2_text,
};
use twilight_model::{
    channel::message::component::{ButtonStyle, Component},
    http::{attachment::Attachment, interaction::InteractionResponse},
};

pub const DEFAULT_AVATAR_URL: &str = "https://cdn.discordapp.com/embed/avatars/1.png";
pub const DEFAULT_SUPPORT_DISCORD_URL: &str = "https://discord.gg/Nu4a9ytera";
pub const DEFAULT_WEB_SUPPORT_URL: &str = "https://vxora.my.id/support";
pub const QRIS_PNG: &[u8] = include_bytes!("../../public/qris.png");

/// Returns `(support_discord_url, web_support_url)` from env with safe production defaults.
pub fn support_urls() -> (String, String) {
    let discord_url = std::env::var("SUPPORT_DISCORD_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_SUPPORT_DISCORD_URL.to_string());
    let web_url = std::env::var("FRONTEND_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(|u| format!("{}/support", u.trim_end_matches('/')))
        .unwrap_or_else(|| DEFAULT_WEB_SUPPORT_URL.to_string());
    (discord_url, web_url)
}

pub fn support_qris_attachment() -> Attachment {
    let mut att = Attachment::from_bytes("qris.png".to_string(), QRIS_PNG.to_vec(), 1);
    att.description = Some("QRIS Donasi VEXORA — FAHPS (NMID: ID1026576996890)".to_string());
    att
}

// ============================================================================
// /help — Modern Dark-Mode Embed + Interactive Topic Select Menu
// ============================================================================

pub fn render_help(topic: &str) -> InteractionResponse {
    let (title, desc, color) = match topic {
        "games" => (
            "🎮 Panduan 21 Mini Games Vexora",
            "**Strategy & Board:** Tic Tac Toe, Rock Paper Scissors, Minesweeper, Connect Four\n\
             **Word & Logic:** Wordle (Modal), Hangman, Quiz Battle, Trivia, Math Battle\n\
             **Casino & Wager:** Blackjack, Slot Machine, Coin Flip, Dice Roll\n\
             **Arcade & Gathering:** Memory Match, Number Guessing, Reaction Test, Fishing, Mining\n\
             **Party & Social:** Bingo, Werewolf, Mafia\n\n\
             Gunakan `/games` atau klik tombol di bawah untuk langsung bermain Solo atau Multiplayer!",
            COLOR_PURPLE,
        ),
        "economy" => (
            "💰 Sistem Ekonomi & Toko Vexora",
            "• `/balance` — Lihat Wallet & Bank, lakukan **Deposit**, **Withdraw**, & **Transfer Coin**\n\
             • `/daily` — Klaim bonus harian + **Daily Streak**\n\
             • `/shop` — Beli Joran Pancing, Pickaxe, XP/Luck Booster, Bank Vault, Crate, & Badge\n\
             • `/inventory` — Equip gear, aktifkan booster, atau buka Vexora Mystery Crate!\n\
             • Di menu `/balance`, tersedia juga tombol **Weekly Reward** & **Work**!",
            COLOR_BLUE,
        ),
        "leveling" => (
            "⚡ Leveling, Stats & Achievements",
            "• Mainkan game apa saja untuk meraih **XP** dan **Vexora Coins**.\n\
             • Naik level memberikan bonus koin otomatis (`level × 120🪙`)!\n\
             • `/profile` — Kartu profil lengkap dengan XP Progress Bar & Badge.\n\
             • `/stats` — Statistik detail per game (Wins, Win Rate, Best Score, Streak).\n\
             • `/achievements` — 16 Achievement dengan hadiah Coins & XP yang bisa diklaim.",
            COLOR_CYAN,
        ),
        "multiplayer" => (
            "🌐 Multiplayer, Lobby & Matchmaking",
            "• **Challenge Player:** `/games game:<pilih> opponent:@teman wager:<koin>`\n\
             • **Public / Private Lobby:** Buat room lewat `/games` → pilih **Lobby** atau **Private Room** (dapat Kode Room `XXXXXX`)\n\
             • **Gabung via Kode:** `/join code:<kode>` untuk langsung masuk ke room temanmu!\n\
             • **Invite Friend:** Undang teman langsung di dalam Lobby via dropdown User\n\
             • **Matchmaking:** Klik **⚡ Quick Match** untuk dipasangkan otomatis dengan pemain lain\n\
             • **Spectator Mode:** Klik **👁️ Spectate** di Lobby atau papan permainan aktif!",
            COLOR_PURPLE,
        ),
        _ => (
            "⚡ Vexora Gaming OS — Pusat Bantuan",
            "Selamat datang di **Vexora**, bot gaming Discord modern bertema **Dark Cyber** dengan **21 Mini Games**, **Economy**, **Leveling**, dan **Multiplayer**!\n\n\
             **Daftar Slash Commands:**\n\
             `/menu` • `/games` • `/join` • `/profile` • `/leaderboard` • `/daily` • `/balance` • `/shop` • `/inventory` • `/stats` • `/achievements` • `/support` • `/help`\n\n\
             Pilih topik di menu dropdown di bawah untuk melihat detail setiap sistem.",
            COLOR_BLUE,
        ),
    };

    let (support_discord, _) = support_urls();
    let embed = vexora_embed(title, desc, color);
    let select = v2_action_row(vec![v2_select_text(
        "help:topic",
        "Pilih kategori panduan Vexora...",
        vec![
            v2_select_option("Overview & Commands", "overview", Some("Ringkasan fitur utama"), Some("🏠"), topic == "overview"),
            v2_select_option("21 Mini Games", "games", Some("Daftar seluruh game"), Some("🎮"), topic == "games"),
            v2_select_option("Economy & Shop", "economy", Some("Wallet, Bank, Shop, Inventory"), Some("💰"), topic == "economy"),
            v2_select_option("Leveling & Badges", "leveling", Some("XP, Profile, Achievements"), Some("⚡"), topic == "leveling"),
            v2_select_option("Multiplayer & Lobby", "multiplayer", Some("PvP, Private Room, Spectator"), Some("🌐"), topic == "multiplayer"),
        ],
        false,
    )]);
    let nav = v2_action_row(vec![
        v2_btn("nav:menu", "🏠 Main Hub", ButtonStyle::Primary, false),
        v2_btn("nav:games", "🎮 Game Launcher", ButtonStyle::Success, false),
        v2_btn("nav:support", "💖 Donasi & Support", ButtonStyle::Secondary, false),
        v2_link_btn(&support_discord, "💬 Support Server", None),
    ]);

    embed_response(vec![embed], vec![select, nav], false)
}

// ============================================================================
// /menu — Vexora Main Interactive Hub (Components V2)
// ============================================================================

pub fn render_main_menu_v2(player: &Player) -> Vec<Component> {
    let req_xp = LevelingService::xp_for_next_level(player.level);
    let xp_bar = xp_progress_bar(player.xp, req_xp, 10);
    let avatar = player.avatar_url.as_deref().unwrap_or(DEFAULT_AVATAR_URL);
    let badge = player
        .equipped_badge
        .as_deref()
        .and_then(find_shop_item)
        .map(|i| format!("{} ", i.emoji))
        .unwrap_or_default();

    vec![v2_container(
        COLOR_BLUE,
        vec![
            v2_section_thumb(
                vec![
                    "## ⚡ Vexora GAMING HUB".to_string(),
                    format!(
                        "{badge}**{}** • **Level {}**\n{xp_bar}\n🪙 Wallet: **{}**  •  🏦 Bank: **{}**  •  🏆 Wins: **{}**",
                        player.display_name,
                        player.level,
                        format_coins(player.wallet),
                        format_coins(player.bank),
                        format_coins(player.total_wins)
                    ),
                ],
                avatar,
            ),
            v2_divider(),
            v2_text("Pilih modul di bawah untuk mengakses seluruh fitur Vexora secara interaktif:"),
            v2_action_row(vec![
                v2_btn("nav:games", "🎮 21 Mini Games", ButtonStyle::Primary, false),
                v2_btn("nav:mp_hub", "🌐 Multiplayer", ButtonStyle::Primary, false),
                v2_btn("nav:profile", "👤 Profile", ButtonStyle::Secondary, false),
                v2_btn("nav:leaderboard", "🏆 Leaderboard", ButtonStyle::Secondary, false),
            ]),
            v2_action_row(vec![
                v2_btn("nav:balance", "💰 Balance & Bank", ButtonStyle::Success, false),
                v2_btn("econ:daily", "🎁 Claim Daily", ButtonStyle::Success, false),
                v2_btn("nav:shop", "🛒 Shop", ButtonStyle::Secondary, false),
                v2_btn("nav:inventory", "🎒 Inventory", ButtonStyle::Secondary, false),
            ]),
            v2_action_row(vec![
                v2_btn("eco:nav:rpg", "⚔️ RPG", ButtonStyle::Primary, false),
                v2_btn("eco:nav:pets", "🐾 Pets", ButtonStyle::Primary, false),
                v2_btn("eco:nav:cards", "🃏 Cards", ButtonStyle::Primary, false),
                v2_btn("eco:nav:guild", "🛡️ Guild", ButtonStyle::Secondary, false),
                v2_btn("eco:nav:market", "🏪 Market", ButtonStyle::Secondary, false),
            ]),
            v2_action_row(vec![
                v2_btn("eco:nav:quests", "📜 Quests", ButtonStyle::Success, false),
                v2_btn("eco:nav:bp", "🎫 Battle Pass", ButtonStyle::Secondary, false),
                v2_btn("eco:nav:event", "🎉 Events", ButtonStyle::Secondary, false),
                v2_btn("nav:achievements", "🏅 Achievements", ButtonStyle::Secondary, false),
                v2_btn("nav:support", "💖 Support", ButtonStyle::Success, false),
            ]),
        ],
    )]
}

/// Renders /support Components V2 card with QRIS image (`attachment://qris.png`) and Discord Support links.
pub fn render_support_v2(support_discord_url: &str, web_support_url: &str) -> Vec<Component> {
    vec![v2_container(
        COLOR_PURPLE,
        vec![
            v2_text("## 💖 Donasi & Support VEXORA"),
            v2_divider(),
            v2_text(format!(
                "Dukung pengembangan & operasional server **VEXORA** (Powered by **Nusa Studios**)!\n\n\
                 **🎁 Donasi via QRIS (Semua E-Wallet & M-Banking):**\n\
                 • Merchant: **FAHPS** (`A01`)\n\
                 • NMID: `ID1026576996890`\n\
                 • Scan QRIS di bawah lewat **GoPay, OVO, DANA, ShopeePay, BCA, Mandiri, BRI**, atau aplikasi pembayaran berlogo QRIS lainnya.\n\n\
                 **💬 Support Server & Web:**\n\
                 • Discord Support: {support_discord_url}\n\
                 • Web Donasi & QRIS: {web_support_url}"
            )),
            v2_media_gallery(vec![(
                "attachment://qris.png",
                Some("QRIS Donasi VEXORA — FAHPS (NMID: ID1026576996890)"),
            )]),
            v2_action_row(vec![
                v2_link_btn(support_discord_url, "💬 Join Support Discord", None),
                v2_link_btn(web_support_url, "🌐 Web Support & QRIS", None),
                v2_btn("nav:menu", "🏠 Main Hub", ButtonStyle::Secondary, false),
            ]),
        ],
    )]
}

// ============================================================================
// /games — Interactive 21-Game Launcher + Multiplayer Controls
// ============================================================================

pub fn render_games_launcher_v2(filter: Option<GameCategory>) -> Vec<Component> {
    let filtered: Vec<GameId> = GameId::ALL
        .into_iter()
        .filter(|g| filter.is_none_or(|c| g.category() == c))
        .collect();

    let mut preview_lines = Vec::new();
    for g in &filtered {
        let mp_tag = if g.supports_multiplayer() { "🌐 MP" } else { "👤 Solo" };
        preview_lines.push(format!("{} **{}** `{mp_tag}` — {}", g.emoji(), g.display_name(), g.description()));
    }
    let summary_text = preview_lines.into_iter().take(12).collect::<Vec<_>>().join("\n");

    let cat_opts: Vec<_> = std::iter::once(v2_select_option(
        "Semua Kategori (21 Games)",
        "all",
        Some("Tampilkan seluruh 21 mini games"),
        Some("✨"),
        filter.is_none(),
    ))
    .chain(GameCategory::ALL.into_iter().map(|c| {
        v2_select_option(
            c.title(),
            c.as_str(),
            None,
            Some(c.emoji()),
            filter == Some(c),
        )
    }))
    .collect();

    let game_opts: Vec<_> = filtered
        .iter()
        .map(|g| {
            let tag = if g.supports_multiplayer() {
                "Solo / Multiplayer"
            } else {
                "Solo Interactive"
            };
            v2_select_option(
                g.display_name(),
                g.as_str(),
                Some(tag),
                Some(g.emoji()),
                false,
            )
        })
        .collect();

    vec![v2_container(
        COLOR_PURPLE,
        vec![
            v2_section_btn(
                vec![
                    "## 🎮 Vexora Interactive Game Launcher".to_string(),
                    format!("Menampilkan **{}** game. Pilih game dari dropdown untuk langsung bermain!", filtered.len()),
                ],
                v2_raw_btn("nav:menu", Some("Main Menu"), Some("🏠"), ButtonStyle::Secondary, false),
            ),
            v2_divider(),
            v2_text(summary_text),
            v2_action_row(vec![v2_select_text(
                "games:cat",
                "Filter kategori game...",
                cat_opts,
                false,
            )]),
            v2_action_row(vec![v2_select_text(
                "games:launch",
                "Pilih & Mulai Game Solo Sekarang...",
                game_opts,
                false,
            )]),
            v2_action_row(vec![
                v2_btn("nav:mp_hub", "🌐 Lobby & Matchmaking", ButtonStyle::Primary, false),
                v2_btn("mp:join_modal", "🔑 Join Private Code", ButtonStyle::Secondary, false),
            ]),
        ],
    )]
}

// ============================================================================
// /profile — Player Profile Card (Components V2 + Avatar + XP Bar + Gear)
// ============================================================================

pub fn render_profile_card_v2(
    player: &Player,
    level_rank: Option<i64>,
    unlocked_badges: &[String],
    viewer_is_owner: bool,
) -> Vec<Component> {
    let req_xp = LevelingService::xp_for_next_level(player.level);
    let xp_bar = xp_progress_bar(player.xp, req_xp, 10);
    let avatar = player.avatar_url.as_deref().unwrap_or(DEFAULT_AVATAR_URL);
    let now = now_unix();

    let rod = player
        .equipped_rod
        .as_deref()
        .and_then(find_shop_item)
        .map(|i| format!("{} {}", i.emoji, i.name))
        .unwrap_or_else(|| "Starter Rod".into());
    let pick = player
        .equipped_pickaxe
        .as_deref()
        .and_then(find_shop_item)
        .map(|i| format!("{} {}", i.emoji, i.name))
        .unwrap_or_else(|| "Stone Pickaxe".into());
    let badge_title = player
        .equipped_badge
        .as_deref()
        .and_then(find_shop_item)
        .map(|i| format!("{} {}", i.emoji, i.name))
        .unwrap_or_else(|| "Rookie".into());

    let mut boosts = Vec::new();
    if player.xp_boost_until > now {
        boosts.push(format!("⚡ 2x XP ({})", format_duration(player.xp_boost_until - now)));
    }
    if player.luck_boost_until > now {
        boosts.push(format!("🍀 +20% Luck ({})", format_duration(player.luck_boost_until - now)));
    }
    let boost_str = if boosts.is_empty() { "Tidak ada".into() } else { boosts.join(" • ") };
    let badges_line = if unlocked_badges.is_empty() {
        "Belum ada badge terbuka".to_string()
    } else {
        unlocked_badges.iter().take(10).cloned().collect::<Vec<_>>().join(" ")
    };

    let rank_txt = level_rank.map(|r| format!("#{r}")).unwrap_or_else(|| "-".into());

    let mut children = vec![
        v2_section_thumb(
            vec![
                format!("## 👤 {} • `{badge_title}`", player.display_name),
                format!(
                    "🏅 **Level {}** (Rank {rank_txt})  •  Total XP: **{}**\n{xp_bar}",
                    player.level,
                    format_coins(player.total_xp)
                ),
            ],
            avatar,
        ),
        v2_divider(),
        v2_text(format!(
            "💰 **Ekonomi**\n• Wallet: **{}🪙**  •  Bank: **{} / {}🪙**  •  Net Worth: **{}🪙**\n\n\
             🎮 **Rekor Pertandingan**\n• Total Main: **{}** • Menang: **{}** • Kalah: **{}** • Seri: **{}**\n• Win Rate: **{:.1}%** • Win Streak: **{}🔥** (Terbaik: **{})\n\n\
             🎒 **Perlengkapan & Booster**\n• Joran: **{rod}** • Pickaxe: **{pick}**\n• Booster Aktif: **{boost_str}**\n\n\
             🏆 **Achievement Badges:** {badges_line}",
            format_coins(player.wallet),
            format_coins(player.bank),
            format_coins(player.bank_capacity),
            format_coins(player.net_worth()),
            format_coins(player.games_played),
            format_coins(player.total_wins),
            format_coins(player.total_losses),
            format_coins(player.total_draws),
            player.win_rate(),
            player.win_streak,
            player.best_win_streak,
        )),
    ];

    if viewer_is_owner {
        children.push(v2_action_row(vec![
            v2_btn("nav:stats", "📊 Statistik Game", ButtonStyle::Primary, false),
            v2_btn("nav:achievements", "🏅 Achievements", ButtonStyle::Primary, false),
            v2_btn("nav:inventory", "🎒 Inventory", ButtonStyle::Secondary, false),
            v2_btn("nav:menu", "🏠 Main Menu", ButtonStyle::Secondary, false),
        ]));
    }

    vec![v2_container(COLOR_PURPLE, children)]
}

// ============================================================================
// /leaderboard — 5 Categories + Pagination + Viewer Rank
// ============================================================================

pub fn render_leaderboard_v2(
    category: LeaderboardCategory,
    entries: &[LeaderboardEntry],
    page: usize,
    total_pages: usize,
    viewer_rank: Option<i64>,
) -> Vec<Component> {
    let start_rank = page * 10;
    let lines = if entries.is_empty() {
        "Belum ada data pemain terdaftar.".to_string()
    } else {
        entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let rank = start_rank + i + 1;
                let medal = match rank {
                    1 => "🥇",
                    2 => "🥈",
                    3 => "🥉",
                    _ => "▫️",
                };
                let metric = match category {
                    LeaderboardCategory::Richest => format!("{}🪙 Net Worth", format_coins(e.net_worth)),
                    LeaderboardCategory::HighestLevel => format!("Level {} ({} XP)", e.level, format_coins(e.total_xp)),
                    LeaderboardCategory::MostWins => format!("{} Wins ({} Games)", format_coins(e.total_wins), format_coins(e.games_played)),
                    LeaderboardCategory::MostXp => format!("{} Total XP (Lvl {})", format_coins(e.total_xp), e.level),
                    LeaderboardCategory::MostGamesPlayed => format!("{} Games ({} Wins)", format_coins(e.games_played), format_coins(e.total_wins)),
                };
                format!("{medal} **#{rank} {}** — `{metric}`", e.display_name)
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    let rank_note = viewer_rank
        .map(|r| format!("📍 Peringkatmu di kategori ini: **#{r}**"))
        .unwrap_or_else(|| "📍 Mainkan game untuk masuk papan peringkat!".into());

    let cat_opts: Vec<_> = LeaderboardCategory::ALL
        .into_iter()
        .map(|c| {
            v2_select_option(
                c.title(),
                c.as_str(),
                None,
                Some(c.emoji()),
                c == category,
            )
        })
        .collect();

    let prev_page = page.saturating_sub(1);
    let next_page = (page + 1).min(total_pages.saturating_sub(1));

    vec![v2_container(
        COLOR_GOLD,
        vec![
            v2_section_btn(
                vec![
                    format!("## {} Vexora Leaderboard — {}", category.emoji(), category.title()),
                    format!("Halaman **{} / {}** • {rank_note}", page + 1, total_pages.max(1)),
                ],
                v2_raw_btn("nav:menu", Some("Menu"), Some("🏠"), ButtonStyle::Secondary, false),
            ),
            v2_divider(),
            v2_text(lines),
            v2_action_row(vec![v2_select_text(
                "lb:cat",
                "Ganti kategori leaderboard...",
                cat_opts,
                false,
            )]),
            v2_action_row(vec![
                v2_btn(
                    format!("lb:page:{}:{}:prev", category.as_str(), prev_page),
                    "◀️ Prev",
                    ButtonStyle::Secondary,
                    page == 0,
                ),
                v2_btn(
                    format!("lb:page:{}:{}:next", category.as_str(), next_page),
                    "Next ▶️",
                    ButtonStyle::Secondary,
                    page + 1 >= total_pages,
                ),
                v2_btn(
                    format!("lb:page:{}:{page}:refresh", category.as_str()),
                    "🔄 Refresh",
                    ButtonStyle::Primary,
                    false,
                ),
            ]),
        ],
    )]
}

// ============================================================================
// /balance — Economy Dashboard (Deposit / Withdraw / Transfer Modals + Rewards)
// ============================================================================

pub fn render_balance_v2(
    player: &Player,
    daily_cd: i64,
    weekly_cd: i64,
    work_cd: i64,
    banner: Option<&str>,
) -> Vec<Component> {
    let cd_status = |secs: i64| {
        if secs <= 0 {
            "✅ Siap Klaim!".to_string()
        } else {
            format!("⏳ {}", format_duration(secs))
        }
    };

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## 💰 Dompet & Bank — {}", player.display_name),
                format!(
                    "🪙 **Wallet:** {} Coins\n🏦 **Bank:** {} / {} Coins\n💎 **Total Net Worth:** {} Coins",
                    format_coins(player.wallet),
                    format_coins(player.bank),
                    format_coins(player.bank_capacity),
                    format_coins(player.net_worth())
                ),
            ],
            v2_raw_btn("nav:shop", Some("Buka Shop"), Some("🛒"), ButtonStyle::Primary, false),
        ),
        v2_divider(),
    ];

    if let Some(msg) = banner {
        children.push(v2_text(msg.to_string()));
        children.push(v2_divider());
    }

    children.push(v2_text(format!(
        "📅 **Daily Reward:** {} (🔥 Streak: {} hari)\n🎁 **Weekly Reward:** {}\n💼 **Work Shift:** {}",
        cd_status(daily_cd),
        player.daily_streak,
        cd_status(weekly_cd),
        cd_status(work_cd),
    )));

    children.push(v2_action_row(vec![
        v2_btn("econ:daily", "🎁 Daily", ButtonStyle::Success, daily_cd > 0),
        v2_btn("econ:weekly", "📅 Weekly", ButtonStyle::Success, weekly_cd > 0),
        v2_btn("econ:work", "💼 Work", ButtonStyle::Primary, work_cd > 0),
        v2_btn("nav:menu", "🏠 Menu", ButtonStyle::Secondary, false),
    ]));
    children.push(v2_action_row(vec![
        v2_btn("econ:deposit_modal", "🏦 Deposit", ButtonStyle::Primary, false),
        v2_btn("econ:withdraw_modal", "💸 Withdraw", ButtonStyle::Primary, false),
        v2_btn("econ:transfer_pick", "🤝 Transfer Coin", ButtonStyle::Secondary, false),
    ]));

    vec![v2_container(COLOR_BLUE, children)]
}

// ============================================================================
// /shop — Vexora Armory & Item Store
// ============================================================================

pub fn render_shop_v2(player: &Player, selected_item: Option<&str>, notice: Option<&str>) -> Vec<Component> {
    let lines: String = SHOP_ITEMS
        .iter()
        .map(|item| {
            format!(
                "{} **{}** — `{}🪙` *({})*\n└ {}",
                item.emoji,
                item.name,
                format_coins(item.price),
                item.kind.label(),
                item.description
            )
        })
        .collect::<Vec<_>>()
        .join("\n");

    let item_opts: Vec<_> = SHOP_ITEMS
        .iter()
        .map(|item| {
            v2_select_option(
                format!("{} ({}🪙)", item.name, format_coins(item.price)),
                item.id,
                Some(item.kind.label()),
                Some(item.emoji),
                selected_item == Some(item.id),
            )
        })
        .collect();

    let mut children = vec![
        v2_section_btn(
            vec![
                "## 🛒 Vexora Armory & Shop".to_string(),
                format!(
                    "🪙 Saldo Wallet: **{} Coins**\nPilih item dari dropdown lalu klik Beli!",
                    format_coins(player.wallet)
                ),
            ],
            v2_raw_btn("nav:inventory", Some("Inventory"), Some("🎒"), ButtonStyle::Secondary, false),
        ),
        v2_divider(),
    ];

    if let Some(msg) = notice {
        children.push(v2_text(msg.to_string()));
        children.push(v2_divider());
    }

    children.push(v2_text(lines));
    children.push(v2_action_row(vec![v2_select_text(
        "shop:buy_select",
        "Pilih item untuk dibeli (1x)...",
        item_opts,
        false,
    )]));
    if let Some(id) = selected_item.and_then(find_shop_item) {
        children.push(v2_action_row(vec![
            v2_btn(format!("shop:buy1:{}", id.id), format!("🛒 Beli 1x {}", id.name), ButtonStyle::Success, false),
            v2_btn(format!("shop:buy5:{}", id.id), "🛒 Beli 5x", ButtonStyle::Primary, false),
            v2_btn("nav:menu", "🏠 Menu", ButtonStyle::Secondary, false),
        ]));
    } else {
        children.push(v2_action_row(vec![
            v2_btn("nav:balance", "💰 Cek Balance", ButtonStyle::Secondary, false),
            v2_btn("nav:menu", "🏠 Main Menu", ButtonStyle::Secondary, false),
        ]));
    }

    vec![v2_container(COLOR_PURPLE, children)]
}

// ============================================================================
// /inventory — Owned Gear, Boosters & Mystery Crates
// ============================================================================

pub fn render_inventory_v2(
    player: &Player,
    entries: &[InventoryEntry],
    notice: Option<&str>,
) -> Vec<Component> {
    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## 🎒 Inventory — {}", player.display_name),
                format!(
                    "🎣 Rod Aktif: **{}**  •  ⛏️ Pickaxe: **{}**  •  🏅 Badge: **{}**",
                    player.equipped_rod.as_deref().and_then(find_shop_item).map(|i| i.name).unwrap_or("Starter"),
                    player.equipped_pickaxe.as_deref().and_then(find_shop_item).map(|i| i.name).unwrap_or("Stone"),
                    player.equipped_badge.as_deref().and_then(find_shop_item).map(|i| i.name).unwrap_or("None"),
                ),
            ],
            v2_raw_btn("nav:shop", Some("Shop"), Some("🛒"), ButtonStyle::Primary, false),
        ),
        v2_divider(),
    ];

    if let Some(msg) = notice {
        children.push(v2_text(msg.to_string()));
        children.push(v2_divider());
    }

    if entries.is_empty() {
        children.push(v2_text(
            "Inventory kamu masih kosong! Klik tombol **Shop** di atas untuk membeli gear, booster, atau Mystery Crate.",
        ));
        children.push(v2_action_row(vec![
            v2_btn("nav:balance", "💰 Balance", ButtonStyle::Primary, false),
            v2_btn("nav:games", "🎮 21 Mini Games", ButtonStyle::Secondary, false),
            v2_btn("nav:menu", "🏠 Menu", ButtonStyle::Secondary, false),
        ]));
    } else {
        let mut lines = Vec::new();
        let mut opts = Vec::new();
        for e in entries {
            if let Some(item) = find_shop_item(&e.item_id) {
                lines.push(format!(
                    "{} **{}** × **{}** *({})* — {}",
                    item.emoji, item.name, e.quantity, item.kind.label(), item.description
                ));
                opts.push(v2_select_option(
                    format!("Equip / Pakai {} (×{})", item.name, e.quantity),
                    item.id,
                    Some(item.kind.label()),
                    Some(item.emoji),
                    false,
                ));
            }
        }
        children.push(v2_text(lines.join("\n")));
        if !opts.is_empty() {
            children.push(v2_action_row(vec![v2_select_text(
                "inv:use",
                "Pilih item untuk Equip / Aktifkan / Buka...",
                opts,
                false,
            )]));
        }
        children.push(v2_action_row(vec![
            v2_btn("nav:profile", "👤 Profile", ButtonStyle::Secondary, false),
            v2_btn("nav:menu", "🏠 Main Menu", ButtonStyle::Secondary, false),
        ]));
    }

    vec![v2_container(COLOR_CYAN, children)]
}

// ============================================================================
// /stats — Overall & Per-Game Breakdown
// ============================================================================

pub fn render_stats_v2(
    player: &Player,
    stats: &[GameStat],
    selected_game: Option<&str>,
) -> Vec<Component> {
    let detail_block = if let Some(gid) = selected_game {
        if let Some(st) = stats.iter().find(|s| s.game_id == gid) {
            let g_label = GameId::from_str(gid)
                .map(|g| format!("{} {}", g.emoji(), g.display_name()))
                .unwrap_or_else(|| gid.to_string());
            format!(
                "### {g_label}\n• Dimainkan: **{}** • Menang: **{}** • Kalah: **{}** • Seri: **{}**\n• Win Rate: **{:.1}%** • Best Score: **{}** • Streak Terbaik: **{}🔥**\n• Coins Won: **{}🪙** • XP Earned: **{}**",
                st.played,
                st.wins,
                st.losses,
                st.draws,
                st.win_rate(),
                format_coins(st.best_score),
                st.best_streak,
                format_coins(st.coins_won),
                format_coins(st.xp_earned),
            )
        } else {
            "Kamu belum memiliki riwayat permainan untuk game ini.".to_string()
        }
    } else if stats.is_empty() {
        "Belum ada riwayat pertandingan. Mainkan game di `/games` untuk mencatat statistikmu!".to_string()
    } else {
        stats
            .iter()
            .take(10)
            .map(|s| {
                let name = GameId::from_str(&s.game_id)
                    .map(|g| format!("{} {}", g.emoji(), g.display_name()))
                    .unwrap_or_else(|| s.game_id.clone());
                format!(
                    "• **{name}** — `{}` main | `{}` menang (`{:.0}%` WR) | Streak `{}`🔥",
                    s.played,
                    s.wins,
                    s.win_rate(),
                    s.best_streak
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    let game_opts: Vec<_> = std::iter::once(v2_select_option(
        "Ringkasan Top 10 Games",
        "all",
        None,
        Some("📊"),
        selected_game.is_none(),
    ))
    .chain(GameId::ALL.into_iter().map(|g| {
        v2_select_option(
            g.display_name(),
            g.as_str(),
            None,
            Some(g.emoji()),
            selected_game == Some(g.as_str()),
        )
    }))
    .collect();

    vec![v2_container(
        COLOR_BLUE,
        vec![
            v2_section_btn(
                vec![
                    format!("## 📊 Statistik Bermain — {}", player.display_name),
                    format!(
                        "Total Main: **{}** • Menang: **{}** • Kalah: **{}** • Win Rate: **{:.1}%** • Best Streak: **{}🔥**",
                        player.games_played,
                        player.total_wins,
                        player.total_losses,
                        player.win_rate(),
                        player.best_win_streak
                    ),
                ],
                v2_raw_btn("nav:profile", Some("Profile"), Some("👤"), ButtonStyle::Secondary, false),
            ),
            v2_divider(),
            v2_text(detail_block),
            v2_action_row(vec![v2_select_text(
                "stats:filter",
                "Lihat statistik game tertentu...",
                game_opts,
                false,
            )]),
        ],
    )]
}

// ============================================================================
// /achievements — Achievement Badges, Progress Bars & Claim All Rewards
// ============================================================================

pub fn render_achievements_v2(
    statuses: &[AchievementStatus],
    page: usize,
    notice: Option<&str>,
) -> Vec<Component> {
    const PER_PAGE: usize = 6;
    let total_pages = statuses.len().div_ceil(PER_PAGE).max(1);
    let page = page.min(total_pages - 1);
    let slice = &statuses[page * PER_PAGE..((page + 1) * PER_PAGE).min(statuses.len())];

    let unlocked_count = statuses.iter().filter(|s| s.unlocked).count();
    let claimable_count = statuses.iter().filter(|s| s.unlocked && !s.claimed).count();

    let lines: String = slice
        .iter()
        .map(|s| {
            let state_tag = if s.claimed {
                "✅ Diklaim"
            } else if s.unlocked {
                "🎁 SIAP KLAIM!"
            } else {
                "🔒 Terkunci"
            };
            let bar = mini_progress_bar(s.progress_current, s.progress_target, 8);
            format!(
                "{} **{}** `[{state_tag}]`\n└ {} • Hadiah: **{}🪙 + {} XP** • {bar}",
                s.badge,
                s.name,
                s.description,
                format_coins(s.reward_coins),
                s.reward_xp
            )
        })
        .collect::<Vec<_>>()
        .join("\n");

    let mut children = vec![
        v2_section_btn(
            vec![
                "## 🏅 Vexora Achievements & Badges".to_string(),
                format!(
                    "Terbuka: **{unlocked_count}/{}** • Hadiah Siap Klaim: **{claimable_count}** • Halaman **{}/{total_pages}**",
                    statuses.len(),
                    page + 1
                ),
            ],
            v2_raw_btn(
                "ach:claim",
                Some(&format!("Klaim Semua ({claimable_count})")),
                Some("🎁"),
                ButtonStyle::Success,
                claimable_count == 0,
            ),
        ),
        v2_divider(),
    ];

    if let Some(msg) = notice {
        children.push(v2_text(msg.to_string()));
        children.push(v2_divider());
    }

    children.push(v2_text(lines));
    children.push(v2_action_row(vec![
        v2_btn(
            format!("ach:page:{}:prev", page.saturating_sub(1)),
            "◀️ Prev",
            ButtonStyle::Secondary,
            page == 0,
        ),
        v2_btn(
            format!("ach:page:{}:next", (page + 1).min(total_pages - 1)),
            "Next ▶️",
            ButtonStyle::Secondary,
            page + 1 >= total_pages,
        ),
        v2_btn("nav:profile", "👤 Profile", ButtonStyle::Primary, false),
        v2_btn("nav:menu", "🏠 Menu", ButtonStyle::Secondary, false),
    ]));

    vec![v2_container(
        if claimable_count > 0 { COLOR_GOLD } else { COLOR_PURPLE },
        children,
    )]
}

// ============================================================================
// MULTIPLAYER HUB, LOBBIES, PRIVATE ROOMS, MATCHMAKING & CHALLENGES
// ============================================================================

pub fn render_multiplayer_hub_v2(notice: Option<&str>) -> Vec<Component> {
    let mp_games: Vec<GameId> = GameId::ALL
        .into_iter()
        .filter(|g| g.supports_multiplayer())
        .collect();

    let pub_opts: Vec<_> = mp_games
        .iter()
        .map(|g| v2_select_option(g.display_name(), g.as_str(), Some("Buat Public Lobby"), Some(g.emoji()), false))
        .collect();
    let priv_opts: Vec<_> = mp_games
        .iter()
        .map(|g| v2_select_option(g.display_name(), g.as_str(), Some("Buat Private Room Code"), Some("🔒"), false))
        .collect();
    let mm_opts: Vec<_> = mp_games
        .iter()
        .map(|g| v2_select_option(g.display_name(), g.as_str(), Some("Cari Lawan Otomatis"), Some("⚡"), false))
        .collect();

    let mut children = vec![
        v2_section_btn(
            vec![
                "## 🌐 Vexora Multiplayer & Arena".to_string(),
                "Buat **Game Lobby**, **Private Room**, **Quick Matchmaking**, atau **Join via Kode Room**!".to_string(),
            ],
            v2_raw_btn("mp:join_modal", Some("Join Room Code"), Some("🔑"), ButtonStyle::Primary, false),
        ),
        v2_divider(),
    ];

    if let Some(msg) = notice {
        children.push(v2_text(msg.to_string()));
        children.push(v2_divider());
    }

    children.push(v2_action_row(vec![v2_select_text(
        "mp:create_public",
        "🌐 Buat Public Game Lobby...",
        pub_opts,
        false,
    )]));
    children.push(v2_action_row(vec![v2_select_text(
        "mp:create_private",
        "🔒 Buat Private Room (Invite Only / Code)...",
        priv_opts,
        false,
    )]));
    children.push(v2_action_row(vec![v2_select_text(
        "mp:matchmake",
        "⚡ Quick Multiplayer Matchmaking...",
        mm_opts,
        false,
    )]));
    children.push(v2_action_row(vec![
        v2_btn("nav:games", "🎮 Solo Games", ButtonStyle::Secondary, false),
        v2_btn("nav:menu", "🏠 Main Menu", ButtonStyle::Secondary, false),
    ]));

    vec![v2_container(COLOR_PURPLE, children)]
}

pub fn render_lobby_v2(room: &LobbyRoom) -> Vec<Component> {
    let vis_badge = match room.visibility {
        LobbyVisibility::Public => "🌐 Public Lobby",
        LobbyVisibility::Private => "🔒 Private Room",
    };
    let player_list: String = room
        .players
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let crown = if i == 0 { "👑 " } else { "• " };
            format!("{crown}**{}** (<@{}>)", p.display_name, p.user_id)
        })
        .collect::<Vec<_>>()
        .join("\n");

    let closed = room.status != LobbyStatus::Waiting;
    let status_txt = match room.status {
        LobbyStatus::Waiting => "⏳ Menunggu pemain bergabung...",
        LobbyStatus::InGame => "🚀 Pertandingan telah dimulai!",
        LobbyStatus::Closed => "❌ Lobby ditutup.",
    };

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## {} {} — `{vis_badge}`", room.game.emoji(), room.game.display_name()),
                format!(
                    "🔑 **Kode Room:** `{}`  •  Taruhan: **{}🪙**\nPemain: **{}/{}**  •  👁️ Spectator: **{}**\n{status_txt}",
                    room.code,
                    format_coins(room.wager),
                    room.players.len(),
                    room.max_players,
                    room.spectators.len()
                ),
            ],
            v2_raw_btn(
                format!("lobby:{}:spec", room.code),
                Some("Spectate"),
                Some("👁️"),
                ButtonStyle::Secondary,
                closed,
            ),
        ),
        v2_divider(),
        v2_text(format!("**Daftar Pemain:**\n{player_list}")),
    ];

    if !closed {
        children.push(v2_action_row(vec![
            v2_btn(format!("lobby:{}:join", room.code), "✅ Gabung", ButtonStyle::Success, false),
            v2_btn(format!("lobby:{}:leave", room.code), "🚪 Keluar", ButtonStyle::Danger, false),
            v2_btn(format!("lobby:{}:start", room.code), "🚀 Mulai Game (Host)", ButtonStyle::Primary, false),
        ]));
        children.push(v2_action_row(vec![v2_select_user(
            format!("lobby:{}:invite", room.code),
            "📨 Undang teman ke Lobby / Private Room...",
            false,
        )]));
    }

    vec![v2_container(
        if room.status == LobbyStatus::InGame { COLOR_SUCCESS } else { COLOR_PURPLE },
        children,
    )]
}

pub fn render_challenge_v2(invite: &ChallengeInvite, status_msg: Option<&str>, resolved: bool) -> Vec<Component> {
    let mut children = vec![
        v2_text(format!("## ⚔️ Tantangan Duel — {} {}", invite.game.emoji(), invite.game.display_name())),
        v2_text(format!(
            "**{}** (<@{}>) menantang **{}** (<@{}>)!\n🪙 Taruhan: **{} Coins**\n{}",
            invite.challenger_name,
            invite.challenger_id,
            invite.target_name,
            invite.target_id,
            format_coins(invite.wager),
            status_msg.unwrap_or("Klik tombol di bawah untuk menerima atau menolak tantangan:")
        )),
    ];
    if !resolved {
        children.push(v2_action_row(vec![
            v2_btn(format!("chal:{}:accept", invite.challenge_id), "⚔️ Terima Tantangan", ButtonStyle::Success, false),
            v2_btn(format!("chal:{}:decline", invite.challenge_id), "❌ Tolak", ButtonStyle::Danger, false),
        ]));
    }
    vec![v2_container(COLOR_PURPLE, children)]
}
