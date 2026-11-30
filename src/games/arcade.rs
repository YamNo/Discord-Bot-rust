use crate::database::Database;
use crate::models::{GameId, GameOutcome, VexoraError, VexoraResult, find_shop_item};
use crate::utils::formatting::{format_coins, now_unix};
use crate::utils::theme::{
    COLOR_BLUE, COLOR_CYAN, COLOR_DANGER, COLOR_GOLD, COLOR_PURPLE, COLOR_SUCCESS,
    format_reward_block_lang, v2_action_row, v2_btn, v2_container, v2_divider, v2_raw_btn,
    v2_section_btn, v2_text,
};
use rand::RngExt;
use rand::seq::SliceRandom;
use std::collections::{HashMap, HashSet};
use std::time::Instant;
use twilight_model::channel::message::component::{ButtonStyle, Component};

use super::session::{
    GameSession, GameState, PlayerInfo, multi_summary_text, rematch_and_menu_buttons,
    settle_multiplayer, settle_solo, spectator_footer_text,
};

// ============================================================================
// 11. BINGO (5x5 Card B-I-N-G-O, Solo or Multiplayer Race)
// ============================================================================

#[derive(Clone, Debug)]
pub struct BingoCard {
    pub grid: [[u8; 5]; 5], // 0 at [2][2] = FREE space
    pub marked: [[bool; 5]; 5],
}

impl BingoCard {
    pub fn generate() -> Self {
        let mut rng = rand::rng();
        let mut grid = [[0u8; 5]; 5];
        for col in 0..5 {
            let start = (col as u8) * 15 + 1;
            let mut nums: Vec<u8> = (start..start + 15).collect();
            nums.shuffle(&mut rng);
            for row in 0..5 {
                grid[row][col] = nums[row];
            }
        }
        let mut marked = [[false; 5]; 5];
        grid[2][2] = 0;
        marked[2][2] = true;
        Self { grid, marked }
    }

    pub fn mark_number(&mut self, n: u8) -> bool {
        let mut hit = false;
        for r in 0..5 {
            for c in 0..5 {
                if self.grid[r][c] == n {
                    self.marked[r][c] = true;
                    hit = true;
                }
            }
        }
        hit
    }

    pub fn has_bingo(&self) -> bool {
        for i in 0..5 {
            if (0..5).all(|c| self.marked[i][c]) || (0..5).all(|r| self.marked[r][i]) {
                return true;
            }
        }
        (0..5).all(|i| self.marked[i][i]) || (0..5).all(|i| self.marked[i][4 - i])
    }

    pub fn render_ascii(&self) -> String {
        let mut out = vec!["` B  | I  | N  | G  | O  `".to_string()];
        for r in 0..5 {
            let cells: Vec<String> = (0..5)
                .map(|c| {
                    if r == 2 && c == 2 {
                        "⭐ ".to_string()
                    } else if self.marked[r][c] {
                        format!("[{:02}]", self.grid[r][c])
                    } else {
                        format!(" {:02} ", self.grid[r][c])
                    }
                })
                .collect();
            out.push(format!("`{}`", cells.join("|")));
        }
        out.join("\n")
    }
}

#[derive(Debug)]
pub struct BingoState {
    pub cards: HashMap<String, BingoCard>,
    pub pool: Vec<u8>,
    pub drawn: Vec<u8>,
    pub winners: Vec<String>,
}

impl BingoState {
    pub fn new(players: &[PlayerInfo]) -> Self {
        let mut pool: Vec<u8> = (1..=75).collect();
        {
            let mut rng = rand::rng();
            pool.shuffle(&mut rng);
        }
        let mut cards = HashMap::new();
        for p in players {
            cards.insert(p.user_id.clone(), BingoCard::generate());
        }
        Self {
            cards,
            pool,
            drawn: Vec::new(),
            winners: Vec::new(),
        }
    }
}

