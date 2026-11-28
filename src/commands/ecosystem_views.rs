use crate::cards::{CardAlbumStats, CardService, GachaPullItem};
use crate::guilds::{GuildMemberProfile, GuildRole};
use crate::models::{
    EventParticipant, Guild, GuildWar, MarketListing, MarketTransaction, Player, PrestigeHistory,
    Rarity, RpgCharacter, RpgClass, RpgEquipment, RpgInventoryItem, RpgZone, SeasonalEvent,
    Tournament, TournamentMatch, TournamentPlayer, UserBattlePass, UserCard, UserPet, UserQuest,
};
use crate::progression::{BattlePassService, events::EVENT_SHOP_ITEMS, quests::find_quest_def};
use crate::rpg::{RpgBattleSession, RpgComputedStats, RpgService};
use crate::tournaments::TournamentLeaderboardRow;
use crate::utils::formatting::{format_coins, format_duration, mini_progress_bar, xp_progress_bar};
use crate::utils::now_unix;
use crate::utils::theme::{
    COLOR_BLUE, COLOR_CYAN, COLOR_DANGER, COLOR_GOLD, COLOR_PURPLE, COLOR_SUCCESS, v2_action_row,
    v2_btn, v2_container, v2_divider, v2_raw_btn, v2_section_btn, v2_select_option,
    v2_select_text, v2_text,
};
use twilight_model::channel::message::component::{ButtonStyle, Component};

pub fn render_rpg_profile_v2(
    ch: &RpgCharacter,
    stats: &RpgComputedStats,
    notice: Option<&str>,
) -> Vec<Component> {
    let class = RpgClass::from_str(&ch.class_id).unwrap_or(RpgClass::Warrior);
    let req_exp = RpgService::exp_for_next_level(ch.level);
    let bar = xp_progress_bar(ch.exp, req_exp, 10);

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## {} {} — `{}` (Lv.{})", class.emoji(), ch.name, class.title(), ch.level),
                format!(
                    "{bar}\n❤️ HP: **{}** • 💧 MP: **{}** • ⚔️ Weapon PWR: **{}**\n💪 STR: **{}** • 🛡️ DEF: **{}** • 💨 AGI: **{}** • 🧠 INT: **{}**\n✨ Skill Points: **{}** • 🏰 Dungeons: **{}** • 🐉 Bosses: **{}**",
                    stats.max_hp, stats.max_mp, stats.weapon_power,
                    stats.strength, stats.defense, stats.agility, stats.intelligence,
                    ch.skill_points, ch.dungeons_cleared, ch.bosses_defeated
                ),
            ],
            v2_raw_btn("eco:rpg:adv:world", Some("Explore World"), Some("🗺️"), ButtonStyle::Success, false),
        ),
        v2_divider(),
    ];

    if let Some(msg) = notice {
        children.push(v2_text(msg.to_string()));
        children.push(v2_divider());
    }

    let zone_opts: Vec<_> = RpgZone::ALL
        .into_iter()
        .map(|z| {
            v2_select_option(
                z.title(),
                z.as_str(),
                Some(&format!("Min Level {}", z.min_level())),
                Some("🗺️"),
                false,
            )
        })
        .collect();

    children.push(v2_action_row(vec![v2_select_text(
        "eco:rpg:zone",
        "Pilih Zona Adventure / Dungeon untuk bertarung...",
        zone_opts,
        false,
    )]));
    children.push(v2_action_row(vec![
        v2_btn("eco:rpg:boss", "🐉 Boss Battle", ButtonStyle::Danger, false),
        v2_btn("eco:rpg:daily", "🌟 Daily Adventure", ButtonStyle::Primary, false),
        v2_btn("eco:rpg:equip_view", "🛡️ Equipment", ButtonStyle::Secondary, false),
        v2_btn("eco:rpg:skill_view", "⚡ Skill Tree", ButtonStyle::Secondary, false),
    ]));

    vec![v2_container(COLOR_PURPLE, children)]
}

