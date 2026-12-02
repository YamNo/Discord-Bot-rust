use crate::cards::{CardAlbumStats, CardService, GachaPullItem};
use crate::guilds::{GuildMemberProfile, GuildRole};
use crate::models::{
    CardDuel, EventParticipant, Guild, GuildWar, MarketListing, MarketTransaction, Player, PrestigeHistory,
    Rarity, RpgCharacter, RpgClass, RpgEquipment, RpgInventoryItem, RpgZone, SeasonalEvent,
    Tournament, TournamentMatch, TournamentPlayer, UserBattlePass, UserCard, UserPet, UserQuest,
};
use crate::progression::{BattlePassService, events::EVENT_SHOP_ITEMS, quests::find_quest_def};
use crate::rpg::{RpgBattleSession, RpgComputedStats, RpgService};
use crate::tournaments::TournamentLeaderboardRow;
use crate::utils::formatting::{format_coins, mini_progress_bar, xp_progress_bar};
use crate::utils::{Lang, format_duration_lang, now_unix, tr};
use crate::utils::theme::{
    COLOR_BLUE, COLOR_CYAN, COLOR_DANGER, COLOR_GOLD, COLOR_PURPLE, COLOR_SUCCESS, v2_action_row,
    v2_btn, v2_container, v2_divider, v2_link_btn, v2_media_gallery, v2_raw_btn, v2_section_btn,
    v2_select_option, v2_select_text, v2_text,
};
use twilight_model::channel::message::component::{ButtonStyle, Component};

pub fn render_rpg_profile_v2(
    ch: &RpgCharacter,
    stats: &RpgComputedStats,
    notice: Option<&str>,
    lang: Lang,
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
        tr(
            lang,
            "Choose an Adventure / Dungeon zone to battle...",
            "Pilih Zona Adventure / Dungeon untuk bertarung...",
        ),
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

pub fn render_rpg_battle_v2(b: &RpgBattleSession, lang: Lang) -> Vec<Component> {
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
            "👹 **{}**\nHP: {e_bar}\n\n🧑 **{}**\nHP: {p_bar}  •  💧 MP: **{}/{}**",
            b.enemy_name,
            tr(lang, "Player", "Pemain"),
            b.player_mp,
            b.player_max_mp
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
            v2_btn("eco:rpg:adv:world", tr(lang, "🗺️ Adventure Again", "🗺️ Adventure Lagi"), ButtonStyle::Primary, false),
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
    lang: Lang,
) -> Vec<Component> {
    let eq_lines = if equips.is_empty() {
        tr(lang, "No equipment yet.", "Belum ada equipment.").to_string()
    } else {
        equips
            .iter()
            .take(10)
            .map(|e| {
                let tag = if e.equipped != 0 { "✅ EQUIPPED" } else { tr(lang, "📦 Bag", "📦 Tas") };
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
                format!("## 🛡️ {} — {}", tr(lang, "RPG Equipment & Bag", "RPG Equipment & Tas"), ch.name),
                format!("{}: {inv_line}", tr(lang, "Consumables", "Item Consumable")),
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
                    Some(&format!("{} {}🪙", tr(lang, "Cost", "Biaya"), 150 + e.upgrade_level * 120)),
                    Some("🔨"),
                    false,
                )
            })
            .collect();
        children.push(v2_action_row(vec![v2_select_text(
            "eco:rpg:equip_sel",
            tr(lang, "Select equipment to Equip...", "Pilih equipment untuk dipasang (Equip)..."),
            equip_opts,
            false,
        )]));
        children.push(v2_action_row(vec![v2_select_text(
            "eco:rpg:upg_sel",
            tr(lang, "Select equipment to Upgrade...", "Pilih equipment untuk di-Upgrade..."),
            upg_opts,
            false,
        )]));
    }

    vec![v2_container(COLOR_BLUE, children)]
}

