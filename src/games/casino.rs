use crate::database::Database;
use crate::models::{GameId, GameOutcome, VexoraError, VexoraResult};
use crate::utils::formatting::format_coins;
use crate::utils::theme::{
    COLOR_BLUE, COLOR_DANGER, COLOR_GOLD, COLOR_PURPLE, COLOR_SUCCESS, format_reward_block_lang,
    v2_action_row, v2_btn, v2_container, v2_divider, v2_raw_btn, v2_section_btn, v2_text,
};
use rand::RngExt;
use rand::seq::SliceRandom;
use std::collections::{HashMap, HashSet};
use twilight_model::channel::message::component::{ButtonStyle, Component};

use super::session::{
    GameSession, GameState, PlayerInfo, escrow_if_needed, multi_summary_text,
    rematch_and_menu_buttons, settle_multiplayer, settle_solo, spectator_footer_text,
};

// ============================================================================
// 2. ROCK PAPER SCISSORS (Solo vs Bot & 1v1 PvP)
// ============================================================================

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RpsMove {
    Rock,
    Paper,
    Scissors,
}

impl RpsMove {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "rock" => Some(Self::Rock),
            "paper" => Some(Self::Paper),
            "scissors" => Some(Self::Scissors),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Rock => "🪨 Batu",
            Self::Paper => "📄 Kertas",
            Self::Scissors => "✂️ Gunting",
        }
    }

    pub fn beats(self, other: Self) -> bool {
        matches!(
            (self, other),
            (Self::Rock, Self::Scissors)
                | (Self::Paper, Self::Rock)
                | (Self::Scissors, Self::Paper)
        )
    }
}

#[derive(Debug)]
pub struct RpsState {
    pub picks: HashMap<String, RpsMove>,
    pub vs_ai: bool,
    pub result_text: Option<String>,
}

pub fn create_rps(id: String, p1: PlayerInfo, p2: Option<PlayerInfo>, wager: i64) -> GameSession {
    let vs_ai = p2.is_none();
    let mut players = vec![p1.clone()];
    if let Some(opp) = p2 {
        players.push(opp);
    } else {
        players.push(PlayerInfo {
            user_id: "BOT_AI".into(),
            name: "Vexora Bot".into(),
        });
    }
    GameSession {
        id,
        game: GameId::Rps,
        owner_id: p1.user_id,
        players,
        spectators: Default::default(),
        wager,
        settled: false,
        finished: false,
        created_at: crate::utils::now_unix(),
        last_rewards: HashMap::new(),
        guild_id: None,
        rewarded_levels: HashSet::new(),
        lang: crate::utils::Lang::En,
        state: GameState::Rps(RpsState {
            picks: HashMap::new(),
            vs_ai,
            result_text: None,
        }),
    }
}

pub async fn handle_rps_action(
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
    let mv = RpsMove::from_str(action)
        .ok_or_else(|| VexoraError::Validation("Pilihan RPS tidak valid.".into()))?;

    let (vs_ai, both_picked, p1_move, p2_move) = {
        let GameState::Rps(st) = &mut session.state else {
            return Err(VexoraError::SessionEnded);
        };
        if st.picks.contains_key(user_id) {
            return Err(VexoraError::Validation("Kamu sudah mengunci pilihanmu!".into()));
        }
        st.picks.insert(user_id.to_string(), mv);
        if st.vs_ai {
            let bot_mv = {
                let mut rng = rand::rng();
                match rng.random_range(0..3) {
                    0 => RpsMove::Rock,
                    1 => RpsMove::Paper,
                    _ => RpsMove::Scissors,
                }
            };
            st.picks.insert("BOT_AI".into(), bot_mv);
        }
        let p1_id = &session.players[0].user_id;
        let p2_id = &session.players[1].user_id;
        let m1 = st.picks.get(p1_id).copied();
        let m2 = st.picks.get(p2_id).copied();
        (st.vs_ai, m1.is_some() && m2.is_some(), m1, m2)
    };

    if !both_picked {
        return Ok(());
    }
    let (m1, m2) = (p1_move.unwrap(), p2_move.unwrap());
    let p1 = session.players[0].clone();
    let p2 = session.players[1].clone();

    let (outcome_p1, draw, msg) = if m1 == m2 {
        (
            GameOutcome::Draw,
            true,
            format!("🤝 **SERI!** {} vs {} sama-sama memilih **{}**!", p1.name, p2.name, m1.label()),
        )
    } else if m1.beats(m2) {
        (
            GameOutcome::Win,
            false,
            format!("🏆 **{} MENANG!** ({} mengalahkan {})", p1.name, m1.label(), m2.label()),
        )
    } else {
        (
            GameOutcome::Loss,
            false,
            format!("🏆 **{} MENANG!** ({} mengalahkan {})", p2.name, m2.label(), m1.label()),
        )
    };

    if let GameState::Rps(st) = &mut session.state {
        st.result_text = Some(msg);
    }

    if vs_ai {
        let coins = match outcome_p1 {
            GameOutcome::Win => (session.wager * 2) + 60,
            GameOutcome::Draw => session.wager + 15,
            GameOutcome::Loss => 0,
        };
        settle_solo(db, session, outcome_p1, coins, None, i64::from(outcome_p1 == GameOutcome::Win))
            .await?;
    } else {
        let mut scores = HashMap::new();
        let winners = if draw {
            Vec::new()
        } else if outcome_p1 == GameOutcome::Win {
            scores.insert(p1.user_id.clone(), 1);
            vec![p1.user_id]
        } else {
            scores.insert(p2.user_id.clone(), 1);
            vec![p2.user_id]
        };
        settle_multiplayer(db, session, &winners, draw, &scores).await?;
    }
    Ok(())
}