pub fn create_bingo(id: String, players: Vec<PlayerInfo>, wager: i64) -> GameSession {
    let owner_id = players[0].user_id.clone();
    let state = BingoState::new(&players);
    GameSession {
        id,
        game: GameId::Bingo,
        owner_id,
        players,
        spectators: Default::default(),
        wager,
        settled: false,
        finished: false,
        created_at: now_unix(),
        last_rewards: HashMap::new(),
        guild_id: None,
        rewarded_levels: HashSet::new(),
        lang: crate::utils::Lang::En,
        state: GameState::Bingo(state),
    }
}

pub async fn handle_bingo_action(
    db: &Database,
    session: &mut GameSession,
    user_id: &str,
    action: &str,
) -> VexoraResult<()> {
    if session.finished {
        return Err(VexoraError::SessionEnded);
    }
    if !session.is_participant(user_id) {
        return Err(VexoraError::UnauthorizedAction);
    }
    if action == "draw" && user_id != session.owner_id {
        return Err(VexoraError::Validation("Hanya Host room yang dapat menarik bola Bingo!".into()));
    }

    let (done, winners, draws_count) = {
        let GameState::Bingo(st) = &mut session.state else {
            return Err(VexoraError::SessionEnded);
        };
        let draw_count = if session.players.len() == 1 { 3 } else { 2 };
        for _ in 0..draw_count {
            if let Some(ball) = st.pool.pop() {
                st.drawn.push(ball);
                for card in st.cards.values_mut() {
                    card.mark_number(ball);
                }
                for (uid, card) in &st.cards {
                    if card.has_bingo() && !st.winners.contains(uid) {
                        st.winners.push(uid.clone());
                    }
                }
                if !st.winners.is_empty() {
                    break;
                }
            }
        }
        (
            !st.winners.is_empty() || st.pool.is_empty(),
            st.winners.clone(),
            st.drawn.len(),
        )
    };

    if done {
        if session.players.len() == 1 {
            let won = !winners.is_empty();
            let speed_bonus = (60usize.saturating_sub(draws_count) as i64) * 4;
            settle_solo(
                db,
                session,
                if won { GameOutcome::Win } else { GameOutcome::Loss },
                if won { 160 + speed_bonus } else { 0 },
                None,
                (75 - draws_count as i64).max(1),
            )
            .await?;
        } else {
            let mut scores = HashMap::new();
            for w in &winners {
                scores.insert(w.clone(), 1);
            }
            settle_multiplayer(db, session, &winners, winners.is_empty(), &scores).await?;
        }
    }
    Ok(())
}

pub fn render_bingo(session: &GameSession) -> Vec<Component> {
    let GameState::Bingo(st) = &session.state else {
        return vec![];
    };
    let last_balls: String = st
        .drawn
        .iter()
        .rev()
        .take(8)
        .map(|b| {
            let letter = match b {
                1..=15 => "B",
                16..=30 => "I",
                31..=45 => "N",
                46..=60 => "G",
                _ => "O",
            };
            format!("`{letter}{b}`")
        })
        .collect::<Vec<_>>()
        .join(" ");

    let card_preview = if session.players.len() == 1 {
        st.cards
            .get(&session.owner_id)
            .map(BingoCard::render_ascii)
            .unwrap_or_default()
    } else {
        let mut lines = Vec::new();
        for p in &session.players {
            let marked_cnt = st
                .cards
                .get(&p.user_id)
                .map(|c| c.marked.iter().flatten().filter(|&&m| m).count())
                .unwrap_or(0);
            lines.push(format!("• **{}**: {marked_cnt}/25 kotak tertandai", p.name));
        }
        lines.push("\nKlik **🪪 Kartuku** untuk melihat kartu 5x5 milikmu!".into());
        lines.join("\n")
    };

    let status = if !st.winners.is_empty() {
        let names: Vec<String> = st.winners.iter().map(|u| session.player_name(u)).collect();
        format!("🎉 **BINGO!!** Pemenang: **{}**", names.join(", "))
    } else {
        format!("🎱 Bola ditarik: **{}/75** • Terbaru: {}", st.drawn.len(), if last_balls.is_empty() { "-" } else { &last_balls })
    };

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## 🎱 Vexora Bingo — `{}`", session.id),
                format!("{status}\n\n{card_preview}"),
            ],
            v2_raw_btn(
                format!("g:{}:spec", session.id),
                Some("Spectate"),
                Some("👁️"),
                ButtonStyle::Secondary,
                false,
            ),
        ),
        v2_divider(),
    ];

    if session.finished {
        if session.players.len() == 1 {
            if let Some(sum) = session.last_rewards.get(&session.owner_id) {
                children.push(v2_text(format_reward_block_lang(sum, session.lang)));
            }
        } else {
            children.push(multi_summary_text(session));
        }
        children.push(v2_action_row(rematch_and_menu_buttons(session)));
    } else {
        let mut row = vec![v2_btn(
            format!("g:{}:draw", session.id),
            "🎱 Tarik Bola Bingo",
            ButtonStyle::Primary,
            false,
        )];
        if session.players.len() > 1 {
            row.push(v2_btn(
                format!("g:{}:mycard", session.id),
                "🪪 Lihat Kartuku",
                ButtonStyle::Secondary,
                false,
            ));
        }
        children.push(v2_action_row(row));
        children.push(v2_text(spectator_footer_text(session)));
    }

    vec![v2_container(
        if session.finished { COLOR_SUCCESS } else { COLOR_BLUE },
        children,
    )]
}

