use crate::leveling::LevelingService;
use crate::models::{
    AchievementStatus, ChallengeInvite, GameCategory, GameId, GameStat, InventoryEntry,
    LeaderboardCategory, LeaderboardEntry, LobbyRoom, LobbyStatus, LobbyVisibility, Player,
    SHOP_ITEMS, achievement_description_lang, find_shop_item,
};
use crate::utils::formatting::{format_coins, mini_progress_bar, xp_progress_bar};
use crate::utils::{Lang, format_duration_lang, now_unix, tr};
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
pub const PAYPAL_PNG: &[u8] = include_bytes!("../../public/paypal.png");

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

pub fn support_paypal_attachment() -> Attachment {
    let mut att = Attachment::from_bytes("paypal.png".to_string(), PAYPAL_PNG.to_vec(), 2);
    att.description = Some("PayPal QR Code VEXORA — International USD Support".to_string());
    att
}

// ============================================================================
// /help — Modern Dark-Mode Embed + Interactive Topic Select Menu
// ============================================================================

pub fn render_help(topic: &str, lang: Lang) -> InteractionResponse {
    let (title, desc, color) = match (lang, topic) {
        (Lang::En, "games") => (
            "🎮 Vexora 21 Mini Games Guide",
            "**Strategy & Board:** Tic Tac Toe, Rock Paper Scissors, Minesweeper, Connect Four\n\
             **Word & Logic:** Wordle (Modal), Hangman, Quiz Battle, Trivia, Math Battle\n\
             **Casino & Wager:** Blackjack, Slot Machine, Coin Flip, Dice Roll\n\
             **Arcade & Gathering:** Memory Match, Number Guessing, Reaction Test, Fishing, Mining\n\
             **Party & Social:** Bingo, Werewolf, Mafia\n\n\
             Use `/games` or click the buttons below to play Solo or Multiplayer!",
            COLOR_PURPLE,
        ),
        (Lang::Id, "games") => (
            "🎮 Panduan 21 Mini Games Vexora",
            "**Strategy & Board:** Tic Tac Toe, Rock Paper Scissors, Minesweeper, Connect Four\n\
             **Word & Logic:** Wordle (Modal), Hangman, Quiz Battle, Trivia, Math Battle\n\
             **Casino & Wager:** Blackjack, Slot Machine, Coin Flip, Dice Roll\n\
             **Arcade & Gathering:** Memory Match, Number Guessing, Reaction Test, Fishing, Mining\n\
             **Party & Social:** Bingo, Werewolf, Mafia\n\n\
             Gunakan `/games` atau klik tombol di bawah untuk langsung bermain Solo atau Multiplayer!",
            COLOR_PURPLE,
        ),
        (Lang::En, "economy") => (
            "💰 Vexora Economy, Shop & Premium",
            "• `/balance` — View Wallet & Bank, **Deposit**, **Withdraw**, & **Transfer Coins**\n\
             • `/daily` — Claim daily bonus + **Daily Streak**\n\
             • `/shop` — Buy Fishing Rods, Pickaxes, XP/Luck Boosters, Bank Vaults, Crates, & Badges\n\
             • `/inventory` — Equip gear, activate boosters, or open Vexora Mystery Crates!\n\
             • `/vote` — Vote on **top.gg** to claim **1 hour of free Basic Premium**\n\
             • `/premium` — View/buy Premium tiers (Basic/Pro/Elite via QRIS)",
            COLOR_BLUE,
        ),
        (Lang::Id, "economy") => (
            "💰 Sistem Ekonomi, Toko & Premium",
            "• `/balance` — Lihat Wallet & Bank, lakukan **Deposit**, **Withdraw**, & **Transfer Coin**\n\
             • `/daily` — Klaim bonus harian + **Daily Streak**\n\
             • `/shop` — Beli Joran Pancing, Pickaxe, XP/Luck Booster, Bank Vault, Crate, & Badge\n\
             • `/inventory` — Equip gear, aktifkan booster, atau buka Vexora Mystery Crate!\n\
             • `/vote` — Vote di **top.gg** untuk klaim **Basic Premium 1 jam gratis**\n\
             • `/premium` — Lihat/beli paket Premium (Basic/Pro/Elite via QRIS)",
            COLOR_BLUE,
        ),
        (Lang::En, "leveling") => (
            "⚡ Leveling, Stats & Achievements",
            "• Play any game to earn **XP** and **Vexora Coins**.\n\
             • Leveling up grants automatic coin bonuses (`level × 120🪙`)!\n\
             • `/profile` — Full profile card with XP Progress Bar & Badges.\n\
             • `/stats` — Detailed per-game stats (Wins, Win Rate, Best Score, Streak).\n\
             • `/achievements` — 24 Achievements with claimable Coins & XP rewards.",
            COLOR_CYAN,
        ),
        (Lang::Id, "leveling") => (
            "⚡ Leveling, Stats & Achievements",
            "• Mainkan game apa saja untuk meraih **XP** dan **Vexora Coins**.\n\
             • Naik level memberikan bonus koin otomatis (`level × 120🪙`)!\n\
             • `/profile` — Kartu profil lengkap dengan XP Progress Bar & Badge.\n\
             • `/stats` — Statistik detail per game (Wins, Win Rate, Best Score, Streak).\n\
             • `/achievements` — 24 Achievement dengan hadiah Coins & XP yang bisa diklaim.",
            COLOR_CYAN,
        ),
        (Lang::En, "multiplayer") => (
            "🌐 Multiplayer, Lobby & Matchmaking",
            "• **Challenge Player:** `/games game:<pick> opponent:@friend wager:<coins>`\n\
             • **Public / Private Lobby:** Create a room via `/games` → **Lobby** or **Private Room** (gets Room Code `XXXXXX`)\n\
             • **Join by Code:** `/join code:<code>` to jump straight into a friend's room!\n\
             • **Invite Friend:** Invite friends directly inside the Lobby via the User dropdown\n\
             • **Matchmaking:** Click **⚡ Quick Match** to pair automatically with another player\n\
             • **Spectator Mode:** Click **👁️ Spectate** in a Lobby or active game board!",
            COLOR_PURPLE,
        ),
        (Lang::Id, "multiplayer") => (
            "🌐 Multiplayer, Lobby & Matchmaking",
            "• **Challenge Player:** `/games game:<pilih> opponent:@teman wager:<koin>`\n\
             • **Public / Private Lobby:** Buat room lewat `/games` → pilih **Lobby** atau **Private Room** (dapat Kode Room `XXXXXX`)\n\
             • **Gabung via Kode:** `/join code:<kode>` untuk langsung masuk ke room temanmu!\n\
             • **Invite Friend:** Undang teman langsung di dalam Lobby via dropdown User\n\
             • **Matchmaking:** Klik **⚡ Quick Match** untuk dipasangkan otomatis dengan pemain lain\n\
             • **Spectator Mode:** Klik **👁️ Spectate** di Lobby atau papan permainan aktif!",
            COLOR_PURPLE,
        ),
        (Lang::En, _) => (
            "⚡ Vexora Gaming OS — Help Center",
            "Welcome to **Vexora**, a modern **Dark Cyber** Discord gaming bot featuring **21 Mini Games**, **Economy**, **Leveling**, and **Multiplayer**!\n\n\
             **Slash Commands:**\n\
             `/menu` • `/games` • `/join` • `/profile` • `/leaderboard` • `/daily` • `/balance` • `/shop` • `/inventory` • `/stats` • `/achievements` • `/premium` • `/vote` • `/lang` • `/support` • `/help`\n\n\
             Select a topic from the dropdown below to view details for each system.",
            COLOR_BLUE,
        ),
        (Lang::Id, _) => (
            "⚡ Vexora Gaming OS — Pusat Bantuan",
            "Selamat datang di **Vexora**, bot gaming Discord modern bertema **Dark Cyber** dengan **21 Mini Games**, **Economy**, **Leveling**, dan **Multiplayer**!\n\n\
             **Daftar Slash Commands:**\n\
             `/menu` • `/games` • `/join` • `/profile` • `/leaderboard` • `/daily` • `/balance` • `/shop` • `/inventory` • `/stats` • `/achievements` • `/premium` • `/vote` • `/lang` • `/support` • `/help`\n\n\
             Pilih topik di menu dropdown di bawah untuk melihat detail setiap sistem.",
            COLOR_BLUE,
        ),
    };

    let (support_discord, _) = support_urls();
    let embed = vexora_embed(title, desc, color);
    let select = v2_action_row(vec![v2_select_text(
        "help:topic",
        tr(lang, "Choose a Vexora guide category...", "Pilih kategori panduan Vexora..."),
        vec![
            v2_select_option(
                tr(lang, "Overview & Commands", "Overview & Commands"),
                "overview",
                Some(tr(lang, "Summary of core features", "Ringkasan fitur utama")),
                Some("🏠"),
                topic == "overview",
            ),
            v2_select_option(
                "21 Mini Games",
                "games",
                Some(tr(lang, "Full list of games", "Daftar seluruh game")),
                Some("🎮"),
                topic == "games",
            ),
            v2_select_option(
                "Economy & Shop",
                "economy",
                Some(tr(lang, "Wallet, Bank, Shop, Inventory", "Wallet, Bank, Shop, Inventory")),
                Some("💰"),
                topic == "economy",
            ),
            v2_select_option(
                "Leveling & Badges",
                "leveling",
                Some(tr(lang, "XP, Profile, Achievements", "XP, Profile, Achievements")),
                Some("⚡"),
                topic == "leveling",
            ),
            v2_select_option(
                "Multiplayer & Lobby",
                "multiplayer",
                Some(tr(lang, "PvP, Private Room, Spectator", "PvP, Private Room, Spectator")),
                Some("🌐"),
                topic == "multiplayer",
            ),
        ],
        false,
    )]);
    let nav = v2_action_row(vec![
        v2_btn("nav:menu", "🏠 Main Hub", ButtonStyle::Primary, false),
        v2_btn("nav:games", "🎮 Game Launcher", ButtonStyle::Success, false),
        v2_btn("nav:lang", tr(lang, "🌐 Language", "🌐 Bahasa"), ButtonStyle::Secondary, false),
        v2_btn("nav:support", tr(lang, "💖 Donate & Support", "💖 Donasi & Support"), ButtonStyle::Secondary, false),
        v2_link_btn(&support_discord, "💬 Support Server", None),
    ]);

    embed_response(vec![embed], vec![select, nav], false)
}