pub fn render_rps(session: &GameSession) -> Vec<Component> {
    let GameState::Rps(st) = &session.state else {
        return vec![];
    };
    let p1 = &session.players[0];
    let p2 = &session.players[1];

    let status = if let Some(res) = &st.result_text {
        res.clone()
    } else {
        let p1_ok = if st.picks.contains_key(&p1.user_id) { "✅ Terkunci" } else { "⏳ Memilih" };
        let p2_ok = if st.picks.contains_key(&p2.user_id) { "✅ Terkunci" } else { "⏳ Memilih" };
        format!("• **{}**: {p1_ok}\n• **{}**: {p2_ok}", p1.name, p2.name)
    };

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## ✊ Rock Paper Scissors — `{}`", session.id),
                format!(
                    "**{}** vs **{}**  •  Taruhan: **{}🪙**\n{status}",
                    p1.name,
                    p2.name,
                    format_coins(session.wager)
                ),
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
        v2_action_row(vec![
            v2_btn(format!("g:{}:rock", session.id), "🪨 Batu", ButtonStyle::Primary, session.finished),
            v2_btn(format!("g:{}:paper", session.id), "📄 Kertas", ButtonStyle::Primary, session.finished),
            v2_btn(format!("g:{}:scissors", session.id), "✂️ Gunting", ButtonStyle::Primary, session.finished),
        ]),
    ];

    if session.finished {
        children.push(v2_divider());
        if st.vs_ai {
            if let Some(sum) = session.last_rewards.get(&session.owner_id) {
                children.push(v2_text(format_reward_block_lang(sum, session.lang)));
            }
        } else {
            children.push(multi_summary_text(session));
        }
        children.push(v2_action_row(rematch_and_menu_buttons(session)));
    } else {
        children.push(v2_text(spectator_footer_text(session)));
    }

    vec![v2_container(
        if session.finished { COLOR_PURPLE } else { COLOR_BLUE },
        children,
    )]
}

// ============================================================================
// 7. BLACKJACK (Full 52-Card Shoe, Hit / Stand / Double Down, Natural 21)
// ============================================================================

#[derive(Clone, Copy, Debug)]
pub struct Card {
    pub rank: &'static str,
    pub suit: &'static str,
    pub val: u8,
}

impl Card {
    pub fn label(self) -> String {
        format!("`{}{}`", self.rank, self.suit)
    }
}

#[derive(Debug)]
pub struct BlackjackState {
    pub deck: Vec<Card>,
    pub player_hand: Vec<Card>,
    pub dealer_hand: Vec<Card>,
    pub current_bet: i64,
    pub doubled: bool,
    pub result_msg: Option<String>,
    pub outcome: Option<GameOutcome>,
}

impl BlackjackState {
    fn new_deck() -> Vec<Card> {
        const RANKS: [(&str, u8); 13] = [
            ("A", 11),
            ("2", 2),
            ("3", 3),
            ("4", 4),
            ("5", 5),
            ("6", 6),
            ("7", 7),
            ("8", 8),
            ("9", 9),
            ("10", 10),
            ("J", 10),
            ("Q", 10),
            ("K", 10),
        ];
        const SUITS: [&str; 4] = ["♠️", "♥️", "♦️", "♣️"];
        let mut deck = Vec::with_capacity(52);
        for s in SUITS {
            for (r, v) in RANKS {
                deck.push(Card { rank: r, suit: s, val: v });
            }
        }
        let mut rng = rand::rng();
        deck.shuffle(&mut rng);
        deck
    }