// ============================================================================
// 15. NUMBER GUESSING (Modal Input + Hot/Cold Feedback)
// ============================================================================

#[derive(Debug)]
pub struct NumberGuessState {
    pub secret: i64,
    pub max_range: i64,
    pub attempts: usize,
    pub max_attempts: usize,
    pub last_hint: String,
    pub won: bool,
}

impl NumberGuessState {
    pub fn new(max_range: i64) -> Self {
        let mut rng = rand::rng();
        let secret = rng.random_range(1..=max_range);
        let max_attempts = if max_range >= 500 { 10 } else { 7 };
        Self {
            secret,
            max_range,
            attempts: 0,
            max_attempts,
            last_hint: format!("Aku memikirkan angka antara **1** hingga **{max_range}**!"),
            won: false,
        }
    }
}

pub fn create_number_guess(id: String, p1: PlayerInfo, max_range: i64) -> GameSession {
    GameSession {
        id,
        game: GameId::NumberGuess,
        owner_id: p1.user_id.clone(),
        players: vec![p1],
        spectators: Default::default(),
        wager: 0,
        settled: false,
        finished: false,
        created_at: now_unix(),
        last_rewards: HashMap::new(),
        guild_id: None,
        rewarded_levels: HashSet::new(),
        lang: crate::utils::Lang::En,
        state: GameState::NumberGuess(NumberGuessState::new(max_range)),
    }
}

pub async fn handle_number_guess_input(
    db: &Database,
    session: &mut GameSession,
    user_id: &str,
    raw: &str,
) -> VexoraResult<()> {
    if user_id != session.owner_id {
        return Err(VexoraError::UnauthorizedAction);
    }
    if session.finished {
        return Err(VexoraError::SessionEnded);
    }
    let guess: i64 = raw
        .trim()
        .parse()
        .map_err(|_| VexoraError::Validation("Masukkan angka bulat yang valid!".into()))?;

    let (won, lost, attempts, max_attempts) = {
        let GameState::NumberGuess(st) = &mut session.state else {
            return Err(VexoraError::SessionEnded);
        };
        if guess < 1 || guess > st.max_range {
            return Err(VexoraError::Validation(format!(
                "Angka harus berada antara **1** hingga **{}**.",
                st.max_range
            )));
        }
        st.attempts += 1;
        if guess == st.secret {
            st.won = true;
            st.last_hint = format!(
                "🎯 **TEPAT SEKALI!** Angka rahasia adalah **`{}`** (Percobaan #{})!",
                st.secret, st.attempts
            );
            (true, false, st.attempts, st.max_attempts)
        } else {
            let diff = (guess - st.secret).abs();
            let temp = if diff <= 3 {
                "🔥 **Mendidih (Sangat Dekat!)**"
            } else if diff <= 10 {
                "🌡️ **Hangat**"
            } else if diff <= 25 {
                "💨 **Sejuk**"
            } else {
                "❄️ **Dingin (Jauh)**"
            };
            let dir = if guess < st.secret {
                "⬆️ Terlalu RENDAH — Coba angka lebih BESAR!"
            } else {
                "⬇️ Terlalu TINGGI — Coba angka lebih KECIL!"
            };
            st.last_hint = format!("Tebakan **`{guess}`**: {dir}\nSuhu: {temp}");
            let lost = st.attempts >= st.max_attempts;
            if lost {
                st.last_hint = format!("💀 **Kesempatan Habis!** Angka rahasia adalah **`{}`**.", st.secret);
            }
            (false, lost, st.attempts, st.max_attempts)
        }
    };

    if won {
        let bonus = ((max_attempts.saturating_sub(attempts)) as i64) * 20;
        settle_solo(
            db,
            session,
            GameOutcome::Win,
            100 + bonus,
            None,
            (max_attempts - attempts + 1) as i64 * 100,
        )
        .await?;
    } else if lost {
        settle_solo(db, session, GameOutcome::Loss, 0, None, 0).await?;
    }
    Ok(())
}