pub fn render_rpg_skills_v2(ch: &RpgCharacter, notice: Option<&str>, lang: Lang) -> Vec<Component> {
    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## ⚡ Skill Points — {}", ch.name),
                format!(
                    "{}: **{}**\n❤️ Max HP: {} • 💧 Max MP: {}\n💪 STR: {} • 🛡️ DEF: {} • 💨 AGI: {} • 🧠 INT: {}",
                    tr(lang, "Available Skill Points", "Sisa Skill Points"),
                    ch.skill_points, ch.max_hp, ch.max_mp, ch.strength, ch.defense, ch.agility, ch.intelligence
                ),
            ],
            v2_raw_btn("eco:rpg:profile", Some(tr(lang, "Back", "Kembali")), Some("👤"), ButtonStyle::Secondary, false),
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
    lang: Lang,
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
        tr(
            lang,
            "You don't have a Virtual Pet yet! Click **🕸️ Catch Pet** below to catch your first pet (120🪙).",
            "Kamu belum memiliki Virtual Pet! Klik **🕸️ Catch Pet** di bawah untuk menangkap pet pertamamu (120🪙).",
        )
        .to_string()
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
        format!("\n\n**{} ({}):**\n{}", tr(lang, "Pet Collection", "Koleksi Pet"), pets.len(), rows.join("\n"))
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
            tr(lang, "Switch Active Pet...", "Ganti Active Pet..."),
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
    lang: Lang,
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
        children.push(v2_text(format!(
            "**{}:**\n{}",
            tr(lang, "Pull Results", "Hasil Pull"),
            p_lines.join("\n")
        )));
    } else if cards.is_empty() {
        children.push(v2_text(tr(
            lang,
            "Your card collection is empty! Do a **Gacha Pull** or open a **Card Pack** below.",
            "Koleksi kartumu masih kosong! Lakukan **Gacha Pull** atau buka **Card Pack** di bawah.",
        )));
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

pub fn render_card_duels_v2(
    duels: &[CardDuel],
    notice: Option<&str>,
    lang: Lang,
) -> Vec<Component> {
    let mut children = vec![
        v2_text("## ⚔️ Card PvP Duels"),
        v2_divider(),
    ];
    if let Some(m) = notice {
        children.push(v2_text(m.to_string()));
        children.push(v2_divider());
    }
    let pending: Vec<&CardDuel> = duels.iter().filter(|d| d.status == "pending").collect();
    let action_children: Vec<Component> = pending
        .iter()
        .take(3)
        .map(|d| {
            v2_action_row(vec![
                v2_btn(
                    format!("eco:cardduel:accept:{}", d.id),
                    format!("#{} Accept", d.id),
                    ButtonStyle::Success,
                    false,
                ),
                v2_btn(
                    format!("eco:cardduel:decline:{}", d.id),
                    format!("#{} Decline", d.id),
                    ButtonStyle::Danger,
                    false,
                ),
            ])
        })
        .collect();
    if action_children.is_empty() {
        children.push(v2_text(tr(
            lang,
            "No pending duels. Use `/card duel` to challenge another player.",
            "Tidak ada duel pending. Gunakan `/card duel` untuk menantang pemain lain.",
        )));
    } else {
        children.extend(action_children);
    }
    vec![v2_container(COLOR_PURPLE, children)]
}

pub fn render_guild_v2(
    guild_opt: Option<&(Guild, crate::models::GuildMember)>,
    members: &[GuildMemberProfile],
    wars: &[GuildWar],
    notice: Option<&str>,
    lang: Lang,
) -> Vec<Component> {
    let mut children = Vec::new();
    if let Some((g, mem)) = guild_opt {
        let role = GuildRole::from_str(&mem.role);
        let mem_lines: Vec<String> = members
            .iter()
            .take(8)
            .map(|m| {
                format!(
                    "• **{}** — {} ({}: {}🪙)",
                    m.display_name,
                    GuildRole::from_str(&m.role).label(),
                    tr(lang, "Contribution", "Kontribusi"),
                    format_coins(m.contribution)
                )
            })
            .collect();
        let ann = g.announcement.as_deref().unwrap_or(tr(lang, "No announcements yet.", "Belum ada pengumuman."));
        let war_line = wars
            .first()
            .map(|w| {
                format!(
                    "\n⚔️ **{} (#{}):** Status `{}` • {}: {} vs {}",
                    tr(lang, "Latest Guild War", "Guild War Terbaru"),
                    w.id, w.status,
                    tr(lang, "Score", "Skor"),
                    w.challenger_score, w.defender_score
                )
            })
            .unwrap_or_default();

        children.push(v2_section_btn(
            vec![
                format!("## 🛡️ [{}] {} — Level {}", g.tag, g.name, g.level),
                format!(
                    "{}: **{}** • {}: **{}/{}**\n🏦 Treasury: **{}🪙** • 🏆 War Score: **{}** ({}W-{}L)\n📢 *\"{ann}\"*{war_line}",
                    tr(lang, "Your Role", "Peranmu"),
                    role.label(),
                    tr(lang, "Members", "Member"),
                    members.len(), g.max_members, format_coins(g.treasury),
                    g.war_score, g.war_wins, g.war_losses
                ),
            ],
            v2_raw_btn("eco:guild:deposit_modal", Some(tr(lang, "Donate Treasury", "Donasi Treasury")), Some("🪙"), ButtonStyle::Success, false),
        ));
        children.push(v2_divider());
        if let Some(m) = notice {
            children.push(v2_text(m.to_string()));
            children.push(v2_divider());
        }
        children.push(v2_text(format!("**{}:**\n{}", tr(lang, "Top Members", "Anggota Teratas"), mem_lines.join("\n"))));
        let mut row = vec![
            v2_btn("eco:guild:upgrade", "⬆️ Upgrade Guild", ButtonStyle::Primary, role < GuildRole::CoLeader),
            v2_btn("eco:guild:lb", "🏆 Guild Ranking", ButtonStyle::Secondary, false),
            v2_btn("eco:guild:leave", tr(lang, "🚪 Leave Guild", "🚪 Keluar Guild"), ButtonStyle::Danger, false),
        ];
        if let Some(active_war) = wars.iter().find(|w| w.status == "active") {
            row.insert(
                0,
                v2_btn(
                    format!("eco:gw:strike:{}", active_war.id),
                    tr(lang, "⚔️ Strike Guild War!", "⚔️ Serang Guild War!"),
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
                    tr(lang, "✅ Accept Guild War!", "✅ Terima Guild War!"),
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
            children.push(v2_text(tr(
                lang,
                "You are not in a Guild yet. Use `/guild create` (500🪙) or `/guild join <name/tag>` to join!",
                "Kamu belum bergabung ke Guild. Gunakan `/guild create` (500🪙) atau `/guild join <nama/tag>` untuk bergabung!",
            )));
        }
        children.push(v2_action_row(vec![v2_btn("eco:guild:lb", tr(lang, "🏆 View Guild Leaderboard", "🏆 Lihat Guild Leaderboard"), ButtonStyle::Primary, false)]));
    }
    vec![v2_container(COLOR_PURPLE, children)]
}

pub fn render_tournament_v2(
    t: &Tournament,
    players: &[TournamentPlayer],
    matches: &[TournamentMatch],
    notice: Option<&str>,
    lang: Lang,
) -> Vec<Component> {
    let p_list = if players.is_empty() {
        tr(lang, "No participants yet.", "Belum ada peserta.").to_string()
    } else {
        players
            .iter()
            .map(|p| format!("`#{}` <@{}> ({}W-{}L • {} pts)", p.seed, p.user_id, p.wins, p.losses, p.points))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let m_list = if matches.is_empty() {
        tr(
            lang,
            "Brackets will be generated automatically when the tournament starts.",
            "Bracket akan dibuat otomatis saat turnamen dimulai.",
        ).to_string()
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
                format!("## 🏆 {} #{} — {}", tr(lang, "Tournament", "Turnamen"), t.id, t.name),
                format!(
                    "Game: `{}` • Format: `{}` • Status: **`{}`**\n{}: **{}/{}** • Entry: **{}🪙** • Prize Pool: **{}🪙**\nRules: *{}*",
                    t.game_id, t.format, t.status, tr(lang, "Players", "Peserta"),
                    players.len(), t.max_players,
                    format_coins(t.entry_fee), format_coins(t.reward_pool), t.rules
                ),
            ],
            v2_raw_btn(format!("eco:tour:join:{}", t.id), Some(tr(lang, "Join", "Gabung")), Some("🎟️"), ButtonStyle::Success, t.status != "registration"),
        ),
        v2_divider(),
    ];
    if let Some(m) = notice {
        children.push(v2_text(m.to_string()));
        children.push(v2_divider());
    }
    children.push(v2_text(format!("**{}:**\n{p_list}\n\n**Bracket / Matches:**\n{m_list}", tr(lang, "Participants", "Peserta"))));
    children.push(v2_action_row(vec![
        v2_btn(format!("eco:tour:start:{}", t.id), tr(lang, "🚀 Start Tournament (Creator)", "🚀 Mulai Turnamen (Creator)"), ButtonStyle::Primary, t.status != "registration"),
        v2_btn(format!("eco:tour:leave:{}", t.id), tr(lang, "🚪 Leave", "🚪 Keluar"), ButtonStyle::Secondary, t.status != "registration"),
        v2_btn(format!("eco:tour:cancel:{}", t.id), tr(lang, "❌ Cancel & Refund", "❌ Batalkan & Refund"), ButtonStyle::Danger, t.status == "finished" || t.status == "cancelled"),
    ]));
    vec![v2_container(COLOR_GOLD, children)]
}

pub fn render_tournament_lb_v2(rows: &[TournamentLeaderboardRow], lang: Lang) -> Vec<Component> {
    let body = if rows.is_empty() {
        tr(lang, "No tournament champions recorded yet.", "Belum ada juara turnamen tercatat.").to_string()
    } else {
        rows.iter()
            .enumerate()
            .map(|(i, r)| format!("**#{} {}** — 🏆 {} {} ({}🪙)", i + 1, r.display_name, r.titles_won, tr(lang, "Titles", "Gelar"), format_coins(r.total_coins_won)))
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
    lang: Lang,
) -> Vec<Component> {
    let list_txt = if listings.is_empty() {
        tr(
            lang,
            "The Marketplace is empty! Use `/market sell` to list items, pets, cards, or equipment.",
            "Marketplace sedang kosong! Gunakan `/market sell` untuk menjual item, pet, kartu, atau equipment.",
        ).to_string()
    } else {
        listings
            .iter()
            .take(10)
            .map(|l| {
                let r = Rarity::from_str(&l.rarity);
                format!(
                    "`#{}` {} **{}** `[{}]` — **{}🪙** ({}: <@{}>)",
                    l.id, r.emoji(), l.title, l.item_category, format_coins(l.price), tr(lang, "Seller", "Penjual"), l.seller_id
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
            .map(|t| format!("• `{}` {} **{}🪙** ({} {}🪙)", t.item_key, tr(lang, "sold for", "terjual"), format_coins(t.price), tr(lang, "tax", "pajak"), format_coins(t.tax_paid)))
            .collect();
        format!("\n\n**{}:**\n{}", tr(lang, "Recent Transactions", "Transaksi Terbaru"), h.join("\n"))
    };

    let mut children = vec![
        v2_section_btn(
            vec![
                "## 🏪 VEXORA Player Marketplace".to_string(),
                match lang {
                    Lang::En => format!("🪙 Wallet Balance: **{} Coins** • Market Tax: **5%** (Atomic & Anti-Scam)", format_coins(player.wallet)),
                    Lang::Id => format!("🪙 Saldo Wallet: **{} Coins** • Pajak Pasar: **5%** (Anti-Scam & Atomic)", format_coins(player.wallet)),
                },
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
        let buy_word = tr(lang, "Buy", "Beli");
        let buy_opts: Vec<_> = listings
            .iter()
            .take(25)
            .map(|l| {
                v2_select_option(
                    format!("{buy_word} #{} {} ({}🪙)", l.id, l.title, format_coins(l.price)),
                    l.id.to_string(),
                    Some(&l.item_category),
                    Some("🛒"),
                    false,
                )
            })
            .collect();
        children.push(v2_action_row(vec![v2_select_text(
            "eco:mkt:buy_sel",
            tr(lang, "Select a listing to buy instantly...", "Pilih listing untuk langsung dibeli..."),
            buy_opts,
            false,
        )]));
    }

    vec![v2_container(COLOR_CYAN, children)]
}

pub fn render_quests_v2(quests: &[UserQuest], filter: &str, notice: Option<&str>, lang: Lang) -> Vec<Component> {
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
                tr(lang, "✅ Claimed", "✅ Diklaim")
            } else if q.completed != 0 {
                tr(lang, "🎁 READY TO CLAIM", "🎁 SIAP KLAIM")
            } else {
                tr(lang, "⏳ In Progress", "⏳ Progres")
            };
            let bar = mini_progress_bar(q.progress, q.target, 8);
            format!(
                "**[{}]** {} `[{status}]`\n└ {bar} • {}: {rw}",
                q.cadence.to_ascii_uppercase(),
                title,
                tr(lang, "Reward", "Hadiah")
            )
        })
        .collect();

    let claimable = quests.iter().filter(|q| q.completed != 0 && q.claimed == 0).count();
    let mut children = vec![
        v2_section_btn(
            vec![
                "## 📜 VEXORA Integrated Quests".to_string(),
                format!("Filter: **{filter}** • {}: **{claimable}**", tr(lang, "Ready to Claim", "Hadiah Siap Klaim")),
            ],
            v2_raw_btn("eco:quest:claim", Some(&format!("{} ({claimable})", tr(lang, "Claim All", "Klaim Semua"))), Some("🎁"), ButtonStyle::Success, claimable == 0),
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
        v2_btn("eco:quest:filter:all", tr(lang, "📋 All", "📋 Semua"), ButtonStyle::Secondary, filter == "all"),
        v2_btn("eco:quest:reroll", "🔄 Reroll Daily", ButtonStyle::Secondary, false),
    ]));
    vec![v2_container(COLOR_BLUE, children)]
}

pub fn render_battlepass_v2(bp: &UserBattlePass, notice: Option<&str>, lang: Lang) -> Vec<Component> {
    let bar = xp_progress_bar(bp.exp, BattlePassService::EXP_PER_TIER, 10);
    let prem_badge = if bp.is_premium != 0 {
        tr(lang, "👑 PREMIUM ACTIVE", "👑 PREMIUM AKTIF")
    } else {
        "🆓 FREE TRACK"
    };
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
            v2_raw_btn("eco:bp:claim", Some(tr(lang, "Claim All Rewards", "Klaim Semua Reward")), Some("🎁"), ButtonStyle::Success, false),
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
        v2_btn("eco:quest:filter:all", tr(lang, "📜 View Quests", "📜 Lihat Quests"), ButtonStyle::Secondary, false),
    ]));
    vec![v2_container(COLOR_PURPLE, children)]
}

pub fn render_event_v2(
    ev: Option<&SeasonalEvent>,
    part: Option<&EventParticipant>,
    lb: &[(String, i64, i64)],
    notice: Option<&str>,
    lang: Lang,
) -> Vec<Component> {
    let Some(ev) = ev else {
        return vec![v2_container(
            COLOR_BLUE,
            vec![v2_text(tr(
                lang,
                "## 🎉 Seasonal Events\nThere are currently no active seasonal events.",
                "## 🎉 Seasonal Events\nSaat ini belum ada event musiman yang aktif.",
            ))],
        )];
    };
    let rem = (ev.ends_at - now_unix()).max(0);
    let boss_bar = mini_progress_bar(ev.boss_hp, ev.boss_max_hp, 12);
    let my_tokens = part.map(|p| p.event_currency).unwrap_or(0);
    let my_pts = part.map(|p| p.event_points).unwrap_or(0);

    let lb_str = if lb.is_empty() {
        tr(lang, "No participants yet.", "Belum ada partisipan.").to_string()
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
                match lang {
                    Lang::En => format!(
                        "{}\n⏳ Ends in: **{}** • Your Tokens: **{} {}** (Score: {})\n\n👹 **Event Boss — {}**\nHP: {boss_bar}",
                        ev.description, format_duration_lang(rem, lang), my_tokens, ev.currency_name, my_pts, ev.boss_name
                    ),
                    Lang::Id => format!(
                        "{}\n⏳ Berakhir dalam: **{}** • Saldo Tokenmu: **{} {}** (Skor: {})\n\n👹 **Event Boss — {}**\nHP: {boss_bar}",
                        ev.description, format_duration_lang(rem, lang), my_tokens, ev.currency_name, my_pts, ev.boss_name
                    ),
                },
            ],
            v2_raw_btn("eco:ev:boss", Some(tr(lang, "Attack Event Boss", "Serang Event Boss")), Some("⚔️"), ButtonStyle::Danger, false),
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
        tr(lang, "Redeem Event Tokens in Event Shop...", "Tukar Event Token di Event Shop..."),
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
    lang: Lang,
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
                match lang {
                    Lang::En => format!(
                        "Prestige Level: **{}** • Title: **`{title}`**\nPermanent Bonus: **+{}%** Coins & XP\nCurrent Level: **{}** (Minimum Lv.{} for next Prestige)\n\n*Note: Prestige only resets Level to 1 & XP to 0; all Items, Pets, Cards, RPG & History stay safe!*",
                        player.prestige_level,
                        player.prestige_bonus_pct,
                        player.level,
                        crate::progression::PrestigeService::MIN_PRESTIGE_LEVEL
                    ),
                    Lang::Id => format!(
                        "Prestige Level: **{}** • Title: **`{title}`**\nBonus Permanen: **+{}%** Coins & XP\nLevel Saat Ini: **{}** (Minimal Lv.{} untuk Prestige berikutnya)\n\n*Catatan: Prestige hanya me-reset Level ke 1 & XP ke 0; semua Item, Pet, Kartu, RPG & Riwayat tetap aman!*",
                        player.prestige_level,
                        player.prestige_bonus_pct,
                        player.level,
                        crate::progression::PrestigeService::MIN_PRESTIGE_LEVEL
                    ),
                },
            ],
            v2_raw_btn("eco:prestige:confirm", Some(tr(lang, "Confirm Prestige!", "Konfirmasi Prestige!")), Some("🔱"), ButtonStyle::Danger, !can_prestige),
        ),
        v2_divider(),
    ];
    if let Some(m) = notice {
        children.push(v2_text(m.to_string()));
        children.push(v2_divider());
    }
    children.push(v2_text(format!(
        "**{}:** {} {}\n\n**Prestige Leaderboard:**\n{}",
        tr(lang, "Prestige History", "Riwayat Prestige"),
        history.len(),
        tr(lang, "time(s)", "kali"),
        lb_lines.join("\n")
    )));
    vec![v2_container(COLOR_PURPLE, children)]
}