    pub fn hand_value(hand: &[Card]) -> u8 {
        let mut total: u8 = hand.iter().map(|c| c.val).sum();
        let mut aces = hand.iter().filter(|c| c.rank == "A").count();
        while total > 21 && aces > 0 {
            total -= 10;
            aces -= 1;
        }
        total
    }

    pub fn new(bet: i64) -> Self {
        let mut deck = Self::new_deck();
        let player_hand = vec![deck.pop().unwrap(), deck.pop().unwrap()];
        let dealer_hand = vec![deck.pop().unwrap(), deck.pop().unwrap()];
        Self {
            deck,
            player_hand,
            dealer_hand,
            current_bet: bet,
            doubled: false,
            result_msg: None,
            outcome: None,
        }
    }
}

pub async fn create_blackjack(
    db: &Database,
    id: String,
    p1: PlayerInfo,
    bet: i64,
) -> VexoraResult<GameSession> {
    let mut st = BlackjackState::new(bet);
    let p_val = BlackjackState::hand_value(&st.player_hand);
    let d_val = BlackjackState::hand_value(&st.dealer_hand);
    let mut natural_done = None;
    if p_val == 21 {
        if d_val == 21 {
            st.result_msg = Some("🤝 **Double Blackjack!** Seri (Push)!".into());
            st.outcome = Some(GameOutcome::Draw);
            natural_done = Some((GameOutcome::Draw, bet));
        } else {
            let payout = ((bet as f64) * 2.5).round() as i64 + 140;
            st.result_msg = Some("🃏 **NATURAL BLACKJACK (21)!** Kemenangan 1.5x!".into());
            st.outcome = Some(GameOutcome::Win);
            natural_done = Some((GameOutcome::Win, payout));
        }
    }

    let mut session = GameSession {
        id,
        game: GameId::Blackjack,
        owner_id: p1.user_id.clone(),
        players: vec![p1],
        spectators: Default::default(),
        wager: bet,
        settled: false,
        finished: false,
        created_at: crate::utils::now_unix(),
        last_rewards: HashMap::new(),
        guild_id: None,
        rewarded_levels: HashSet::new(),
        lang: crate::utils::Lang::En,
        state: GameState::Blackjack(st),
    };

    if let Some((out, coins)) = natural_done {
        settle_solo(db, &mut session, out, coins, None, 21).await?;
    }
    Ok(session)
}