pub fn render_number_guess(session: &GameSession) -> Vec<Component> {
    let GameState::NumberGuess(st) = &session.state else {
        return vec![];
    };
    let mut children = vec![
        v2_text(format!("## 🔢 Number Guessing — `{}`", session.id)),
        v2_text(format!(
            "Pemain: **{}** • Rentang: **1–{}** • Percobaan: **{}/{}**\n\n{}",
            session.player_name(&session.owner_id),
            st.max_range,
            st.attempts,
            st.max_attempts,
            st.last_hint
        )),
    ];

    if session.finished {
        if let Some(sum) = session.last_rewards.get(&session.owner_id) {
            children.push(v2_divider());
            children.push(v2_text(format_reward_block_lang(sum, session.lang)));
        }
        children.push(v2_action_row(rematch_and_menu_buttons(session)));
    } else {
        children.push(v2_divider());
        children.push(v2_action_row(vec![
            v2_btn(
                format!("g:{}:modal", session.id),
                "🔢 Masukkan Tebakan",
                ButtonStyle::Primary,
                false,
            ),
            v2_btn(
                format!("g:{}:range100", session.id),
                "Reset 1-100",
                ButtonStyle::Secondary,
                st.attempts > 0,
            ),
            v2_btn(
                format!("g:{}:range500", session.id),
                "Mode Hard 1-500",
                ButtonStyle::Secondary,
                st.attempts > 0,
            ),
        ]));
    }

    let accent = if st.won {
        COLOR_SUCCESS
    } else if session.finished {
        COLOR_DANGER
    } else {
        COLOR_BLUE
    };
    vec![v2_container(accent, children)]
}

// ============================================================================
// 16. REACTION TEST (Live Millisecond Reflex + Anti-Early-Click Guard)
// ============================================================================

#[derive(Clone, Debug)]
pub enum ReactionPhase {
    Ready,
    WaitingRed,
    Green { shown_at: Instant },
    FalseStart,
    Completed { ms: i64 },
}

#[derive(Debug)]
pub struct ReactionState {
    pub phase: ReactionPhase,
}

pub fn create_reaction(id: String, p1: PlayerInfo) -> GameSession {
    GameSession {
        id,
        game: GameId::ReactionTest,
        owner_id: p1.user_id.clone(),
        players: vec![p1],
        spectators: Default::default(),
        wager: 0,
        settled: false,
        finished: false,
        created_at: now_unix(),
        last_rewards: HashMap::new(),
        guild_id: None,
        rewarded_levels: HashSet::new(),
        lang: crate::utils::Lang::En,
        state: GameState::ReactionTest(ReactionState {
            phase: ReactionPhase::Ready,
        }),
    }
}