pub fn render_rpg_battle_v2(b: &RpgBattleSession) -> Vec<Component> {
    let e_bar = mini_progress_bar(b.enemy_hp, b.enemy_max_hp, 10);
    let p_bar = mini_progress_bar(b.player_hp, b.player_max_hp, 10);
    let log_str = b
        .logs
        .iter()
        .rev()
        .take(4)
        .cloned()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join("\n");

    let mut children = vec![
        v2_text(format!(
            "## ⚔️ RPG Battle — {} `{}` (Turn {})",
            b.zone.title(),
            b.battle_id,
            b.turn
        )),
        v2_text(format!(
            "👹 **{}**\nHP: {e_bar}\n\n🧑 **Pemain**\nHP: {p_bar}  •  💧 MP: **{}/{}**",
            b.enemy_name, b.player_mp, b.player_max_mp
        )),
        v2_divider(),
        v2_text(log_str),
    ];

    if b.finished {
        if let Some(rw) = &b.reward_summary {
            children.push(v2_divider());
            children.push(v2_text(rw.clone()));
        }
        children.push(v2_action_row(vec![
            v2_btn("eco:rpg:adv:world", "🗺️ Adventure Lagi", ButtonStyle::Primary, false),
            v2_btn("eco:rpg:profile", "👤 RPG Profile", ButtonStyle::Secondary, false),
        ]));
    } else {
        children.push(v2_action_row(vec![
            v2_btn(format!("eco:rpgb:{}:attack", b.battle_id), "⚔️ Attack", ButtonStyle::Primary, false),
            v2_btn(format!("eco:rpgb:{}:skill", b.battle_id), "✨ Skill (20 MP)", ButtonStyle::Success, b.player_mp < 20),
            v2_btn(format!("eco:rpgb:{}:defend", b.battle_id), "🛡️ Defend", ButtonStyle::Secondary, false),
            v2_btn(format!("eco:rpgb:{}:potion", b.battle_id), "🧪 Potion", ButtonStyle::Secondary, false),
        ]));
    }

    let accent = if b.finished {
        if b.player_hp > 0 { COLOR_SUCCESS } else { COLOR_DANGER }
    } else {
        COLOR_PURPLE
    };
    vec![v2_container(accent, children)]
}

pub fn render_rpg_equipment_v2(
    ch: &RpgCharacter,
    equips: &[RpgEquipment],
    inv: &[RpgInventoryItem],
    notice: Option<&str>,
) -> Vec<Component> {
    let eq_lines = if equips.is_empty() {
        "Belum ada equipment.".to_string()
    } else {
        equips
            .iter()
            .take(10)
            .map(|e| {
                let tag = if e.equipped != 0 { "✅ EQUIPPED" } else { "📦 Tas" };
                let r = Rarity::from_str(&e.rarity);
                format!(
                    "`#{}` {} **{}** (+{}) `[{} • {}]` • PWR **{}** • {tag}",
                    e.id, r.emoji(), e.name, e.upgrade_level, e.slot, e.rarity, e.power
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let inv_line = if inv.is_empty() {
        "-".to_string()
    } else {
        inv.iter()
            .map(|i| format!("`{}` ×{}", i.item_key, i.quantity))
            .collect::<Vec<_>>()
            .join(" • ")
    };

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## 🛡️ RPG Equipment & Tas — {}", ch.name),
                format!("Item Consumable: {inv_line}"),
            ],
            v2_raw_btn("eco:rpg:profile", Some("RPG Profile"), Some("👤"), ButtonStyle::Secondary, false),
        ),
        v2_divider(),
    ];
    if let Some(msg) = notice {
        children.push(v2_text(msg.to_string()));
        children.push(v2_divider());
    }
    children.push(v2_text(eq_lines));

    if !equips.is_empty() {
        let equip_opts: Vec<_> = equips
            .iter()
            .take(25)
            .map(|e| {
                v2_select_option(
                    format!("Equip #{} {} (+{})", e.id, e.name, e.upgrade_level),
                    e.id.to_string(),
                    Some(&e.slot),
                    Some("⚔️"),
                    e.equipped != 0,
                )
            })
            .collect();
        let upg_opts: Vec<_> = equips
            .iter()
            .take(25)
            .map(|e| {
                v2_select_option(
                    format!("Upgrade #{} {} (+{})", e.id, e.name, e.upgrade_level),
                    e.id.to_string(),
                    Some(&format!("Biaya {}🪙", 150 + e.upgrade_level * 120)),
                    Some("🔨"),
                    false,
                )
            })
            .collect();
        children.push(v2_action_row(vec![v2_select_text(
            "eco:rpg:equip_sel",
            "Pilih equipment untuk dipasang (Equip)...",
            equip_opts,
            false,
        )]));
        children.push(v2_action_row(vec![v2_select_text(
            "eco:rpg:upg_sel",
            "Pilih equipment untuk di-Upgrade...",
            upg_opts,
            false,
        )]));
    }

    vec![v2_container(COLOR_BLUE, children)]
}

pub fn render_rpg_skills_v2(ch: &RpgCharacter, notice: Option<&str>) -> Vec<Component> {
    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## ⚡ Skill Points — {}", ch.name),
                format!(
                    "Sisa Skill Points: **{}**\n❤️ Max HP: {} • 💧 Max MP: {}\n💪 STR: {} • 🛡️ DEF: {} • 💨 AGI: {} • 🧠 INT: {}",
                    ch.skill_points, ch.max_hp, ch.max_mp, ch.strength, ch.defense, ch.agility, ch.intelligence
                ),
            ],
            v2_raw_btn("eco:rpg:profile", Some("Kembali"), Some("👤"), ButtonStyle::Secondary, false),
        ),
        v2_divider(),
    ];
    if let Some(m) = notice {
        children.push(v2_text(m.to_string()));
    }
    let disabled = ch.skill_points <= 0;
    children.push(v2_action_row(vec![
        v2_btn("eco:rpg:sp:hp", "+20 HP", ButtonStyle::Primary, disabled),
        v2_btn("eco:rpg:sp:str", "+3 STR", ButtonStyle::Primary, disabled),
        v2_btn("eco:rpg:sp:def", "+3 DEF", ButtonStyle::Primary, disabled),
        v2_btn("eco:rpg:sp:agi", "+3 AGI", ButtonStyle::Primary, disabled),
        v2_btn("eco:rpg:sp:int", "+3 INT", ButtonStyle::Primary, disabled),
    ]));
    vec![v2_container(COLOR_PURPLE, children)]
}