pub async fn handle_blackjack_action(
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

    if action == "double" {
        let extra_bet = {
            let GameState::Blackjack(st) = &session.state else {
                return Err(VexoraError::SessionEnded);
            };
            if st.player_hand.len() != 2 || st.doubled {
                return Err(VexoraError::Validation(
                    "Double Down hanya bisa di 2 kartu pertama!".into(),
                ));
            }
            st.current_bet
        };
        if extra_bet > 0 {
            escrow_if_needed(db, user_id, extra_bet, GameId::Blackjack).await?;
            session.wager += extra_bet;
        }
    }

    let finish_eval = {
        let GameState::Blackjack(st) = &mut session.state else {
            return Err(VexoraError::SessionEnded);
        };
        match action {
            "hit" => {
                if let Some(c) = st.deck.pop() {
                    st.player_hand.push(c);
                }
                let p_val = BlackjackState::hand_value(&st.player_hand);
                if p_val > 21 {
                    st.result_msg = Some(format!("💥 **BUST ({p_val})!** Kamu melebihi 21."));
                    st.outcome = Some(GameOutcome::Loss);
                    Some((GameOutcome::Loss, 0i64, p_val as i64))
                } else if p_val == 21 {
                    while BlackjackState::hand_value(&st.dealer_hand) < 17 {
                        if let Some(c) = st.deck.pop() {
                            st.dealer_hand.push(c);
                        } else {
                            break;
                        }
                    }
                    let d_val = BlackjackState::hand_value(&st.dealer_hand);
                    if d_val == 21 {
                        st.result_msg = Some("🤝 **Seri (21 vs 21)!** Push!".into());
                        st.outcome = Some(GameOutcome::Draw);
                        Some((GameOutcome::Draw, st.current_bet, 21))
                    } else {
                        st.result_msg = Some("🏆 **21!** Kamu mengalahkan Dealer!".into());
                        st.outcome = Some(GameOutcome::Win);
                        Some((GameOutcome::Win, (st.current_bet * 2) + 140, 21))
                    }
                } else {
                    None
                }
            }
            "stand" | "double" => {
                if action == "double" {
                    st.doubled = true;
                    st.current_bet *= 2;
                    if let Some(c) = st.deck.pop() {
                        st.player_hand.push(c);
                    }
                }
                let p_val = BlackjackState::hand_value(&st.player_hand);
                if p_val > 21 {
                    st.result_msg = Some(format!("💥 **BUST ({p_val})!** Kamu melebihi 21."));
                    st.outcome = Some(GameOutcome::Loss);
                    Some((GameOutcome::Loss, 0, p_val as i64))
                } else {
                    while BlackjackState::hand_value(&st.dealer_hand) < 17 {
                        if let Some(c) = st.deck.pop() {
                            st.dealer_hand.push(c);
                        } else {
                            break;
                        }
                    }
                    let d_val = BlackjackState::hand_value(&st.dealer_hand);
                    if d_val > 21 || p_val > d_val {
                        st.result_msg = Some(format!(
                            "🏆 **MENANG!** Kamu ({p_val}) mengalahkan Dealer ({d_val})!"
                        ));
                        st.outcome = Some(GameOutcome::Win);
                        Some((GameOutcome::Win, (st.current_bet * 2) + 140, p_val as i64))
                    } else if p_val == d_val {
                        st.result_msg = Some(format!(
                            "🤝 **PUSH (Seri)!** Sama-sama **{p_val}**. Taruhan dikembalikan."
                        ));
                        st.outcome = Some(GameOutcome::Draw);
                        Some((GameOutcome::Draw, st.current_bet, p_val as i64))
                    } else {
                        st.result_msg = Some(format!(
                            "😔 **KALAH!** Dealer ({d_val}) lebih tinggi dari kamu ({p_val})."
                        ));
                        st.outcome = Some(GameOutcome::Loss);
                        Some((GameOutcome::Loss, 0, p_val as i64))
                    }
                }
            }
            _ => return Err(VexoraError::Validation("Aksi Blackjack tidak valid.".into())),
        }
    };

    if let Some((out, coins, score)) = finish_eval {
        settle_solo(db, session, out, coins, None, score).await?;
    }
    Ok(())
}

pub fn render_blackjack(session: &GameSession) -> Vec<Component> {
    let GameState::Blackjack(st) = &session.state else {
        return vec![];
    };
    let p_val = BlackjackState::hand_value(&st.player_hand);
    let p_cards: String = st.player_hand.iter().map(|c| c.label()).collect::<Vec<_>>().join(" ");

    let (d_cards, d_label) = if session.finished {
        let dc = st.dealer_hand.iter().map(|c| c.label()).collect::<Vec<_>>().join(" ");
        (dc, format!("({})", BlackjackState::hand_value(&st.dealer_hand)))
    } else {
        (format!("{} `🂠`", st.dealer_hand[0].label()), "(?)".to_string())
    };

    let mut children = vec![
        v2_text(format!("## 🃏 Blackjack 21 — `{}`", session.id)),
        v2_text(format!(
            "Pemain: **{}** • Taruhan: **{}🪙**\n\n**Kartu Dealer {d_label}:** {d_cards}\n**Kartumu ({p_val}):** {p_cards}",
            session.player_name(&session.owner_id),
            format_coins(st.current_bet)
        )),
    ];

    if session.finished {
        if let Some(msg) = &st.result_msg {
            children.push(v2_divider());
            children.push(v2_text(msg.clone()));
        }
        if let Some(sum) = session.last_rewards.get(&session.owner_id) {
            children.push(v2_text(format_reward_block_lang(sum, session.lang)));
        }
        children.push(v2_action_row(rematch_and_menu_buttons(session)));
    } else {
        children.push(v2_divider());
        children.push(v2_action_row(vec![
            v2_btn(format!("g:{}:hit", session.id), "🃏 Hit", ButtonStyle::Primary, false),
            v2_btn(format!("g:{}:stand", session.id), "🛑 Stand", ButtonStyle::Success, false),
            v2_btn(
                format!("g:{}:double", session.id),
                "⚡ Double Down",
                ButtonStyle::Secondary,
                st.player_hand.len() != 2 || st.doubled,
            ),
        ]));
    }

    let accent = match st.outcome {
        Some(GameOutcome::Win) => COLOR_SUCCESS,
        Some(GameOutcome::Loss) => COLOR_DANGER,
        Some(GameOutcome::Draw) => COLOR_PURPLE,
        None => COLOR_GOLD,
    };
    vec![v2_container(accent, children)]
}