pub async fn handle_reaction_click(
    db: &Database,
    session: &mut GameSession,
    user_id: &str,
    action: &str,
) -> VexoraResult<bool> {
    if user_id != session.owner_id {
        return Err(VexoraError::UnauthorizedAction);
    }
    if session.finished {
        return Err(VexoraError::SessionEnded);
    }

    if action == "start" {
        if let GameState::ReactionTest(st) = &mut session.state {
            if !matches!(st.phase, ReactionPhase::Ready) {
                return Ok(false);
            }
            st.phase = ReactionPhase::WaitingRed;
            return Ok(true); // Tells handler to spawn delayed green transition!
        }
        return Ok(false);
    }

    let (early, ms_opt) = {
        let GameState::ReactionTest(st) = &mut session.state else {
            return Err(VexoraError::SessionEnded);
        };
        match st.phase {
            ReactionPhase::WaitingRed => {
                st.phase = ReactionPhase::FalseStart;
                (true, None)
            }
            ReactionPhase::Green { shown_at } => {
                let ms = shown_at.elapsed().as_millis() as i64;
                st.phase = ReactionPhase::Completed { ms };
                (false, Some(ms))
            }
            _ => return Ok(false),
        }
    };

    if early {
        settle_solo(db, session, GameOutcome::Loss, 0, None, 0).await?;
    } else if let Some(ms) = ms_opt {
        let coins = if ms <= 300 {
            130
        } else if ms <= 500 {
            95
        } else if ms <= 800 {
            65
        } else {
            35
        };
        let score = (2000 - ms).max(10);
        settle_solo(db, session, GameOutcome::Win, coins, None, score).await?;
    }
    Ok(false)
}

pub fn render_reaction(session: &GameSession) -> Vec<Component> {
    let GameState::ReactionTest(st) = &session.state else {
        return vec![];
    };
    let (accent, desc, btn) = match st.phase {
        ReactionPhase::Ready => (
            COLOR_BLUE,
            "Klik **Mulai Tes**, tunggu tombol berubah menjadi **🟢 HIJAU**, lalu klik secepat mungkin!".to_string(),
            Some(v2_btn(format!("g:{}:start", session.id), "⚡ Mulai Tes", ButtonStyle::Primary, false)),
        ),
        ReactionPhase::WaitingRed => (
            COLOR_DANGER,
            "🔴 **TUNGGU WARNA HIJAU...** Jangan klik sebelum berubah!".to_string(),
            Some(v2_btn(format!("g:{}:hit", session.id), "🔴 TUNGGU...", ButtonStyle::Danger, false)),
        ),
        ReactionPhase::Green { .. } => (
            COLOR_SUCCESS,
            "🟢 **KLIK SEKARANG!!**".to_string(),
            Some(v2_btn(format!("g:{}:hit", session.id), "🟢 KLIK SEKARANG!", ButtonStyle::Success, false)),
        ),
        ReactionPhase::FalseStart => (
            COLOR_DANGER,
            "❌ **FALSE START!** Kamu menekan tombol sebelum warna hijau muncul.".to_string(),
            None,
        ),
        ReactionPhase::Completed { ms } => {
            let tier = if ms <= 280 {
                "⚡ GODLIKE REFLEX!"
            } else if ms <= 450 {
                "🔥 PRO GAMER!"
            } else if ms <= 750 {
                "👍 BAGUS!"
            } else {
                "🐢 AGAK SANTAI"
            };
            (
                COLOR_SUCCESS,
                format!("⏱️ Waktu Reaksi: **`{ms} ms`** — **{tier}**"),
                None,
            )
        }
    };

    let mut children = vec![
        v2_text(format!("## ⚡ Reaction Test — `{}`", session.id)),
        v2_text(format!(
            "Pemain: **{}**\n\n{desc}",
            session.player_name(&session.owner_id)
        )),
    ];
    if let Some(b) = btn {
        children.push(v2_divider());
        children.push(v2_action_row(vec![b]));
    }
    if session.finished {
        if let Some(sum) = session.last_rewards.get(&session.owner_id) {
            children.push(v2_divider());
            children.push(v2_text(format_reward_block_lang(sum, session.lang)));
        }
        children.push(v2_action_row(rematch_and_menu_buttons(session)));
    }
    vec![v2_container(accent, children)]
}