pub fn render_pet_profile_v2(
    active: Option<&UserPet>,
    pets: &[UserPet],
    notice: Option<&str>,
) -> Vec<Component> {
    let body = if let Some(p) = active {
        let r = Rarity::from_str(&p.rarity);
        format!(
            "{} **{}** `(ID #{})` • **{}** • Stage **{}/3**\nLevel **{}** (EXP {}/{})\n❤️ HP: **{}** • ⚔️ ATK: **{}** • 🛡️ DEF: **{}** • 💨 SPD: **{}**\n✨ Skill: **{}** • 🍖 Hunger: **{}%** • 😊 Happy: **{}%**",
            r.emoji(), p.nickname, p.id, p.rarity, p.evolution_stage, p.level, p.exp,
            crate::pets::PetService::exp_for_next_level(p.level),
            p.max_hp, p.attack, p.defense, p.speed, p.skill_name, p.hunger, p.happiness
        )
    } else {
        "Kamu belum memiliki Virtual Pet! Klik **🕸️ Catch Pet** di bawah untuk menangkap pet pertamamu (120🪙).".to_string()
    };

    let list_txt = if pets.is_empty() {
        String::new()
    } else {
        let rows: Vec<String> = pets
            .iter()
            .take(8)
            .map(|p| {
                let mark = if p.is_active != 0 { "⭐" } else { "•" };
                format!("{mark} `#{}` **{}** `[{}]` Lv.{} (Stage {})", p.id, p.nickname, p.rarity, p.level, p.evolution_stage)
            })
            .collect();
        format!("\n\n**Koleksi Pet ({}):**\n{}", pets.len(), rows.join("\n"))
    };

    let mut children = vec![
        v2_section_btn(
            vec![
                "## 🐾 VEXORA Virtual Pets".to_string(),
                format!("{body}{list_txt}"),
            ],
            v2_raw_btn("eco:pet:catch", Some("Catch Pet (120🪙)"), Some("🕸️"), ButtonStyle::Success, false),
        ),
        v2_divider(),
    ];
    if let Some(m) = notice {
        children.push(v2_text(m.to_string()));
        children.push(v2_divider());
    }
    let has_pet = active.is_some();
    children.push(v2_action_row(vec![
        v2_btn("eco:pet:feed", "🍖 Feed (40🪙)", ButtonStyle::Primary, !has_pet),
        v2_btn("eco:pet:train", "🏋️ Train", ButtonStyle::Primary, !has_pet),
        v2_btn("eco:pet:evolve", "✨ Evolve", ButtonStyle::Secondary, !has_pet),
        v2_btn("eco:pet:battle:pve", "⚔️ Pet Battle PvE", ButtonStyle::Success, !has_pet),
        v2_btn("eco:pet:battle:boss_raid", "🐉 Boss Raid", ButtonStyle::Danger, !has_pet),
    ]));
    if pets.len() > 1 {
        let opts: Vec<_> = pets
            .iter()
            .take(25)
            .map(|p| {
                v2_select_option(
                    format!("#{} {} (Lv.{})", p.id, p.nickname, p.level),
                    p.id.to_string(),
                    Some(&p.rarity),
                    Some("🐾"),
                    p.is_active != 0,
                )
            })
            .collect();
        children.push(v2_action_row(vec![v2_select_text(
            "eco:pet:active",
            "Ganti Active Pet...",
            opts,
            false,
        )]));
    }

    vec![v2_container(COLOR_PURPLE, children)]
}