// ============================================================================
// 19. SLOT MACHINE (Weighted Reels, Paytable Multipliers, Re-spin)
// ============================================================================

#[derive(Debug)]
pub struct SlotsState {
    pub reels: [[&'static str; 3]; 3],
    pub bet: i64,
    pub payout: i64,
    pub spins: usize,
    pub last_msg: String,
}

impl SlotsState {
    fn spin_symbol(rng: &mut impl rand::Rng) -> &'static str {
        // Weighted reel symbols
        let roll = rng.random_range(0..100);
        match roll {
            0..=30 => "🍒",
            31..=55 => "🍋",
            56..=74 => "🍇",
            75..=88 => "🔔",
            89..=95 => "💎",
            96..=98 => "7️⃣",
            _ => "⚡",
        }
    }

    pub fn roll(bet: i64) -> ([[&'static str; 3]; 3], i64, String) {
        let mut rng = rand::rng();
        let mut grid = [["🍒"; 3]; 3];
        for r in &mut grid {
            for c in r.iter_mut() {
                *c = Self::spin_symbol(&mut rng);
            }
        }
        let mid = grid[1];
        let mult = if mid[0] == mid[1] && mid[1] == mid[2] {
            match mid[0] {
                "⚡" => 25.0,
                "7️⃣" => 15.0,
                "💎" => 10.0,
                "🔔" => 6.0,
                "🍇" => 4.0,
                "🍋" => 3.0,
                _ => 2.5,
            }
        } else if mid[0] == mid[1] || mid[1] == mid[2] || mid[0] == mid[2] {
            1.4
        } else {
            0.0
        };
        let payout = if mult > 0.0 {
            if bet > 0 {
                ((bet as f64) * mult).round() as i64
            } else {
                (50.0 * mult).round() as i64
            }
        } else {
            0
        };
        let msg = if mult >= 10.0 {
            format!("🌟 **MEGA JACKPOT ({mult:.1}x)!** Garis tengah `{} {} {}`!", mid[0], mid[1], mid[2])
        } else if mult > 0.0 {
            format!("✨ **MENANG ({mult:.1}x)!** Garis tengah `{} {} {}`!", mid[0], mid[1], mid[2])
        } else {
            format!("💨 Belum beruntung! Garis tengah `{} {} {}`.", mid[0], mid[1], mid[2])
        };
        (grid, payout, msg)
    }
}

pub async fn create_slots(
    db: &Database,
    id: String,
    p1: PlayerInfo,
    bet: i64,
) -> VexoraResult<GameSession> {
    let (reels, payout, last_msg) = SlotsState::roll(bet);
    let mut session = GameSession {
        id,
        game: GameId::SlotMachine,
        owner_id: p1.user_id.clone(),
        players: vec![p1],
        spectators: Default::default(),
        wager: bet,
        settled: false,
        finished: false,
        created_at: crate::utils::now_unix(),
        last_rewards: HashMap::new(),
        guild_id: None,
        rewarded_levels: HashSet::new(),
        lang: crate::utils::Lang::En,
        state: GameState::SlotMachine(SlotsState {
            reels,
            bet,
            payout,
            spins: 1,
            last_msg,
        }),
    };
    let out = if payout > 0 {
        GameOutcome::Win
    } else {
        GameOutcome::Loss
    };
    settle_solo(db, &mut session, out, payout, Some(if payout > 0 { 35 } else { 10 }), payout).await?;
    Ok(session)
}

pub fn render_slots(session: &GameSession) -> Vec<Component> {
    let GameState::SlotMachine(st) = &session.state else {
        return vec![];
    };
    let display = format!(
        "```\n  [ {} | {} | {} ]\n► [ {} | {} | {} ] ◄\n  [ {} | {} | {} ]\n```",
        st.reels[0][0], st.reels[0][1], st.reels[0][2],
        st.reels[1][0], st.reels[1][1], st.reels[1][2],
        st.reels[2][0], st.reels[2][1], st.reels[2][2],
    );

    let mut children = vec![
        v2_text(format!("## 🎰 Vexora Neon Slots — `{}`", session.id)),
        v2_text(format!(
            "Pemain: **{}** • Taruhan: **{}🪙**\n{display}\n{}",
            session.player_name(&session.owner_id),
            format_coins(st.bet),
            st.last_msg
        )),
    ];
    if let Some(sum) = session.last_rewards.get(&session.owner_id) {
        children.push(v2_divider());
        children.push(v2_text(format_reward_block_lang(sum, session.lang)));
    }
    children.push(v2_action_row(rematch_and_menu_buttons(session)));

    vec![v2_container(
        if st.payout > 0 { COLOR_GOLD } else { COLOR_DANGER },
        children,
    )]
}

// ============================================================================
// 20. COIN FLIP (Solo vs House & 1v1 PvP)
// ============================================================================

#[derive(Debug)]
pub struct CoinFlipState {
    pub vs_ai: bool,
    pub calls: HashMap<String, &'static str>, // "heads" or "tails"
    pub coin_result: Option<&'static str>,
    pub msg: Option<String>,
}

pub fn create_coinflip(
    id: String,
    p1: PlayerInfo,
    p2: Option<PlayerInfo>,
    wager: i64,
) -> GameSession {
    let vs_ai = p2.is_none();
    let mut players = vec![p1.clone()];
    if let Some(opp) = p2 {
        players.push(opp);
    }
    GameSession {
        id,
        game: GameId::CoinFlip,
        owner_id: p1.user_id,
        players,
        spectators: Default::default(),
        wager,
        settled: false,
        finished: false,
        created_at: crate::utils::now_unix(),
        last_rewards: HashMap::new(),
        guild_id: None,
        rewarded_levels: HashSet::new(),
        lang: crate::utils::Lang::En,
        state: GameState::CoinFlip(CoinFlipState {
            vs_ai,
            calls: HashMap::new(),
            coin_result: None,
            msg: None,
        }),
    }
}

pub async fn handle_coinflip_action(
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
    let side = match action {
        "heads" => "heads",
        "tails" => "tails",
        _ => return Err(VexoraError::Validation("Pilih Kepala (Heads) atau Ekor (Tails).".into())),
    };

    let (vs_ai, p1_pick) = {
        let GameState::CoinFlip(st) = &mut session.state else {
            return Err(VexoraError::SessionEnded);
        };
        if st.vs_ai {
            st.calls.insert(user_id.to_string(), side);
            (true, side)
        } else {
            // In PvP, player 1 chooses side, player 2 automatically takes opposite side and triggers flip!
            if user_id != session.owner_id {
                return Err(VexoraError::Validation(
                    "Pemain 1 memilih sisi koin untuk memulai lemparan PvP!".into(),
                ));
            }
            let opp_side = if side == "heads" { "tails" } else { "heads" };
            st.calls.insert(session.players[0].user_id.clone(), side);
            st.calls.insert(session.players[1].user_id.clone(), opp_side);
            (false, side)
        }
    };

    let result_side = {
        let mut rng = rand::rng();
        if rng.random_range(0..2) == 0 {
            "heads"
        } else {
            "tails"
        }
    };
    let result_label = if result_side == "heads" { "🦅 HEADS" } else { "🪙 TAILS" };

    if vs_ai {
        let won = p1_pick == result_side;
        if let GameState::CoinFlip(st) = &mut session.state {
            st.coin_result = Some(result_side);
            st.msg = Some(if won {
                format!("🎉 Koin mendarat di **{result_label}**! Tebakanmu BENAR!")
            } else {
                format!("💨 Koin mendarat di **{result_label}**. Tebakanmu meleset!")
            });
        }
        let coins = if won {
            if session.wager > 0 { session.wager * 2 } else { 75 }
        } else {
            0
        };
        settle_solo(
            db,
            session,
            if won { GameOutcome::Win } else { GameOutcome::Loss },
            coins,
            None,
            i64::from(won),
        )
        .await?;
    } else {
        let p1_won = p1_pick == result_side;
        let winner_idx = usize::from(!p1_won);
        let winner = session.players[winner_idx].clone();
        if let GameState::CoinFlip(st) = &mut session.state {
            st.coin_result = Some(result_side);
            st.msg = Some(format!(
                "🪙 Koin mendarat di **{result_label}**!\n🏆 **{}** memenangkan duel Coin Flip!",
                winner.name
            ));
        }
        let mut scores = HashMap::new();
        scores.insert(winner.user_id.clone(), 1);
        settle_multiplayer(db, session, &[winner.user_id], false, &scores).await?;
    }
    Ok(())
}

pub fn render_coinflip(session: &GameSession) -> Vec<Component> {
    let GameState::CoinFlip(st) = &session.state else {
        return vec![];
    };
    let desc = if let Some(m) = &st.msg {
        m.clone()
    } else if st.vs_ai {
        "Pilih **🦅 Heads** atau **🪙 Tails** untuk melempar koin!".to_string()
    } else {
        format!(
            "**{}** vs **{}** — {} memilih sisi koin untuk melempar!",
            session.players[0].name, session.players[1].name, session.players[0].name
        )
    };

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## 🪙 Coin Flip — `{}`", session.id),
                format!("Taruhan: **{}🪙**\n{desc}", format_coins(session.wager)),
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
        v2_action_row(vec![
            v2_btn(format!("g:{}:heads", session.id), "🦅 Heads", ButtonStyle::Primary, session.finished),
            v2_btn(format!("g:{}:tails", session.id), "🪙 Tails", ButtonStyle::Primary, session.finished),
        ]),
    ];

    if session.finished {
        if st.vs_ai {
            if let Some(sum) = session.last_rewards.get(&session.owner_id) {
                children.push(v2_text(format_reward_block_lang(sum, session.lang)));
            }
        } else {
            children.push(multi_summary_text(session));
        }
        children.push(v2_action_row(rematch_and_menu_buttons(session)));
    } else {
        children.push(v2_text(spectator_footer_text(session)));
    }

    vec![v2_container(
        if session.finished { COLOR_GOLD } else { COLOR_BLUE },
        children,
    )]
}

// ============================================================================
// 21. DICE ROLL (Under 7 / Lucky 7 / Over 7 / d20 / PvP Highest Roll Duel)
// ============================================================================

#[derive(Debug)]
pub struct DiceState {
    pub vs_ai: bool,
    pub rolls: HashMap<String, u8>,
    pub msg: Option<String>,
}

pub fn create_dice(
    id: String,
    p1: PlayerInfo,
    p2: Option<PlayerInfo>,
    wager: i64,
) -> GameSession {
    let vs_ai = p2.is_none();
    let mut players = vec![p1.clone()];
    if let Some(opp) = p2 {
        players.push(opp);
    }
    GameSession {
        id,
        game: GameId::DiceRoll,
        owner_id: p1.user_id,
        players,
        spectators: Default::default(),
        wager,
        settled: false,
        finished: false,
        created_at: crate::utils::now_unix(),
        last_rewards: HashMap::new(),
        guild_id: None,
        rewarded_levels: HashSet::new(),
        lang: crate::utils::Lang::En,
        state: GameState::DiceRoll(DiceState {
            vs_ai,
            rolls: HashMap::new(),
            msg: None,
        }),
    }
}

pub async fn handle_dice_action(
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

    let vs_ai = if let GameState::DiceRoll(st) = &session.state {
        st.vs_ai
    } else {
        return Err(VexoraError::SessionEnded);
    };

    if vs_ai {
        let (d1, d2, d20) = {
            let mut rng = rand::rng();
            (
                rng.random_range(1..=6u8),
                rng.random_range(1..=6u8),
                rng.random_range(1..=20u8),
            )
        };
        let sum = d1 + d2;
        let (won, mult, detail) = match action {
            "under7" => (
                sum < 7,
                2.0,
                format!("🎲 Dadu: **{d1} + {d2} = {sum}** (Target: Under 7)"),
            ),
            "over7" => (
                sum > 7,
                2.0,
                format!("🎲 Dadu: **{d1} + {d2} = {sum}** (Target: Over 7)"),
            ),
            "lucky7" => (
                sum == 7,
                4.5,
                format!("🎲 Dadu: **{d1} + {d2} = {sum}** (Target: Lucky 7!)"),
            ),
            "d20" => (
                d20 >= 12,
                1.8,
                format!("🎯 Dadu d20: **{d20}** (Butuh ≥ 12 untuk menang)"),
            ),
            _ => return Err(VexoraError::Validation("Mode dadu tidak valid.".into())),
        };
        if let GameState::DiceRoll(st) = &mut session.state {
            st.msg = Some(if won {
                format!("{detail}\n🏆 **MENANG ({mult:.1}x)!**")
            } else {
                format!("{detail}\n💨 **Meleset!**")
            });
        }
        let coins = if won {
            if session.wager > 0 {
                ((session.wager as f64) * mult).round() as i64
            } else {
                (55.0 * mult).round() as i64
            }
        } else {
            0
        };
        settle_solo(
            db,
            session,
            if won { GameOutcome::Win } else { GameOutcome::Loss },
            coins,
            None,
            i64::from(sum),
        )
        .await?;
    } else {
        // PvP Highest d20 Roll!
        let (done, r1, r2) = {
            let GameState::DiceRoll(st) = &mut session.state else {
                return Err(VexoraError::SessionEnded);
            };
            if st.rolls.contains_key(user_id) {
                return Err(VexoraError::Validation("Kamu sudah melempar dadumu!".into()));
            }
            let roll = {
                let mut rng = rand::rng();
                rng.random_range(1..=20u8)
            };
            st.rolls.insert(user_id.to_string(), roll);
            let p1 = &session.players[0].user_id;
            let p2 = &session.players[1].user_id;
            (
                st.rolls.contains_key(p1) && st.rolls.contains_key(p2),
                st.rolls.get(p1).copied(),
                st.rolls.get(p2).copied(),
            )
        };
        if !done {
            return Ok(());
        }
        let (v1, v2) = (r1.unwrap(), r2.unwrap());
        let p1 = session.players[0].clone();
        let p2 = session.players[1].clone();
        let draw = v1 == v2;
        let winners = if draw {
            Vec::new()
        } else if v1 > v2 {
            vec![p1.user_id.clone()]
        } else {
            vec![p2.user_id.clone()]
        };
        if let GameState::DiceRoll(st) = &mut session.state {
            st.msg = Some(if draw {
                format!("🎲 **{} ({v1})** vs **{} ({v2})** — **SERI!**", p1.name, p2.name)
            } else {
                let wname = if v1 > v2 { &p1.name } else { &p2.name };
                format!("🎲 **{} ({v1})** vs **{} ({v2})**\n🏆 **{wname}** menang dengan lemparan tertinggi!", p1.name, p2.name)
            });
        }
        let mut scores = HashMap::new();
        scores.insert(p1.user_id, i64::from(v1));
        scores.insert(p2.user_id, i64::from(v2));
        settle_multiplayer(db, session, &winners, draw, &scores).await?;
    }
    Ok(())
}

pub fn render_dice(session: &GameSession) -> Vec<Component> {
    let GameState::DiceRoll(st) = &session.state else {
        return vec![];
    };
    let desc = if let Some(m) = &st.msg {
        m.clone()
    } else if st.vs_ai {
        "Pilih taruhan lemparan dadu di bawah ini:".to_string()
    } else {
        let p1 = &session.players[0];
        let p2 = &session.players[1];
        let s1 = st.rolls.get(&p1.user_id).map(|v| format!("🎲 {v}")).unwrap_or_else(|| "⏳ Belum lempar".into());
        let s2 = st.rolls.get(&p2.user_id).map(|v| format!("🎲 {v}")).unwrap_or_else(|| "⏳ Belum lempar".into());
        format!("Duel d20! Lemparan tertinggi menang:\n• **{}**: {s1}\n• **{}**: {s2}", p1.name, p2.name)
    };

    let action_row = if st.vs_ai {
        v2_action_row(vec![
            v2_btn(format!("g:{}:under7", session.id), "⬇️ Under 7 (2x)", ButtonStyle::Primary, session.finished),
            v2_btn(format!("g:{}:lucky7", session.id), "7️⃣ Lucky 7 (4.5x)", ButtonStyle::Success, session.finished),
            v2_btn(format!("g:{}:over7", session.id), "⬆️ Over 7 (2x)", ButtonStyle::Primary, session.finished),
            v2_btn(format!("g:{}:d20", session.id), "🎯 d20 ≥12 (1.8x)", ButtonStyle::Secondary, session.finished),
        ])
    } else {
        v2_action_row(vec![v2_btn(
            format!("g:{}:duel", session.id),
            "🎲 Lempar Dadu d20!",
            ButtonStyle::Primary,
            session.finished,
        )])
    };

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## 🎲 Dice Roll — `{}`", session.id),
                format!("Taruhan: **{}🪙**\n{desc}", format_coins(session.wager)),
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
        action_row,
    ];

    if session.finished {
        if st.vs_ai {
            if let Some(sum) = session.last_rewards.get(&session.owner_id) {
                children.push(v2_text(format_reward_block_lang(sum, session.lang)));
            }
        } else {
            children.push(multi_summary_text(session));
        }
        children.push(v2_action_row(rematch_and_menu_buttons(session)));
    } else {
        children.push(v2_text(spectator_footer_text(session)));
    }

    vec![v2_container(
        if session.finished { COLOR_GOLD } else { COLOR_BLUE },
        children,
    )]
}