// ============================================================================
// 17. FISHING (Gear Bonus, Luck Booster, Spot Selection, Rarity Table)
// ============================================================================

pub const GATHERING_COOLDOWN_SECS: i64 = 420; // 7 menit

#[derive(Debug)]
pub struct FishingState {
    pub spot: Option<&'static str>,
    pub catch_name: Option<&'static str>,
    pub rarity: Option<&'static str>,
    pub value: i64,
    pub rod_name: String,
    pub luck_active: bool,
}

pub async fn create_fishing(db: &Database, id: String, p1: PlayerInfo) -> VexoraResult<GameSession> {
    let rem = db.remaining_cooldown(&p1.user_id, "fishing").await?;
    if rem > 0 {
        return Err(VexoraError::CooldownActive { remaining_secs: rem });
    }
    let player = db.get_player(&p1.user_id).await?;
    let rod_name = player
        .equipped_rod
        .as_deref()
        .and_then(find_shop_item)
        .map(|i| format!("{} {}", i.emoji, i.name))
        .unwrap_or_else(|| "🪵 Wooden Starter Rod".into());
    let luck_active = player.luck_boost_until > now_unix();

    Ok(GameSession {
        id,
        game: GameId::Fishing,
        owner_id: p1.user_id.clone(),
        players: vec![p1],
        spectators: Default::default(),
        wager: 0,
        settled: false,
        finished: false,
        created_at: now_unix(),
        last_rewards: HashMap::new(),
        guild_id: None,
        rewarded_levels: HashSet::new(),
        lang: crate::utils::Lang::En,
        state: GameState::Fishing(FishingState {
            spot: None,
            catch_name: None,
            rarity: None,
            value: 0,
            rod_name,
            luck_active,
        }),
    })
}

pub async fn handle_fishing_action(
    db: &Database,
    session: &mut GameSession,
    user_id: &str,
    action: &str,
) -> VexoraResult<()> {
    if user_id != session.owner_id {
        return Err(VexoraError::UnauthorizedAction);
    }
    if session.finished {
        return Err(VexoraError::SessionEnded);
    }
    let (spot_name, spot_bonus) = match action {
        "reef" => ("Shallow Reef", 0i64),
        "lagoon" => ("Cyber Lagoon", 12),
        "abyss" => ("Abyssal Trench", 22),
        _ => return Err(VexoraError::Validation("Lokasi pancing tidak valid.".into())),
    };

    let player = db.get_player(user_id).await?;
    let rod_pct = player
        .equipped_rod
        .as_deref()
        .and_then(find_shop_item)
        .map(|i| i.power_bonus)
        .unwrap_or(0);
    let luck_bonus = if player.luck_boost_until > now_unix() { 15 } else { 0 };

    let roll = {
        let mut rng = rand::rng();
        rng.random_range(1..=100) + (rod_pct / 5) + luck_bonus + spot_bonus
    };

    let (fish, rarity, base_val, xp) = match roll {
        0..=22 => ("🥾 Old Cyber Boot", "Junk", 25, 12),
        23..=55 => ("🐟 Neon Sardine", "Common", 65, 25),
        56..=80 => ("🐠 Prism Koi", "Uncommon", 115, 35),
        81..=102 => ("🦈 Chrome Shark", "Rare", 210, 50),
        103..=118 => ("🐋 Plasma Whale", "Epic", 360, 75),
        _ => ("🐉 Quantum Leviathan", "MYTHIC", 750, 130),
    };

    let final_val = base_val + (base_val * rod_pct / 100);
    db.set_cooldown(user_id, "fishing", GATHERING_COOLDOWN_SECS)
        .await?;

    if let GameState::Fishing(st) = &mut session.state {
        st.spot = Some(spot_name);
        st.catch_name = Some(fish);
        st.rarity = Some(rarity);
        st.value = final_val;
    }

    let outcome = if base_val >= 50 { GameOutcome::Win } else { GameOutcome::Draw };
    settle_solo(db, session, outcome, final_val, Some(xp), final_val).await?;
    Ok(())
}