pub fn render_cards_v2(
    cards: &[UserCard],
    album: &CardAlbumStats,
    pulls: Option<&[GachaPullItem]>,
    notice: Option<&str>,
) -> Vec<Component> {
    let banners = CardService::banners();
    let rates_info = banners
        .iter()
        .map(|b| format!("• **{}**: {} (`{}🪙` / `{}🪙 10x`)", b.name, b.rates_summary, b.single_cost, b.multi_cost))
        .collect::<Vec<_>>()
        .join("\n");

    let mut children = vec![
        v2_section_btn(
            vec![
                "## 🃏 VEXORA Card Album & Gacha".to_string(),
                format!(
                    "Album: **{}/{} ({:.1}%)** • Bonus Power: **+{}%**\n{rates_info}",
                    album.unique_owned, album.total_catalog, album.completion_pct, album.passive_power_bonus_pct
                ),
            ],
            v2_raw_btn("eco:card:battle", Some("Card Battle"), Some("⚔️"), ButtonStyle::Success, cards.is_empty()),
        ),
        v2_divider(),
    ];

    if let Some(m) = notice {
        children.push(v2_text(m.to_string()));
        children.push(v2_divider());
    }

    if let Some(pulled) = pulls {
        let p_lines: Vec<String> = pulled
            .iter()
            .map(|c| {
                let r = Rarity::from_str(&c.rarity);
                let new_tag = if c.is_new { "🆕" } else { "" };
                let pity_tag = if c.was_pity { " ⭐PITY" } else { "" };
                format!("{} **{}** `[{}]` — ATK {} / DEF {} {new_tag}{pity_tag}", r.emoji(), c.name, c.rarity, c.attack, c.defense)
            })
            .collect();
        children.push(v2_text(format!("**Hasil Pull:**\n{}", p_lines.join("\n"))));
    } else if cards.is_empty() {
        children.push(v2_text("Koleksi kartumu masih kosong! Lakukan **Gacha Pull** atau buka **Card Pack** di bawah."));
    } else {
        let list: Vec<String> = cards
            .iter()
            .take(10)
            .map(|c| {
                let r = Rarity::from_str(&c.rarity);
                format!(
                    "{} **{}** (`{}`) Lv.{} ×{} • ATK {} / DEF {} • *{}*",
                    r.emoji(), c.name, c.card_id, c.level, c.copies, c.attack, c.defense, c.ability
                )
            })
            .collect();
        children.push(v2_text(list.join("\n")));
    }

    children.push(v2_action_row(vec![
        v2_btn("eco:card:gacha:standard:1", "✨ Standard 1x (150🪙)", ButtonStyle::Primary, false),
        v2_btn("eco:card:gacha:standard:10", "🌟 Standard 10x (1350🪙)", ButtonStyle::Primary, false),
        v2_btn("eco:card:gacha:limited:1", "💠 Limited 1x (220🪙)", ButtonStyle::Success, false),
        v2_btn("eco:card:pack", "📦 Card Pack (400🪙)", ButtonStyle::Secondary, false),
    ]));

    vec![v2_container(COLOR_PURPLE, children)]
}