// ============================================================================
// /menu — Vexora Main Interactive Hub (Components V2)
// ============================================================================

pub fn render_main_menu_v2(player: &Player, lang: Lang) -> Vec<Component> {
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
            v2_text(tr(
                lang,
                "Select a module below to access all Vexora features interactively:",
                "Pilih modul di bawah untuk mengakses seluruh fitur Vexora secara interaktif:",
            )),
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

/// Renders /lang interactive language switcher card.
pub fn render_lang_v2(current: Lang, just_updated: bool) -> Vec<Component> {
    let header = tr(
        current,
        "## 🌐 Language Settings — VEXORA",
        "## 🌐 Pengaturan Bahasa — VEXORA",
    );
    let body = match (current, just_updated) {
        (Lang::En, true) => format!(
            "✅ Language updated to **{}**!\nAll bot menus, buttons, cooldowns, and alerts will now use English.",
            current.label()
        ),
        (Lang::Id, true) => format!(
            "✅ Bahasa berhasil diubah ke **{}**!\nSeluruh menu, tombol, cooldown, dan notifikasi bot sekarang menggunakan Bahasa Indonesia.",
            current.label()
        ),
        (Lang::En, false) => format!(
            "Current language: **{}** *(Default)*\nChoose your preferred bot language below:",
            current.label()
        ),
        (Lang::Id, false) => format!(
            "Bahasa aktif saat ini: **{}**\nPilih bahasa bot yang ingin kamu gunakan di bawah:",
            current.label()
        ),
    };

    vec![v2_container(
        COLOR_CYAN,
        vec![
            v2_text(header),
            v2_divider(),
            v2_text(body),
            v2_action_row(vec![
                v2_btn(
                    "lang:set:en",
                    "🇺🇸 English",
                    if current == Lang::En { ButtonStyle::Primary } else { ButtonStyle::Secondary },
                    false,
                ),
                v2_btn(
                    "lang:set:id",
                    "🇮🇩 Bahasa Indonesia",
                    if current == Lang::Id { ButtonStyle::Primary } else { ButtonStyle::Secondary },
                    false,
                ),
                v2_btn("nav:menu", "🏠 Main Hub", ButtonStyle::Secondary, false),
            ]),
        ],
    )]
}

/// Renders /support Components V2 card with QRIS + PayPal QR images and Discord Support links.
pub fn render_support_v2(support_discord_url: &str, web_support_url: &str, lang: Lang) -> Vec<Component> {
    let (pp_url, pp_email) = crate::premium::paypal_info();
    let pp_extra = match (pp_url.as_deref(), pp_email.as_deref()) {
        (Some(u), Some(e)) => format!("\n• PayPal: `{e}` • {u}"),
        (Some(u), None) => format!("\n• PayPal.Me: {u}"),
        (None, Some(e)) => format!("\n• PayPal Email: `{e}`"),
        (None, None) => String::new(),
    };
    let mut row_btns = vec![
        v2_link_btn(support_discord_url, "💬 Join Support Discord", None),
        v2_link_btn(web_support_url, "🌐 Web Support & QR", None),
    ];
    if let Some(u) = pp_url {
        row_btns.push(v2_link_btn(u, "💳 PayPal.Me", None));
    }
    row_btns.push(v2_btn("nav:menu", "🏠 Main Hub", ButtonStyle::Secondary, false));

    vec![v2_container(
        COLOR_PURPLE,
        vec![
            v2_text(tr(
                lang,
                "## 💖 Donate & Support VEXORA",
                "## 💖 Donasi & Support VEXORA",
            )),
            v2_divider(),
            v2_text(match lang {
                Lang::En => format!(
                    "Support the development & server operations of **VEXORA** (Powered by **Nusa Studios**)!\n\n\
                     **🇮🇩 Donate via QRIS Indonesia (GoPay, OVO, DANA, ShopeePay, BCA, Mandiri, BRI):**\n\
                     • Merchant: **FAHPS** (`A01`) • NMID: `ID1026576996890`\n\n\
                     **💳 Donate via PayPal (International USD):**\n\
                     • Scan the **PayPal QR code** below directly from the PayPal app!{pp_extra}\n\n\
                     **💬 Support Server & Web:**\n\
                     • Discord Support: {support_discord_url}\n\
                     • Donate & QR Page: {web_support_url}"
                ),
                Lang::Id => format!(
                    "Dukung pengembangan & operasional server **VEXORA** (Powered by **Nusa Studios**)!\n\n\
                     **🇮🇩 Donasi via QRIS Indonesia (GoPay, OVO, DANA, ShopeePay, BCA, Mandiri, BRI):**\n\
                     • Merchant: **FAHPS** (`A01`) • NMID: `ID1026576996890`\n\n\
                     **💳 Donasi via PayPal (Internasional USD):**\n\
                     • Scan **PayPal QR code** di bawah langsung lewat aplikasi PayPal!{pp_extra}\n\n\
                     **💬 Support Server & Web:**\n\
                     • Discord Support: {support_discord_url}\n\
                     • Web Donasi & QR: {web_support_url}"
                ),
            }),
            v2_media_gallery(vec![
                (
                    "attachment://qris.png",
                    Some("QRIS Indonesia VEXORA — FAHPS (NMID: ID1026576996890)"),
                ),
                (
                    "attachment://paypal.png",
                    Some("PayPal QR Code VEXORA — International USD"),
                ),
            ]),
            v2_action_row(row_btns),
        ],
    )]
}

// ============================================================================
// /games — Interactive 21-Game Launcher + Multiplayer Controls
// ============================================================================

pub fn render_games_launcher_v2(filter: Option<GameCategory>, lang: Lang) -> Vec<Component> {
    let filtered: Vec<GameId> = GameId::ALL
        .into_iter()
        .filter(|g| filter.is_none_or(|c| g.category() == c))
        .collect();

    let mut preview_lines = Vec::new();
    for g in &filtered {
        let mp_tag = if g.supports_multiplayer() { "🌐 MP" } else { "👤 Solo" };
        preview_lines.push(format!("{} **{}** `{mp_tag}` — {}", g.emoji(), g.display_name(), g.description_lang(lang)));
    }
    let summary_text = preview_lines.into_iter().take(12).collect::<Vec<_>>().join("\n");

    let cat_opts: Vec<_> = std::iter::once(v2_select_option(
        tr(lang, "All Categories (21 Games)", "Semua Kategori (21 Games)"),
        "all",
        Some(tr(lang, "Show all 21 mini games", "Tampilkan seluruh 21 mini games")),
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
                    match lang {
                        Lang::En => format!("Showing **{}** games. Pick a game from the dropdown to start playing!", filtered.len()),
                        Lang::Id => format!("Menampilkan **{}** game. Pilih game dari dropdown untuk langsung bermain!", filtered.len()),
                    },
                ],
                v2_raw_btn("nav:menu", Some("Main Menu"), Some("🏠"), ButtonStyle::Secondary, false),
            ),
            v2_divider(),
            v2_text(summary_text),
            v2_action_row(vec![v2_select_text(
                "games:cat",
                tr(lang, "Filter game category...", "Filter kategori game..."),
                cat_opts,
                false,
            )]),
            v2_action_row(vec![v2_select_text(
                "games:launch",
                tr(lang, "Pick & Start a Solo Game...", "Pilih & Mulai Game Solo Sekarang..."),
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
    premium_badge: Option<&str>,
    lang: Lang,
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
        boosts.push(format!("⚡ 2x XP ({})", format_duration_lang(player.xp_boost_until - now, lang)));
    }
    if player.luck_boost_until > now {
        boosts.push(format!("🍀 +20% Luck ({})", format_duration_lang(player.luck_boost_until - now, lang)));
    }
    let boost_str = if boosts.is_empty() {
        tr(lang, "None", "Tidak ada").into()
    } else {
        boosts.join(" • ")
    };
    let badges_line = if unlocked_badges.is_empty() {
        tr(lang, "No badges unlocked yet", "Belum ada badge terbuka").to_string()
    } else {
        unlocked_badges.iter().take(10).cloned().collect::<Vec<_>>().join(" ")
    };

    let rank_txt = level_rank.map(|r| format!("#{r}")).unwrap_or_else(|| "-".into());

    let mut children = vec![
        v2_section_thumb(
            vec![
                {
                    let name_line = format!("## 👤 {} • `{badge_title}`", player.display_name);
                    match premium_badge {
                        Some(b) => format!("{name_line} {b}"),
                        None => name_line,
                    }
                },
                format!(
                    "🏅 **Level {}** (Rank {rank_txt})  •  Total XP: **{}**\n{xp_bar}",
                    player.level,
                    format_coins(player.total_xp)
                ),
            ],
            avatar,
        ),
        v2_divider(),
        v2_text(match lang {
            Lang::En => format!(
                "💰 **Economy**\n• Wallet: **{}🪙**  •  Bank: **{} / {}🪙**  •  Net Worth: **{}🪙**\n\n\
                 🎮 **Match Record**\n• Played: **{}** • Wins: **{}** • Losses: **{}** • Draws: **{}**\n• Win Rate: **{:.1}%** • Win Streak: **{}🔥** (Best: **{}**)\n\n\
                 🎒 **Gear & Boosters**\n• Rod: **{rod}** • Pickaxe: **{pick}**\n• Active Boosters: **{boost_str}**\n\n\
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
            ),
            Lang::Id => format!(
                "💰 **Ekonomi**\n• Wallet: **{}🪙**  •  Bank: **{} / {}🪙**  •  Net Worth: **{}🪙**\n\n\
                 🎮 **Rekor Pertandingan**\n• Total Main: **{}** • Menang: **{}** • Kalah: **{}** • Seri: **{}**\n• Win Rate: **{:.1}%** • Win Streak: **{}🔥** (Terbaik: **{}**)\n\n\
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
            ),
        }),
    ];

    if viewer_is_owner {
        children.push(v2_action_row(vec![
            v2_btn("nav:stats", tr(lang, "📊 Game Stats", "📊 Statistik Game"), ButtonStyle::Primary, false),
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
    lang: Lang,
) -> Vec<Component> {
    let start_rank = page * 10;
    let lines = if entries.is_empty() {
        tr(lang, "No registered players yet.", "Belum ada data pemain terdaftar.").to_string()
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
        .map(|r| match lang {
            Lang::En => format!("📍 Your rank in this category: **#{r}**"),
            Lang::Id => format!("📍 Peringkatmu di kategori ini: **#{r}**"),
        })
        .unwrap_or_else(|| tr(
            lang,
            "📍 Play a game to enter the leaderboard!",
            "📍 Mainkan game untuk masuk papan peringkat!",
        ).into());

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
                    format!(
                        "{} **{} / {}** • {rank_note}",
                        tr(lang, "Page", "Halaman"),
                        page + 1,
                        total_pages.max(1)
                    ),
                ],
                v2_raw_btn("nav:menu", Some("Menu"), Some("🏠"), ButtonStyle::Secondary, false),
            ),
            v2_divider(),
            v2_text(lines),
            v2_action_row(vec![v2_select_text(
                "lb:cat",
                tr(lang, "Change leaderboard category...", "Ganti kategori leaderboard..."),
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
    lang: Lang,
) -> Vec<Component> {
    let cd_status = |secs: i64| {
        if secs <= 0 {
            tr(lang, "✅ Ready to Claim!", "✅ Siap Klaim!").to_string()
        } else {
            format!("⏳ {}", format_duration_lang(secs, lang))
        }
    };
    let daily_cd_status = if daily_cd > 0 {
        format!("⏳ {} d", (daily_cd + 86_399) / 86_400)
    } else {
        cd_status(daily_cd)
    };

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## 💰 {} — {}", tr(lang, "Wallet & Bank", "Dompet & Bank"), player.display_name),
                format!(
                    "🪙 **Wallet:** {} Coins\n🏦 **Bank:** {} / {} Coins\n💎 **Total Net Worth:** {} Coins",
                    format_coins(player.wallet),
                    format_coins(player.bank),
                    format_coins(player.bank_capacity),
                    format_coins(player.net_worth())
                ),
            ],
            v2_raw_btn("nav:shop", Some(tr(lang, "Open Shop", "Buka Shop")), Some("🛒"), ButtonStyle::Primary, false),
        ),
        v2_divider(),
    ];

    if let Some(msg) = banner {
        children.push(v2_text(msg.to_string()));
        children.push(v2_divider());
    }

    children.push(v2_text(format!(
        "📅 **Daily Reward:** {} (🔥 Streak: {} {})\n🎁 **Weekly Reward:** {}\n💼 **Work Shift:** {}",
        daily_cd_status,
        player.daily_streak,
        tr(lang, "days", "hari"),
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
        v2_btn("econ:transfer_pick", tr(lang, "🤝 Transfer Coins", "🤝 Transfer Coin"), ButtonStyle::Secondary, false),
    ]));

    vec![v2_container(COLOR_BLUE, children)]
}

// ============================================================================
// /shop — Vexora Armory & Item Store
// ============================================================================

pub fn render_shop_v2(
    player: &Player,
    selected_item: Option<&str>,
    notice: Option<&str>,
    lang: Lang,
) -> Vec<Component> {
    let lines: String = SHOP_ITEMS
        .iter()
        .map(|item| {
            format!(
                "{} **{}** — `{}🪙` *({})*\n└ {}",
                item.emoji,
                item.name,
                format_coins(item.price),
                item.kind.label(),
                item.description_lang(lang)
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
                match lang {
                    Lang::En => format!(
                        "🪙 Wallet Balance: **{} Coins**\nSelect an item from the dropdown to purchase!",
                        format_coins(player.wallet)
                    ),
                    Lang::Id => format!(
                        "🪙 Saldo Wallet: **{} Coins**\nPilih item dari dropdown lalu klik Beli!",
                        format_coins(player.wallet)
                    ),
                },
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
        tr(lang, "Choose an item to buy (1x)...", "Pilih item untuk dibeli (1x)..."),
        item_opts,
        false,
    )]));
    if let Some(id) = selected_item.and_then(find_shop_item) {
        let buy_word = tr(lang, "Buy", "Beli");
        children.push(v2_action_row(vec![
            v2_btn(format!("shop:buy1:{}", id.id), format!("🛒 {buy_word} 1x {}", id.name), ButtonStyle::Success, false),
            v2_btn(format!("shop:buy5:{}", id.id), format!("🛒 {buy_word} 5x"), ButtonStyle::Primary, false),
            v2_btn("nav:menu", "🏠 Menu", ButtonStyle::Secondary, false),
        ]));
    } else {
        children.push(v2_action_row(vec![
            v2_btn("nav:balance", tr(lang, "💰 Check Balance", "💰 Cek Balance"), ButtonStyle::Secondary, false),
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
    lang: Lang,
) -> Vec<Component> {
    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## 🎒 Inventory — {}", player.display_name),
                format!(
                    "🎣 {}: **{}**  •  ⛏️ Pickaxe: **{}**  •  🏅 Badge: **{}**",
                    tr(lang, "Active Rod", "Rod Aktif"),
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
        children.push(v2_text(tr(
            lang,
            "Your inventory is empty! Click the **Shop** button above to buy gear, boosters, or Mystery Crates.",
            "Inventory kamu masih kosong! Klik tombol **Shop** di atas untuk membeli gear, booster, atau Mystery Crate.",
        )));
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
                    item.emoji, item.name, e.quantity, item.kind.label(), item.description_lang(lang)
                ));
                opts.push(v2_select_option(
                    format!("{} {} (×{})", tr(lang, "Equip / Use", "Equip / Pakai"), item.name, e.quantity),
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
                tr(lang, "Select item to Equip / Activate / Open...", "Pilih item untuk Equip / Aktifkan / Buka..."),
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
    lang: Lang,
) -> Vec<Component> {
    let detail_block = if let Some(gid) = selected_game {
        if let Some(st) = stats.iter().find(|s| s.game_id == gid) {
            let g_label = GameId::from_str(gid)
                .map(|g| format!("{} {}", g.emoji(), g.display_name()))
                .unwrap_or_else(|| gid.to_string());
            match lang {
                Lang::En => format!(
                    "### {g_label}\n• Played: **{}** • Wins: **{}** • Losses: **{}** • Draws: **{}**\n• Win Rate: **{:.1}%** • Best Score: **{}** • Best Streak: **{}🔥**\n• Coins Won: **{}🪙** • XP Earned: **{}**",
                    st.played,
                    st.wins,
                    st.losses,
                    st.draws,
                    st.win_rate(),
                    format_coins(st.best_score),
                    st.best_streak,
                    format_coins(st.coins_won),
                    format_coins(st.xp_earned),
                ),
                Lang::Id => format!(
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
                ),
            }
        } else {
            tr(
                lang,
                "You don't have any match history for this game yet.",
                "Kamu belum memiliki riwayat permainan untuk game ini.",
            )
            .to_string()
        }
    } else if stats.is_empty() {
        tr(
            lang,
            "No match history yet. Play a game in `/games` to start tracking your stats!",
            "Belum ada riwayat pertandingan. Mainkan game di `/games` untuk mencatat statistikmu!",
        )
        .to_string()
    } else {
        stats
            .iter()
            .take(10)
            .map(|s| {
                let name = GameId::from_str(&s.game_id)
                    .map(|g| format!("{} {}", g.emoji(), g.display_name()))
                    .unwrap_or_else(|| s.game_id.clone());
                format!(
                    "• **{name}** — `{}` {} | `{}` {} (`{:.0}%` WR) | Streak `{}`🔥",
                    s.played,
                    tr(lang, "played", "main"),
                    s.wins,
                    tr(lang, "wins", "menang"),
                    s.win_rate(),
                    s.best_streak
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    let game_opts: Vec<_> = std::iter::once(v2_select_option(
        tr(lang, "Top 10 Games Summary", "Ringkasan Top 10 Games"),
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
                    format!("## 📊 {} — {}", tr(lang, "Player Statistics", "Statistik Bermain"), player.display_name),
                    match lang {
                        Lang::En => format!(
                            "Played: **{}** • Wins: **{}** • Losses: **{}** • Win Rate: **{:.1}%** • Best Streak: **{}🔥**",
                            player.games_played,
                            player.total_wins,
                            player.total_losses,
                            player.win_rate(),
                            player.best_win_streak
                        ),
                        Lang::Id => format!(
                            "Total Main: **{}** • Menang: **{}** • Kalah: **{}** • Win Rate: **{:.1}%** • Best Streak: **{}🔥**",
                            player.games_played,
                            player.total_wins,
                            player.total_losses,
                            player.win_rate(),
                            player.best_win_streak
                        ),
                    },
                ],
                v2_raw_btn("nav:profile", Some("Profile"), Some("👤"), ButtonStyle::Secondary, false),
            ),
            v2_divider(),
            v2_text(detail_block),
            v2_action_row(vec![v2_select_text(
                "stats:filter",
                tr(lang, "View stats for a specific game...", "Lihat statistik game tertentu..."),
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
    lang: Lang,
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
                tr(lang, "✅ Claimed", "✅ Diklaim")
            } else if s.unlocked {
                tr(lang, "🎁 READY TO CLAIM!", "🎁 SIAP KLAIM!")
            } else {
                tr(lang, "🔒 Locked", "🔒 Terkunci")
            };
            let bar = mini_progress_bar(s.progress_current, s.progress_target, 8);
            let desc = achievement_description_lang(s.id, lang);
            format!(
                "{} **{}** `[{state_tag}]`\n└ {} • {}: **{}🪙 + {} XP** • {bar}",
                s.badge,
                s.name,
                if desc.is_empty() { s.description } else { desc },
                tr(lang, "Reward", "Hadiah"),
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
                match lang {
                    Lang::En => format!(
                        "Unlocked: **{unlocked_count}/{}** • Ready to Claim: **{claimable_count}** • Page **{}/{total_pages}**",
                        statuses.len(),
                        page + 1
                    ),
                    Lang::Id => format!(
                        "Terbuka: **{unlocked_count}/{}** • Hadiah Siap Klaim: **{claimable_count}** • Halaman **{}/{total_pages}**",
                        statuses.len(),
                        page + 1
                    ),
                },
            ],
            v2_raw_btn(
                "ach:claim",
                Some(&format!("{} ({claimable_count})", tr(lang, "Claim All", "Klaim Semua"))),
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

pub fn render_multiplayer_hub_v2(notice: Option<&str>, lang: Lang) -> Vec<Component> {
    let mp_games: Vec<GameId> = GameId::ALL
        .into_iter()
        .filter(|g| g.supports_multiplayer())
        .collect();

    let pub_opts: Vec<_> = mp_games
        .iter()
        .map(|g| v2_select_option(g.display_name(), g.as_str(), Some(tr(lang, "Create Public Lobby", "Buat Public Lobby")), Some(g.emoji()), false))
        .collect();
    let priv_opts: Vec<_> = mp_games
        .iter()
        .map(|g| v2_select_option(g.display_name(), g.as_str(), Some(tr(lang, "Create Private Room Code", "Buat Private Room Code")), Some("🔒"), false))
        .collect();
    let mm_opts: Vec<_> = mp_games
        .iter()
        .map(|g| v2_select_option(g.display_name(), g.as_str(), Some(tr(lang, "Auto-Match Opponent", "Cari Lawan Otomatis")), Some("⚡"), false))
        .collect();

    let mut children = vec![
        v2_section_btn(
            vec![
                "## 🌐 Vexora Multiplayer & Arena".to_string(),
                tr(
                    lang,
                    "Create a **Game Lobby**, **Private Room**, **Quick Matchmaking**, or **Join via Room Code** (`/join`)!",
                    "Buat **Game Lobby**, **Private Room**, **Quick Matchmaking**, atau **Join via Kode Room** (`/join`)!",
                ).to_string(),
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
        tr(lang, "🌐 Create Public Game Lobby...", "🌐 Buat Public Game Lobby..."),
        pub_opts,
        false,
    )]));
    children.push(v2_action_row(vec![v2_select_text(
        "mp:create_private",
        tr(lang, "🔒 Create Private Room (Invite Only / Code)...", "🔒 Buat Private Room (Invite Only / Code)..."),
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

pub fn render_lobby_v2(room: &LobbyRoom, lang: Lang) -> Vec<Component> {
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
        LobbyStatus::Waiting => tr(lang, "⏳ Waiting for players to join...", "⏳ Menunggu pemain bergabung..."),
        LobbyStatus::InGame => tr(lang, "🚀 Match has started!", "🚀 Pertandingan telah dimulai!"),
        LobbyStatus::Closed => tr(lang, "❌ Lobby closed.", "❌ Lobby ditutup."),
    };

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## {} {} — `{vis_badge}`", room.game.emoji(), room.game.display_name()),
                format!(
                    "🔑 **{}:** `{}` (`/join code:{}`)  •  {}: **{}🪙**\n{}: **{}/{}**  •  👁️ Spectator: **{}**\n{status_txt}",
                    tr(lang, "Room Code", "Kode Room"),
                    room.code,
                    room.code,
                    tr(lang, "Wager", "Taruhan"),
                    format_coins(room.wager),
                    tr(lang, "Players", "Pemain"),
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
        v2_text(format!("**{}:**\n{player_list}", tr(lang, "Player List", "Daftar Pemain"))),
    ];

    if !closed {
        children.push(v2_action_row(vec![
            v2_btn(format!("lobby:{}:join", room.code), tr(lang, "✅ Join", "✅ Gabung"), ButtonStyle::Success, false),
            v2_btn(format!("lobby:{}:leave", room.code), tr(lang, "🚪 Leave", "🚪 Keluar"), ButtonStyle::Danger, false),
            v2_btn(format!("lobby:{}:start", room.code), tr(lang, "🚀 Start Game (Host)", "🚀 Mulai Game (Host)"), ButtonStyle::Primary, false),
        ]));
        children.push(v2_action_row(vec![v2_select_user(
            format!("lobby:{}:invite", room.code),
            tr(lang, "📨 Invite friends to Lobby / Private Room...", "📨 Undang teman ke Lobby / Private Room..."),
            false,
        )]));
    }

    vec![v2_container(
        if room.status == LobbyStatus::InGame { COLOR_SUCCESS } else { COLOR_PURPLE },
        children,
    )]
}

pub fn render_challenge_v2(
    invite: &ChallengeInvite,
    status_msg: Option<&str>,
    resolved: bool,
    lang: Lang,
) -> Vec<Component> {
    let mut children = vec![
        v2_text(format!(
            "## ⚔️ {} — {} {}",
            tr(lang, "Duel Challenge", "Tantangan Duel"),
            invite.game.emoji(),
            invite.game.display_name()
        )),
        v2_text(match lang {
            Lang::En => format!(
                "**{}** (<@{}>) challenged **{}** (<@{}>)!\n🪙 Wager: **{} Coins**\n{}",
                invite.challenger_name,
                invite.challenger_id,
                invite.target_name,
                invite.target_id,
                format_coins(invite.wager),
                status_msg.unwrap_or("Click a button below to accept or decline the challenge:")
            ),
            Lang::Id => format!(
                "**{}** (<@{}>) menantang **{}** (<@{}>)!\n🪙 Taruhan: **{} Coins**\n{}",
                invite.challenger_name,
                invite.challenger_id,
                invite.target_name,
                invite.target_id,
                format_coins(invite.wager),
                status_msg.unwrap_or("Klik tombol di bawah untuk menerima atau menolak tantangan:")
            ),
        }),
    ];
    if !resolved {
        children.push(v2_action_row(vec![
            v2_btn(format!("chal:{}:accept", invite.challenge_id), tr(lang, "⚔️ Accept Challenge", "⚔️ Terima Tantangan"), ButtonStyle::Success, false),
            v2_btn(format!("chal:{}:decline", invite.challenge_id), tr(lang, "❌ Decline", "❌ Tolak"), ButtonStyle::Danger, false),
        ]));
    }
    vec![v2_container(COLOR_PURPLE, children)]
}