pub fn render_fishing(session: &GameSession) -> Vec<Component> {
    let GameState::Fishing(st) = &session.state else {
        return vec![];
    };
    let luck_tag = if st.luck_active { " • 🍀 Luck +20% Aktif" } else { "" };
    let mut children = vec![
        v2_text(format!("## 🎣 Vexora Fishing — `{}`", session.id)),
        v2_text(format!(
            "Pemancing: **{}**\nJoran: **{}**{luck_tag}",
            session.player_name(&session.owner_id),
            st.rod_name
        )),
        v2_divider(),
    ];

    if let (Some(spot), Some(fish), Some(rar)) = (st.spot, st.catch_name, st.rarity) {
        children.push(v2_text(format!(
            "📍 Lokasi: **{spot}**\n🎣 Tangkapan: **{fish}** `[{rar}]`\n💰 Nilai Jual: **{} Coins**",
            format_coins(st.value)
        )));
        if let Some(sum) = session.last_rewards.get(&session.owner_id) {
            children.push(v2_text(format_reward_block_lang(sum, session.lang)));
        }
        children.push(v2_action_row(rematch_and_menu_buttons(session)));
    } else {
        children.push(v2_text("Pilih titik perairan untuk melempar kail:"));
        children.push(v2_action_row(vec![
            v2_btn(format!("g:{}:reef", session.id), "🐠 Shallow Reef", ButtonStyle::Primary, false),
            v2_btn(format!("g:{}:lagoon", session.id), "🌊 Cyber Lagoon", ButtonStyle::Primary, false),
            v2_btn(format!("g:{}:abyss", session.id), "🌌 Abyssal Trench", ButtonStyle::Success, false),
        ]));
    }

    vec![v2_container(
        if session.finished { COLOR_CYAN } else { COLOR_BLUE },
        children,
    )]
}

// ============================================================================
// 18. MINING (Pickaxe Gear, Cave Depth Risk/Reward, Ore Drops)
// ============================================================================

#[derive(Debug)]
pub struct MiningState {
    pub vein: Option<&'static str>,
    pub ore_name: Option<&'static str>,
    pub value: i64,
    pub collapsed: bool,
    pub pick_name: String,
    pub luck_active: bool,
}

pub async fn create_mining(db: &Database, id: String, p1: PlayerInfo) -> VexoraResult<GameSession> {
    let rem = db.remaining_cooldown(&p1.user_id, "mining").await?;
    if rem > 0 {
        return Err(VexoraError::CooldownActive { remaining_secs: rem });
    }
    let player = db.get_player(&p1.user_id).await?;
    let pick_name = player
        .equipped_pickaxe
        .as_deref()
        .and_then(find_shop_item)
        .map(|i| format!("{} {}", i.emoji, i.name))
        .unwrap_or_else(|| "🪨 Stone Pickaxe".into());
    let luck_active = player.luck_boost_until > now_unix();

    Ok(GameSession {
        id,
        game: GameId::Mining,
        owner_id: p1.user_id.clone(),
        players: vec![p1],
        spectators: Default::default(),
        wager: 0,
        settled: false,
        finished: false,
        created_at: now_unix(),
        last_rewards: HashMap::new(),
        guild_id: None,
        rewarded_levels: HashSet::new(),
        lang: crate::utils::Lang::En,
        state: GameState::Mining(MiningState {
            vein: None,
            ore_name: None,
            value: 0,
            collapsed: false,
            pick_name,
            luck_active,
        }),
    })
}