pub fn render_guild_v2(
    guild_opt: Option<&(Guild, crate::models::GuildMember)>,
    members: &[GuildMemberProfile],
    wars: &[GuildWar],
    notice: Option<&str>,
) -> Vec<Component> {
    let mut children = Vec::new();
    if let Some((g, mem)) = guild_opt {
        let role = GuildRole::from_str(&mem.role);
        let mem_lines: Vec<String> = members
            .iter()
            .take(8)
            .map(|m| {
                format!(
                    "• **{}** — {} (Kontribusi: {}🪙)",
                    m.display_name,
                    GuildRole::from_str(&m.role).label(),
                    format_coins(m.contribution)
                )
            })
            .collect();
        let ann = g.announcement.as_deref().unwrap_or("Belum ada pengumuman.");
        let war_line = wars
            .first()
            .map(|w| {
                format!(
                    "\n⚔️ **Guild War Terbaru (#{}):** Status `{}` • Skor {} vs {}",
                    w.id, w.status, w.challenger_score, w.defender_score
                )
            })
            .unwrap_or_default();

        children.push(v2_section_btn(
            vec![
                format!("## 🛡️ [{}] {} — Level {}", g.tag, g.name, g.level),
                format!(
                    "Peranmu: **{}** • Member: **{}/{}**\n🏦 Treasury: **{}🪙** • 🏆 War Score: **{}** ({}W-{}L)\n📢 *\"{ann}\"*{war_line}",
                    role.label(), members.len(), g.max_members, format_coins(g.treasury),
                    g.war_score, g.war_wins, g.war_losses
                ),
            ],
            v2_raw_btn("eco:guild:deposit_modal", Some("Donasi Treasury"), Some("🪙"), ButtonStyle::Success, false),
        ));
        children.push(v2_divider());
        if let Some(m) = notice {
            children.push(v2_text(m.to_string()));
            children.push(v2_divider());
        }
        children.push(v2_text(format!("**Anggota Teratas:**\n{}", mem_lines.join("\n"))));
        let mut row = vec![
            v2_btn("eco:guild:upgrade", "⬆️ Upgrade Guild", ButtonStyle::Primary, role < GuildRole::CoLeader),
            v2_btn("eco:guild:lb", "🏆 Guild Ranking", ButtonStyle::Secondary, false),
            v2_btn("eco:guild:leave", "🚪 Keluar Guild", ButtonStyle::Danger, false),
        ];
        if let Some(active_war) = wars.iter().find(|w| w.status == "active") {
            row.insert(
                0,
                v2_btn(
                    format!("eco:gw:strike:{}", active_war.id),
                    "⚔️ Serang Guild War!",
                    ButtonStyle::Danger,
                    false,
                ),
            );
        }
        if let Some(pending_war) = wars.iter().find(|w| w.status == "pending" && w.defender_guild_id == g.id) {
            row.insert(
                0,
                v2_btn(
                    format!("eco:gw:accept:{}", pending_war.id),
                    "✅ Terima Guild War!",
                    ButtonStyle::Success,
                    role < GuildRole::CoLeader,
                ),
            );
        }
        children.push(v2_action_row(row));
    } else {
        children.push(v2_text("## 🛡️ VEXORA Guild & Guild War"));
        if let Some(m) = notice {
            children.push(v2_text(m.to_string()));
        } else {
            children.push(v2_text("Kamu belum bergabung ke Guild. Gunakan `/guild create` (500🪙) atau `/guild join <nama/tag>` untuk bergabung!"));
        }
        children.push(v2_action_row(vec![v2_btn("eco:guild:lb", "🏆 Lihat Guild Leaderboard", ButtonStyle::Primary, false)]));
    }
    vec![v2_container(COLOR_PURPLE, children)]
}