pub fn topgg_vote_url() -> String {
    let bot_id = std::env::var("TOPGG_BOT_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "1576247127825326092".to_string());
    format!("https://top.gg/bot/{}/vote", bot_id.trim())
}

pub fn render_vote_v2(
    active: Option<&crate::premium::PremiumTierDef>,
    notice: Option<&str>,
    lang: Lang,
) -> Vec<Component> {
    let status = match active {
        Some(t) => format!(
            "{} **{}** — {}",
            t.badge,
            t.name,
            tr(lang, "premium active now", "premium aktif sekarang")
        ),
        None => tr(lang, "No active premium right now.", "Belum ada premium aktif saat ini.").to_string(),
    };
    let mut children = vec![
        v2_text(format!(
            "## 🗳️ {} VEXORA\n{}\n\n{}",
            tr(lang, "Vote for", "Vote untuk"),
            status,
            match lang {
                Lang::En => "**🎁 Reward:** **1 hour of ⭐ Basic Premium** (counted once per 12h)\n• `+10% XP & Coins` from mini-games\n• `+500 bonus Coins` on `/daily`\n• Exclusive ⭐ Premium badge\n\n**How to claim:**\n1. Click **Open top.gg Vote Page** below and vote for VEXORA.\n2. Return here and click **✅ Check My Vote** to activate Basic Premium!",
                Lang::Id => "**🎁 Hadiah:** **⭐ Basic Premium 1 jam** (maksimal klaim 1x per 12 jam)\n• `+10% XP & Coins` dari mini-game\n• `+500 bonus Coins` di `/daily`\n• Badge eksklusif ⭐ Premium\n\n**Cara klaim:**\n1. Klik **Buka Halaman Vote top.gg** di bawah lalu vote bot VEXORA.\n2. Kembali ke sini dan klik **✅ Cek Vote Saya** untuk mengaktifkan Basic Premium!",
            }
        )),
        v2_divider(),
    ];
    if let Some(n) = notice {
        children.push(v2_text(n.to_string()));
        children.push(v2_divider());
    }
    children.push(v2_action_row(vec![
        v2_link_btn(topgg_vote_url(), tr(lang, "Open top.gg Vote Page", "Buka Halaman Vote top.gg"), Some("🗳️")),
        v2_btn(
            "eco:vote:check",
            tr(lang, "✅ Check My Vote", "✅ Cek Vote Saya"),
            ButtonStyle::Success,
            false,
        ),
    ]));
    vec![v2_container(COLOR_GOLD, children)]
}

pub fn render_premium_tiers_v2(
    active: Option<&crate::premium::PremiumTierDef>,
    lang: Lang,
) -> Vec<Component> {
    let active_line = match active {
        Some(t) => format!(
            "{} **{}** — {}",
            t.badge,
            t.name,
            tr(lang, "active now", "aktif sekarang")
        ),
        None => tr(lang, "No active premium rank.", "Belum ada rank premium aktif.").to_string(),
    };
    let mut children = vec![
        v2_text(format!("## 👑 VEXORA Premium Membership\n{active_line}")),
        v2_divider(),
    ];
    for t in crate::premium::PremiumService::tiers() {
        let perks = t
            .perks
            .iter()
            .map(|p| format!("• {p}"))
            .collect::<Vec<_>>()
            .join("\n");
        let dur_label = if t.is_permanent {
            tr(lang, "Permanent", "Permanent").to_string()
        } else {
            format!("30 {}", tr(lang, "days", "hari"))
        };
        children.push(v2_text(format!(
            "{} **{}** — **${:.2}** (PayPal) | 🇮🇩 QRIS **Rp {}** _(Rp {} + admin/pajak Rp {})_ / **{}** • `{}`\n{}",
            t.badge,
            t.name,
            t.price_usd_cents as f64 / 100.0,
            format_coins(t.total_idr),
            format_coins(t.price_idr),
            format_coins(t.admin_fee_idr),
            dur_label,
            t.tier,
            perks
        )));
    }
    children.push(v2_divider());
    let ch_id = crate::premium::proof_channel_id();
    children.push(v2_text(match lang {
        Lang::En => format!(
            "Pay via **QRIS Indonesia** or **PayPal** using `/premium buy` or the web dashboard **Premium** tab, upload your transfer screenshot to send straight to <#{ch_id}> — or vote on **top.gg** for 1 hour of free Basic!"
        ),
        Lang::Id => format!(
            "Beli via **QRIS Indonesia** atau **PayPal** lewat `/premium buy` atau tab **Premium** di web dashboard, upload bukti transfer langsung terkirim ke <#{ch_id}> — atau vote di **top.gg** untuk 1 jam Basic gratis!"
        ),
    }));
    children.push(v2_action_row(vec![
        v2_link_btn(topgg_vote_url(), tr(lang, "🗳️ Vote on top.gg", "🗳️ Vote di top.gg"), None),
    ]));
    vec![v2_container(COLOR_GOLD, children)]
}

/// Renders the QRIS / PayPal invoice + payment instructions directing the user to the proof channel.
pub fn render_premium_buy_v2(
    purchase: &crate::premium::PremiumPurchase,
    tier_label: &str,
    proof_channel_url: &str,
    lang: Lang,
) -> Vec<Component> {
    let ch_id = crate::premium::proof_channel_id();
    let price = purchase.amount_usd_cents as f64 / 100.0;
    let tier_def = crate::premium::PremiumService::find_tier(&purchase.tier);
    let base_idr = tier_def
        .as_ref()
        .map(|t| format_coins(t.price_idr))
        .unwrap_or_else(|| format_coins((purchase.amount_usd_cents / 100) * 16_000));
    let fee_idr = tier_def
        .as_ref()
        .map(|t| format_coins(t.admin_fee_idr))
        .unwrap_or_else(|| "0".to_string());
    let total_idr = tier_def
        .as_ref()
        .map(|t| format_coins(t.total_idr))
        .unwrap_or_else(|| base_idr.clone());
    let is_perm = tier_def.as_ref().is_some_and(|t| t.is_permanent);
    let dur_en = if is_perm { "Permanent" } else { "30 days" };
    let dur_id = if is_perm { "Permanent" } else { "30 hari" };
    let is_paypal = purchase.payment_method.eq_ignore_ascii_case("paypal");
    let (pp_url, pp_email) = crate::premium::paypal_info();

    let (body, att_url, att_desc) = if is_paypal {
        let extra = match (pp_url.as_deref(), pp_email.as_deref()) {
            (Some(u), Some(e)) => format!("\n• **PayPal:** `{e}` • {u}"),
            (Some(u), None) => format!("\n• **PayPal.Me:** {u}"),
            (None, Some(e)) => format!("\n• **PayPal Email:** `{e}`"),
            (None, None) => String::new(),
        };
        let b = match lang {
            Lang::En => format!(
                "## 💳 PayPal Invoice #{} — {}\n\
                 • **Amount:** **${price:.2}** / **{dur_en}** (no IDR fee){extra}\n\n\
                 **Next step:**\n\
                 1. Scan the **PayPal QR code** below to pay **${price:.2}**.\n\
                 2. Send your receipt screenshot in <#{ch_id}> (include invoice **#{}**) or upload it in the Web Dashboard.\n\
                 3. An admin will approve and activate Server Premium immediately!",
                purchase.id, tier_label, purchase.id
            ),
            Lang::Id => format!(
                "## 💳 Invoice PayPal #{} — {}\n\
                 • **Total:** **${price:.2}** / **{dur_id}** (tanpa biaya admin Rp){extra}\n\n\
                 **Langkah selanjutnya:**\n\
                 1. Scan **PayPal QR code** di bawah sebesar **${price:.2}**.\n\
                 2. Kirim screenshot bukti transfer ke <#{ch_id}> (sertakan **#{}**) atau upload di Web Dashboard.\n\
                 3. Admin akan segera memverifikasi dan mengaktifkan Rank Server kamu!",
                purchase.id, tier_label, purchase.id
            ),
        };
        (b, "attachment://paypal.png", "PayPal QR VEXORA — International USD")
    } else {
        let b = match lang {
            Lang::En => format!(
                "## 🧾 QRIS Indonesia Invoice #{} — {}\n\
                 • **Price:** **Rp {base_idr}** (**${price:.2}**) + Admin/Tax **Rp {fee_idr}**\n\
                 • **Total Transfer:** **Rp {total_idr}** / **{dur_en}**\n\
                 • **Merchant:** **FAHPS** (`A01`) • NMID: `ID1026576996890`\n\n\
                 **Next step:**\n\
                 1. Scan the QRIS below (GoPay, OVO, DANA, ShopeePay, BCA, Mandiri, BRI) for **Rp {total_idr}**.\n\
                 2. Go to <#{ch_id}> and send your **transfer screenshot** (include **#{}**) or upload it in the Web Dashboard.\n\
                 3. An admin will approve and activate Server Premium immediately!",
                purchase.id, tier_label, purchase.id
            ),
            Lang::Id => format!(
                "## 🧾 Invoice QRIS Indonesia #{} — {}\n\
                 • **Harga:** **Rp {base_idr}** (**${price:.2}**) + Biaya Admin/Pajak **Rp {fee_idr}**\n\
                 • **Total Transfer:** **Rp {total_idr}** / **{dur_id}**\n\
                 • **Merchant:** **FAHPS** (`A01`) • NMID: `ID1026576996890`\n\n\
                 **Langkah selanjutnya:**\n\
                 1. Scan QRIS di bawah lewat GoPay, OVO, DANA, ShopeePay, atau M-Banking sebesar **Rp {total_idr}**.\n\
                 2. Kirim screenshot bukti transfer ke <#{ch_id}> (sertakan nomor invoice **#{}**) atau upload langsung di Web Dashboard.\n\
                 3. Admin akan segera memverifikasi dan mengaktifkan Rank Server kamu!",
                purchase.id, tier_label, purchase.id
            ),
        };
        (b, "attachment://qris.png", "QRIS Indonesia VEXORA — FAHPS (NMID: ID1026576996890)")
    };

    let _ = proof_channel_url;
    vec![v2_container(
        COLOR_SUCCESS,
        vec![
            v2_text(body),
            v2_media_gallery(vec![(att_url, Some(att_desc))]),
            v2_action_row(vec![v2_btn(
                format!("eco:prem:submit:{}", purchase.id),
                tr(lang, "🧾 Submit Payment Reference", "🧾 Kirim Ref Transaksi"),
                ButtonStyle::Success,
                false,
            )]),
        ],
    )]
}

/// Renders pending/submitted QRIS invoices for admins inside Discord.
pub fn render_premium_pending_v2(
    pending: &[crate::premium::PremiumPurchase],
    lang: Lang,
) -> Vec<Component> {
    if pending.is_empty() {
        return vec![v2_container(
            COLOR_GOLD,
            vec![v2_text(tr(
                lang,
                "## 👑 Pending QRIS Invoices\nNo pending or submitted QRIS invoices right now.",
                "## 👑 Daftar Invoice QRIS Pending\nTidak ada invoice QRIS yang menunggu verifikasi saat ini.",
            ))],
        )];
    }
    let mut out = Vec::new();
    for p in pending.iter().take(5) {
        out.extend(crate::notifications::render_premium_invoice_notice_v2(p, None));
    }
    out
}

pub fn render_premium_status_v2(
    active: Option<&crate::premium::PremiumTierDef>,
    entitlement: Option<&crate::premium::PremiumEntitlement>,
    purchases: &[crate::premium::PremiumPurchase],
    lang: Lang,
) -> Vec<Component> {
    let status_line = match (active, entitlement) {
        (Some(t), Some(e)) => {
            if crate::premium::is_permanent_entitlement(e) {
                format!(
                    "{} **{}** — **♾️ Permanent** • {} **{}**",
                    t.badge,
                    t.name,
                    tr(lang, "source", "sumber"),
                    e.source
                )
            } else {
                let secs = (e.expires_at - now_unix()).max(0);
                format!(
                    "{} **{}** {} **{}** • {} **{}**",
                    t.badge,
                    t.name,
                    tr(lang, "active for another", "aktif selama"),
                    format_duration_lang(secs, lang),
                    tr(lang, "source", "sumber"),
                    e.source
                )
            }
        }
        _ => tr(lang, "Inactive — unlock bonuses from Basic $2.", "Tidak aktif — buka bonus mulai Basic $2.").to_string(),
    };

    let invoice_lines = if purchases.is_empty() {
        tr(lang, "No premium invoices yet.", "Belum ada invoice premium.").to_string()
    } else {
        purchases
            .iter()
            .take(5)
            .map(|p| {
                format!(
                    "`#{}` **{}** — ${:.2} • `{}`{}",
                    p.id,
                    p.tier,
                    p.amount_usd_cents as f64 / 100.0,
                    p.status,
                    p.proof
                        .as_deref()
                        .map(|_| format!(" • 🧾 {}", tr(lang, "proof submitted", "bukti terkirim")))
                        .unwrap_or_default()
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    vec![v2_container(
        COLOR_GOLD,
        vec![
            v2_text(format!("## 👑 Premium Status\n{status_line}")),
            v2_divider(),
            v2_text(format!(
                "**{}:**\n{}",
                tr(lang, "Recent Invoices", "Invoice Terbaru"),
                invoice_lines
            )),
            v2_action_row(vec![
                v2_link_btn(
                    topgg_vote_url(),
                    tr(lang, "🗳️ Vote on top.gg (1h Basic)", "🗳️ Vote top.gg (1j Basic Gratis)"),
                    None,
                ),
                v2_btn(
                    "eco:vote:check",
                    tr(lang, "✅ Claim Vote Bonus", "✅ Klaim Bonus Vote"),
                    ButtonStyle::Success,
                    false,
                ),
            ]),
        ],
    )]
}