pub async fn handle_mining_action(
    db: &Database,
    session: &mut GameSession,
    user_id: &str,
    action: &str,
) -> VexoraResult<()> {
    if user_id != session.owner_id {
        return Err(VexoraError::UnauthorizedAction);
    }
    if session.finished {
        return Err(VexoraError::SessionEnded);
    }

    let (vein_name, risk_pct, bonus_roll) = match action {
        "coal" => ("Surface Coal Vein", 5i64, 0i64),
        "gold" => ("Volcanic Gold Tunnel", 18, 18),
        "core" => ("Vexora Crystal Core", 30, 35),
        _ => return Err(VexoraError::Validation("Terowongan tambang tidak valid.".into())),
    };

    let player = db.get_player(user_id).await?;
    let pick_pct = player
        .equipped_pickaxe
        .as_deref()
        .and_then(find_shop_item)
        .map(|i| i.power_bonus)
        .unwrap_or(0);
    let luck_bonus = if player.luck_boost_until > now_unix() { 15 } else { 0 };

    let (collapse_roll, ore_roll) = {
        let mut rng = rand::rng();
        (
            rng.random_range(1..=100),
            rng.random_range(1..=100) + (pick_pct / 4) + luck_bonus + bonus_roll,
        )
    };
    let effective_risk = (risk_pct - (pick_pct / 8)).max(2);
    db.set_cooldown(user_id, "mining", GATHERING_COOLDOWN_SECS)
        .await?;

    if collapse_roll <= effective_risk {
        if let GameState::Mining(st) = &mut session.state {
            st.vein = Some(vein_name);
            st.collapsed = true;
            st.ore_name = Some("💥 Gua Runtuh!");
            st.value = 0;
        }
        settle_solo(db, session, GameOutcome::Loss, 0, Some(15), 0).await?;
        return Ok(());
    }

    let (ore, base_val, xp) = match ore_roll {
        0..=45 => ("🪨 Iron & Coal", 80, 28),
        46..=78 => ("🥇 Refined Gold", 145, 42),
        79..=105 => ("💎 Pure Diamond", 260, 65),
        106..=125 => ("🟣 Aether Amethyst", 420, 90),
        _ => ("💠 VEXORA CORE CRYSTAL", 850, 140),
    };
    let final_val = base_val + (base_val * pick_pct / 100);

    if let GameState::Mining(st) = &mut session.state {
        st.vein = Some(vein_name);
        st.ore_name = Some(ore);
        st.value = final_val;
    }
    settle_solo(db, session, GameOutcome::Win, final_val, Some(xp), final_val).await?;
    Ok(())
}

pub fn render_mining(session: &GameSession) -> Vec<Component> {
    let GameState::Mining(st) = &session.state else {
        return vec![];
    };
    let luck_tag = if st.luck_active { " • 🍀 Luck +20%" } else { "" };
    let mut children = vec![
        v2_text(format!("## ⛏️ Vexora Mining — `{}`", session.id)),
        v2_text(format!(
            "Penambang: **{}**\nAlat: **{}**{luck_tag}",
            session.player_name(&session.owner_id),
            st.pick_name
        )),
        v2_divider(),
    ];

    if let (Some(vein), Some(ore)) = (st.vein, st.ore_name) {
        if st.collapsed {
            children.push(v2_text(format!(
                "📍 Lokasi: **{vein}**\n{ore} Kamu berhasil kabur namun kehilangan bijih."
            )));
        } else {
            children.push(v2_text(format!(
                "📍 Lokasi: **{vein}**\n⛏️ Hasil Tambang: **{ore}**\n💰 Nilai: **{} Coins**",
                format_coins(st.value)
            )));
        }
        if let Some(sum) = session.last_rewards.get(&session.owner_id) {
            children.push(v2_text(format_reward_block_lang(sum, session.lang)));
        }
        children.push(v2_action_row(rematch_and_menu_buttons(session)));
    } else {
        children.push(v2_text("Pilih jalur tambang (semakin dalam semakin langka & berisiko):"));
        children.push(v2_action_row(vec![
            v2_btn(format!("g:{}:coal", session.id), "🪨 Surface Vein (Aman)", ButtonStyle::Primary, false),
            v2_btn(format!("g:{}:gold", session.id), "🥇 Volcanic Tunnel", ButtonStyle::Primary, false),
            v2_btn(format!("g:{}:core", session.id), "💠 Vexora Core (High Risk)", ButtonStyle::Danger, false),
        ]));
    }

    vec![v2_container(
        if st.collapsed {
            COLOR_DANGER
        } else if session.finished {
            COLOR_GOLD
        } else {
            COLOR_PURPLE
        },
        children,
    )]
}