pub fn render_tournament_v2(
    t: &Tournament,
    players: &[TournamentPlayer],
    matches: &[TournamentMatch],
    notice: Option<&str>,
) -> Vec<Component> {
    let p_list = if players.is_empty() {
        "Belum ada peserta.".to_string()
    } else {
        players
            .iter()
            .map(|p| format!("`#{}` <@{}> ({}W-{}L • {} pts)", p.seed, p.user_id, p.wins, p.losses, p.points))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let m_list = if matches.is_empty() {
        "Bracket akan dibuat otomatis saat turnamen dimulai.".to_string()
    } else {
        matches
            .iter()
            .take(8)
            .map(|m| {
                let p1 = m.player1_id.as_deref().map(|u| format!("<@{u}>")).unwrap_or_else(|| "TBD".into());
                let p2 = m.player2_id.as_deref().map(|u| format!("<@{u}>")).unwrap_or_else(|| "BYE".into());
                let w = m.winner_id.as_deref().map(|u| format!(" → 🏆 <@{u}>")).unwrap_or_default();
                format!("`M#{}` [R{}] {p1} vs {p2} `({})`{w}", m.id, m.round_num, m.status)
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## 🏆 Turnamen #{} — {}", t.id, t.name),
                format!(
                    "Game: `{}` • Format: `{}` • Status: **`{}`**\nPeserta: **{}/{}** • Entry: **{}🪙** • Prize Pool: **{}🪙**\nRules: *{}*",
                    t.game_id, t.format, t.status, players.len(), t.max_players,
                    format_coins(t.entry_fee), format_coins(t.reward_pool), t.rules
                ),
            ],
            v2_raw_btn(format!("eco:tour:join:{}", t.id), Some("Gabung"), Some("🎟️"), ButtonStyle::Success, t.status != "registration"),
        ),
        v2_divider(),
    ];
    if let Some(m) = notice {
        children.push(v2_text(m.to_string()));
        children.push(v2_divider());
    }
    children.push(v2_text(format!("**Peserta:**\n{p_list}\n\n**Bracket / Matches:**\n{m_list}")));
    children.push(v2_action_row(vec![
        v2_btn(format!("eco:tour:start:{}", t.id), "🚀 Mulai Turnamen (Creator)", ButtonStyle::Primary, t.status != "registration"),
        v2_btn(format!("eco:tour:leave:{}", t.id), "🚪 Keluar", ButtonStyle::Secondary, t.status != "registration"),
        v2_btn(format!("eco:tour:cancel:{}", t.id), "❌ Batalkan & Refund", ButtonStyle::Danger, t.status == "finished" || t.status == "cancelled"),
    ]));
    vec![v2_container(COLOR_GOLD, children)]
}

pub fn render_tournament_lb_v2(rows: &[TournamentLeaderboardRow]) -> Vec<Component> {
    let body = if rows.is_empty() {
        "Belum ada juara turnamen tercatat.".to_string()
    } else {
        rows.iter()
            .enumerate()
            .map(|(i, r)| format!("**#{} {}** — 🏆 {} Gelar ({}🪙)", i + 1, r.display_name, r.titles_won, format_coins(r.total_coins_won)))
            .collect::<Vec<_>>()
            .join("\n")
    };
    vec![v2_container(
        COLOR_GOLD,
        vec![
            v2_text("## 🏆 Tournament Hall of Fame"),
            v2_divider(),
            v2_text(body),
        ],
    )]
}

pub fn render_marketplace_v2(
    listings: &[MarketListing],
    history: &[MarketTransaction],
    player: &Player,
    notice: Option<&str>,
) -> Vec<Component> {
    let list_txt = if listings.is_empty() {
        "Marketplace sedang kosong! Gunakan `/market sell` untuk menjual item, pet, kartu, atau equipment.".to_string()
    } else {
        listings
            .iter()
            .take(10)
            .map(|l| {
                let r = Rarity::from_str(&l.rarity);
                format!(
                    "`#{}` {} **{}** `[{}]` — **{}🪙** (Penjual: <@{}>)",
                    l.id, r.emoji(), l.title, l.item_category, format_coins(l.price), l.seller_id
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    let hist_txt = if history.is_empty() {
        String::new()
    } else {
        let h: Vec<String> = history
            .iter()
            .take(3)
            .map(|t| format!("• `{}` terjual **{}🪙** (pajak {}🪙)", t.item_key, format_coins(t.price), format_coins(t.tax_paid)))
            .collect();
        format!("\n\n**Transaksi Terbaru:**\n{}", h.join("\n"))
    };

    let mut children = vec![
        v2_section_btn(
            vec![
                "## 🏪 VEXORA Player Marketplace".to_string(),
                format!("🪙 Saldo Wallet: **{} Coins** • Pajak Pasar: **5%** (Anti-Scam & Atomic)", format_coins(player.wallet)),
            ],
            v2_raw_btn("eco:mkt:refresh", Some("Refresh"), Some("🔄"), ButtonStyle::Secondary, false),
        ),
        v2_divider(),
    ];
    if let Some(m) = notice {
        children.push(v2_text(m.to_string()));
        children.push(v2_divider());
    }
    children.push(v2_text(format!("{list_txt}{hist_txt}")));

    if !listings.is_empty() {
        let buy_opts: Vec<_> = listings
            .iter()
            .take(25)
            .map(|l| {
                v2_select_option(
                    format!("Beli #{} {} ({}🪙)", l.id, l.title, format_coins(l.price)),
                    l.id.to_string(),
                    Some(&l.item_category),
                    Some("🛒"),
                    false,
                )
            })
            .collect();
        children.push(v2_action_row(vec![v2_select_text(
            "eco:mkt:buy_sel",
            "Pilih listing untuk langsung dibeli...",
            buy_opts,
            false,
        )]));
    }

    vec![v2_container(COLOR_CYAN, children)]
}

pub fn render_quests_v2(quests: &[UserQuest], filter: &str, notice: Option<&str>) -> Vec<Component> {
    let filtered: Vec<&UserQuest> = quests
        .iter()
        .filter(|q| filter == "all" || q.cadence == filter)
        .collect();
    let lines: Vec<String> = filtered
        .iter()
        .map(|q| {
            let def = find_quest_def(&q.quest_id);
            let title = def.map(|d| d.title).unwrap_or(&q.quest_id);
            let rw = def
                .map(|d| format!("{}🪙 + {} XP + {} BP", d.reward_coins, d.reward_xp, d.reward_bp_exp))
                .unwrap_or_default();
            let status = if q.claimed != 0 {
                "✅ Diklaim"
            } else if q.completed != 0 {
                "🎁 SIAP KLAIM"
            } else {
                "⏳ Progres"
            };
            let bar = mini_progress_bar(q.progress, q.target, 8);
            format!(
                "**[{}]** {} `[{status}]`\n└ {bar} • Hadiah: {rw}",
                q.cadence.to_ascii_uppercase(),
                title
            )
        })
        .collect();

    let claimable = quests.iter().filter(|q| q.completed != 0 && q.claimed == 0).count();
    let mut children = vec![
        v2_section_btn(
            vec![
                "## 📜 VEXORA Integrated Quests".to_string(),
                format!("Filter: **{filter}** • Hadiah Siap Klaim: **{claimable}**"),
            ],
            v2_raw_btn("eco:quest:claim", Some(&format!("Klaim Semua ({claimable})")), Some("🎁"), ButtonStyle::Success, claimable == 0),
        ),
        v2_divider(),
    ];
    if let Some(m) = notice {
        children.push(v2_text(m.to_string()));
        children.push(v2_divider());
    }
    children.push(v2_text(lines.join("\n")));
    children.push(v2_action_row(vec![
        v2_btn("eco:quest:filter:daily", "📅 Daily", ButtonStyle::Primary, filter == "daily"),
        v2_btn("eco:quest:filter:weekly", "📆 Weekly", ButtonStyle::Primary, filter == "weekly"),
        v2_btn("eco:quest:filter:all", "📋 Semua", ButtonStyle::Secondary, filter == "all"),
        v2_btn("eco:quest:reroll", "🔄 Reroll Daily", ButtonStyle::Secondary, false),
    ]));
    vec![v2_container(COLOR_BLUE, children)]
}

pub fn render_battlepass_v2(bp: &UserBattlePass, notice: Option<&str>) -> Vec<Component> {
    let bar = xp_progress_bar(bp.exp, BattlePassService::EXP_PER_TIER, 10);
    let prem_badge = if bp.is_premium != 0 { "👑 PREMIUM AKTIF" } else { "🆓 FREE TRACK" };
    let free_claimed: Vec<i64> = serde_json::from_str(&bp.claimed_free_tiers).unwrap_or_default();
    let prem_claimed: Vec<i64> = serde_json::from_str(&bp.claimed_premium_tiers).unwrap_or_default();

    let tier_preview: Vec<String> = BattlePassService::tiers()
        .into_iter()
        .filter(|t| t.tier <= (bp.level + 3).min(BattlePassService::MAX_TIER) && t.tier >= bp.level.saturating_sub(2).max(1))
        .map(|t| {
            let f_tag = if free_claimed.contains(&t.tier) { "✅" } else if t.tier <= bp.level { "🎁" } else { "🔒" };
            let p_tag = if prem_claimed.contains(&t.tier) { "✅" } else if bp.is_premium != 0 && t.tier <= bp.level { "🎁" } else { "🔒" };
            format!("`Tier {:02}` • Free {f_tag} {}🪙 | Prem {p_tag} {}", t.tier, t.free_coins, t.premium_reward_label)
        })
        .collect();

    let mut children = vec![
        v2_section_btn(
            vec![
                "## 🎫 Battle Pass — Season 1: Neon Awakening".to_string(),
                format!("Level **{}/{}** • `{prem_badge}`\n{bar}", bp.level, BattlePassService::MAX_TIER),
            ],
            v2_raw_btn("eco:bp:claim", Some("Klaim Semua Reward"), Some("🎁"), ButtonStyle::Success, false),
        ),
        v2_divider(),
    ];
    if let Some(m) = notice {
        children.push(v2_text(m.to_string()));
        children.push(v2_divider());
    }
    children.push(v2_text(tier_preview.join("\n")));
    children.push(v2_action_row(vec![
        v2_btn("eco:bp:unlock", "👑 Upgrade Premium (2,500🪙)", ButtonStyle::Primary, bp.is_premium != 0),
        v2_btn("eco:quest:filter:all", "📜 Lihat Quests", ButtonStyle::Secondary, false),
    ]));
    vec![v2_container(COLOR_PURPLE, children)]
}

pub fn render_event_v2(
    ev: Option<&SeasonalEvent>,
    part: Option<&EventParticipant>,
    lb: &[(String, i64, i64)],
    notice: Option<&str>,
) -> Vec<Component> {
    let Some(ev) = ev else {
        return vec![v2_container(
            COLOR_BLUE,
            vec![v2_text("## 🎉 Seasonal Events\nSaat ini belum ada event musiman yang aktif.")],
        )];
    };
    let rem = (ev.ends_at - now_unix()).max(0);
    let boss_bar = mini_progress_bar(ev.boss_hp, ev.boss_max_hp, 12);
    let my_tokens = part.map(|p| p.event_currency).unwrap_or(0);
    let my_pts = part.map(|p| p.event_points).unwrap_or(0);

    let lb_str = if lb.is_empty() {
        "Belum ada partisipan.".to_string()
    } else {
        lb.iter()
            .take(5)
            .enumerate()
            .map(|(i, (n, pts, dmg))| format!("**#{} {}** — {} pts ({} DMG)", i + 1, n, format_coins(*pts), format_coins(*dmg)))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let shop_opts: Vec<_> = EVENT_SHOP_ITEMS
        .iter()
        .map(|i| {
            v2_select_option(
                format!("{} ({} {})", i.name, i.cost, ev.currency_name),
                i.id,
                Some(i.description),
                Some("🎁"),
                false,
            )
        })
        .collect();

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## 🎉 {} `({})`", ev.name, ev.theme),
                format!(
                    "{}\n⏳ Berakhir dalam: **{}** • Saldo Tokenmu: **{} {}** (Skor: {})\n\n👹 **Event Boss — {}**\nHP: {boss_bar}",
                    ev.description, format_duration(rem), my_tokens, ev.currency_name, my_pts, ev.boss_name
                ),
            ],
            v2_raw_btn("eco:ev:boss", Some("Serang Event Boss"), Some("⚔️"), ButtonStyle::Danger, false),
        ),
        v2_divider(),
    ];
    if let Some(m) = notice {
        children.push(v2_text(m.to_string()));
        children.push(v2_divider());
    }
    children.push(v2_text(format!("**Top Event Contributors:**\n{lb_str}")));
    children.push(v2_action_row(vec![v2_select_text(
        "eco:ev:shop_sel",
        "Tukar Event Token di Event Shop...",
        shop_opts,
        false,
    )]));
    vec![v2_container(COLOR_GOLD, children)]
}

pub fn render_prestige_v2(
    player: &Player,
    history: &[PrestigeHistory],
    lb: &[Player],
    notice: Option<&str>,
) -> Vec<Component> {
    let badge = player.prestige_badge.as_deref().unwrap_or("🌱");
    let title = player.active_title.as_deref().unwrap_or("Challenger");
    let can_prestige = player.level >= crate::progression::PrestigeService::MIN_PRESTIGE_LEVEL;

    let lb_lines: Vec<String> = lb
        .iter()
        .take(5)
        .enumerate()
        .map(|(i, p)| {
            format!(
                "**#{} {}** — {} Prestige {} (Lv.{})",
                i + 1,
                p.display_name,
                p.prestige_badge.as_deref().unwrap_or("🌱"),
                p.prestige_level,
                p.level
            )
        })
        .collect();

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## {badge} VEXORA Prestige System — {}", player.display_name),
                format!(
                    "Prestige Level: **{}** • Title: **`{title}`**\nBonus Permanen: **+{}%** Coins & XP\nLevel Saat Ini: **{}** (Minimal Lv.{} untuk Prestige berikutnya)\n\n*Catatan: Prestige hanya me-reset Level ke 1 & XP ke 0; semua Item, Pet, Kartu, RPG & Riwayat tetap aman!*",
                    player.prestige_level,
                    player.prestige_bonus_pct,
                    player.level,
                    crate::progression::PrestigeService::MIN_PRESTIGE_LEVEL
                ),
            ],
            v2_raw_btn("eco:prestige:confirm", Some("Konfirmasi Prestige!"), Some("🔱"), ButtonStyle::Danger, !can_prestige),
        ),
        v2_divider(),
    ];
    if let Some(m) = notice {
        children.push(v2_text(m.to_string()));
        children.push(v2_divider());
    }
    children.push(v2_text(format!(
        "**Riwayat Prestige:** {} kali\n\n**Prestige Leaderboard:**\n{}",
        history.len(),
        lb_lines.join("\n")
    )));
    vec![v2_container(COLOR_PURPLE, children)]
}
