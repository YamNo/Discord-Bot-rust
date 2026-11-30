use crate::database::Database;
use crate::models::{GameId, GameOutcome, VexoraError, VexoraResult};
use crate::utils::formatting::format_coins;
use crate::utils::theme::{
    COLOR_BLUE, COLOR_DANGER, COLOR_PURPLE, COLOR_SUCCESS, format_reward_block_lang, v2_action_row,
    v2_btn, v2_container, v2_divider, v2_raw_btn, v2_section_btn, v2_text,
};
use rand::RngExt;
use rand::seq::SliceRandom;
use std::collections::{HashMap, HashSet, VecDeque};
use twilight_model::channel::message::component::{ButtonStyle, Component};

use super::session::{
    GameSession, GameState, PlayerInfo, multi_summary_text, rematch_and_menu_buttons, settle_multiplayer,
    settle_solo, spectator_footer_text,
};

// ============================================================================
// 1. TIC TAC TOE
// ============================================================================

#[derive(Debug)]
pub struct TicTacToeState {
    pub board: [u8; 9], // 0 = empty, 1 = X (player 0), 2 = O (player 1 / AI)
    pub turn_idx: usize,
    pub vs_ai: bool,
    pub winner: Option<u8>, // Some(1), Some(2), or Some(0) for draw
}

impl TicTacToeState {
    pub fn new(vs_ai: bool) -> Self {
        Self {
            board: [0; 9],
            turn_idx: 0,
            vs_ai,
            winner: None,
        }
    }
}

pub fn create_tictactoe(
    id: String,
    p1: PlayerInfo,
    p2: Option<PlayerInfo>,
    wager: i64,
) -> GameSession {
    let vs_ai = p2.is_none();
    let mut players = vec![p1.clone()];
    if let Some(opp) = p2 {
        players.push(opp);
    } else {
        players.push(PlayerInfo {
            user_id: "BOT_AI".into(),
            name: "Vexora AI".into(),
        });
    }
    GameSession {
        id,
        game: GameId::TicTacToe,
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
        state: GameState::TicTacToe(TicTacToeState::new(vs_ai)),
    }
}

fn check_ttt_winner(b: &[u8; 9]) -> Option<u8> {
    const LINES: [[usize; 3]; 8] = [
        [0, 1, 2],
        [3, 4, 5],
        [6, 7, 8],
        [0, 3, 6],
        [1, 4, 7],
        [2, 5, 8],
        [0, 4, 8],
        [2, 4, 6],
    ];
    for [a, c, d] in LINES {
        if b[a] != 0 && b[a] == b[c] && b[a] == b[d] {
            return Some(b[a]);
        }
    }
    if b.iter().all(|&x| x != 0) {
        return Some(0);
    }
    None
}

fn ttt_ai_pick(b: &[u8; 9]) -> Option<usize> {
    // 1. Win immediately
    for i in 0..9 {
        if b[i] == 0 {
            let mut copy = *b;
            copy[i] = 2;
            if check_ttt_winner(&copy) == Some(2) {
                return Some(i);
            }
        }
    }
    // 2. Block player win
    for i in 0..9 {
        if b[i] == 0 {
            let mut copy = *b;
            copy[i] = 1;
            if check_ttt_winner(&copy) == Some(1) {
                return Some(i);
            }
        }
    }
    // 3. Center or corners
    if b[4] == 0 {
        return Some(4);
    }
    let empties: Vec<usize> = (0..9).filter(|&i| b[i] == 0).collect();
    if empties.is_empty() {
        None
    } else {
        let mut rng = rand::rng();
        Some(empties[rng.random_range(0..empties.len())])
    }
}

pub async fn handle_tictactoe_action(
    db: &Database,
    session: &mut GameSession,
    user_id: &str,
    action: &str,
) -> VexoraResult<()> {
    if session.finished {
        return Err(VexoraError::SessionEnded);
    }
    let idx: usize = action
        .parse()
        .map_err(|_| VexoraError::Validation("Posisi kotak tidak valid.".into()))?;
    if idx >= 9 {
        return Err(VexoraError::Validation("Posisi kotak di luar papan.".into()));
    }

    let (vs_ai, expected_player_id, mark) = {
        let GameState::TicTacToe(st) = &session.state else {
            return Err(VexoraError::SessionEnded);
        };
        if st.board[idx] != 0 {
            return Err(VexoraError::Validation("Kotak ini sudah terisi!".into()));
        }
        (
            st.vs_ai,
            session.players[st.turn_idx].user_id.clone(),
            (st.turn_idx + 1) as u8,
        )
    };

    if user_id != expected_player_id {
        return Err(VexoraError::UnauthorizedAction);
    }

    let result_winner = {
        let GameState::TicTacToe(st) = &mut session.state else {
            return Err(VexoraError::SessionEnded);
        };
        st.board[idx] = mark;
        let mut w = check_ttt_winner(&st.board);
        if w.is_none() && vs_ai {
            if let Some(ai_pos) = ttt_ai_pick(&st.board) {
                st.board[ai_pos] = 2;
                w = check_ttt_winner(&st.board);
            }
        } else if w.is_none() {
            st.turn_idx = 1 - st.turn_idx;
        }
        st.winner = w;
        w
    };

    if let Some(w) = result_winner {
        if vs_ai {
            let outcome = match w {
                1 => GameOutcome::Win,
                2 => GameOutcome::Loss,
                _ => GameOutcome::Draw,
            };
            let coins = match outcome {
                GameOutcome::Win => (session.wager * 2) + 90,
                GameOutcome::Draw => session.wager + 25,
                GameOutcome::Loss => 0,
            };
            settle_solo(db, session, outcome, coins, None, i64::from(w == 1)).await?;
        } else {
            let mut scores = HashMap::new();
            let winners = match w {
                1 => {
                    scores.insert(session.players[0].user_id.clone(), 1);
                    vec![session.players[0].user_id.clone()]
                }
                2 => {
                    scores.insert(session.players[1].user_id.clone(), 1);
                    vec![session.players[1].user_id.clone()]
                }
                _ => Vec::new(),
            };
            settle_multiplayer(db, session, &winners, w == 0, &scores).await?;
        }
    }
    Ok(())
}

pub fn render_tictactoe(session: &GameSession) -> Vec<Component> {
    let GameState::TicTacToe(st) = &session.state else {
        return vec![];
    };
    let p1 = &session.players[0];
    let p2 = &session.players[1];
    let status = match st.winner {
        Some(1) => format!("🏆 **{} (❌)** memenangkan pertandingan!", p1.name),
        Some(2) => format!("🏆 **{} (⭕)** memenangkan pertandingan!", p2.name),
        Some(_) => "🤝 **Seri!** Papan penuh tanpa pemenang.".to_string(),
        None => {
            let cur = &session.players[st.turn_idx];
            let sym = if st.turn_idx == 0 { "❌" } else { "⭕" };
            format!("🎯 Giliran: **{}** ({sym})", cur.name)
        }
    };

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## ❌ Tic Tac Toe — `{}`", session.id),
                format!(
                    "**{}** (❌) vs **{}** (⭕)  •  Taruhan: **{}🪙**\n{status}",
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
    ];

    for r in 0..3 {
        let mut row = Vec::with_capacity(3);
        for c in 0..3 {
            let idx = r * 3 + c;
            let (label, style, disabled) = match st.board[idx] {
                1 => ("❌", ButtonStyle::Primary, true),
                2 => ("⭕", ButtonStyle::Danger, true),
                _ => ("·", ButtonStyle::Secondary, session.finished),
            };
            row.push(v2_btn(format!("g:{}:{idx}", session.id), label, style, disabled));
        }
        children.push(v2_action_row(row));
    }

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

    let accent = if session.finished {
        match st.winner {
            Some(1) => COLOR_SUCCESS,
            Some(2) if st.vs_ai => COLOR_DANGER,
            _ => COLOR_PURPLE,
        }
    } else {
        COLOR_BLUE
    };
    vec![v2_container(accent, children)]
}

// ============================================================================
// 5. MINESWEEPER (4x5 Grid + Flood Fill + Cash Out Multiplier)
// ============================================================================

#[derive(Debug)]
pub struct MinesweeperState {
    pub mines: [bool; 20],
    pub revealed: [bool; 20],
    pub flagged: [bool; 20],
    pub flag_mode: bool,
    pub mine_count: usize,
    pub safe_revealed: usize,
    pub hit_mine: Option<usize>,
    pub cashed_out: bool,
}

impl MinesweeperState {
    pub fn new(mine_count: usize) -> Self {
        let mut mines = [false; 20];
        let mut indices: Vec<usize> = (0..20).collect();
        {
            let mut rng = rand::rng();
            indices.shuffle(&mut rng);
        }
        for &i in indices.iter().take(mine_count.clamp(2, 8)) {
            mines[i] = true;
        }
        Self {
            mines,
            revealed: [false; 20],
            flagged: [false; 20],
            flag_mode: false,
            mine_count: mine_count.clamp(2, 8),
            safe_revealed: 0,
            hit_mine: None,
            cashed_out: false,
        }
    }

    pub fn multiplier(&self) -> f64 {
        if self.safe_revealed == 0 {
            return 1.0;
        }
        let risk_factor = 1.0 + (self.mine_count as f64 * 0.06);
        (1.0 + (self.safe_revealed as f64 * 0.18 * risk_factor)).min(8.5)
    }

    fn adjacent_mines(&self, idx: usize) -> u8 {
        let r = (idx / 5) as isize;
        let c = (idx % 5) as isize;
        let mut count = 0u8;
        for dr in -1..=1 {
            for dc in -1..=1 {
                if dr == 0 && dc == 0 {
                    continue;
                }
                let nr = r + dr;
                let nc = c + dc;
                if (0..4).contains(&nr) && (0..5).contains(&nc) {
                    let nidx = (nr as usize) * 5 + (nc as usize);
                    if self.mines[nidx] {
                        count += 1;
                    }
                }
            }
        }
        count
    }

    fn flood_reveal(&mut self, start: usize) {
        let mut queue = VecDeque::new();
        queue.push_back(start);
        while let Some(idx) = queue.pop_front() {
            if self.revealed[idx] || self.mines[idx] || self.flagged[idx] {
                continue;
            }
            self.revealed[idx] = true;
            self.safe_revealed += 1;
            if self.adjacent_mines(idx) == 0 {
                let r = (idx / 5) as isize;
                let c = (idx % 5) as isize;
                for dr in -1..=1 {
                    for dc in -1..=1 {
                        let nr = r + dr;
                        let nc = c + dc;
                        if (0..4).contains(&nr) && (0..5).contains(&nc) {
                            let nidx = (nr as usize) * 5 + (nc as usize);
                            if !self.revealed[nidx] && !self.mines[nidx] {
                                queue.push_back(nidx);
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn create_minesweeper(id: String, p1: PlayerInfo, wager: i64, mines: usize) -> GameSession {
    GameSession {
        id,
        game: GameId::Minesweeper,
        owner_id: p1.user_id.clone(),
        players: vec![p1],
        spectators: Default::default(),
        wager,
        settled: false,
        finished: false,
        created_at: crate::utils::now_unix(),
        last_rewards: HashMap::new(),
        guild_id: None,
        rewarded_levels: HashSet::new(),
        lang: crate::utils::Lang::En,
        state: GameState::Minesweeper(MinesweeperState::new(mines)),
    }
}

pub async fn handle_minesweeper_action(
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

    if action == "flag" {
        if let GameState::Minesweeper(st) = &mut session.state {
            st.flag_mode = !st.flag_mode;
        }
        return Ok(());
    }

    if action == "cashout" {
        let (safe, mult) = {
            let GameState::Minesweeper(st) = &mut session.state else {
                return Err(VexoraError::SessionEnded);
            };
            if st.safe_revealed == 0 {
                return Err(VexoraError::Validation(
                    "Buka minimal 1 kotak aman sebelum Cash Out!".into(),
                ));
            }
            st.cashed_out = true;
            (st.safe_revealed, st.multiplier())
        };
        let reward = if session.wager > 0 {
            ((session.wager as f64) * mult).round() as i64
        } else {
            (safe as i64) * 20
        };
        settle_solo(db, session, GameOutcome::Win, reward, None, safe as i64).await?;
        return Ok(());
    }

    let idx: usize = action
        .parse()
        .map_err(|_| VexoraError::Validation("Indeks kotak tidak valid.".into()))?;
    if idx >= 20 {
        return Err(VexoraError::Validation("Kotak di luar jangkauan.".into()));
    }

    let (hit, cleared, safe, mult) = {
        let GameState::Minesweeper(st) = &mut session.state else {
            return Err(VexoraError::SessionEnded);
        };
        if st.revealed[idx] {
            return Ok(());
        }
        if st.flag_mode {
            st.flagged[idx] = !st.flagged[idx];
            return Ok(());
        }
        if st.flagged[idx] {
            return Err(VexoraError::Validation(
                "Kotak ditandai 🚩. Matikan Flag Mode atau hapus bendera dulu.".into(),
            ));
        }
        if st.mines[idx] {
            st.hit_mine = Some(idx);
            (true, false, st.safe_revealed, st.multiplier())
        } else {
            st.flood_reveal(idx);
            let target_safe = 20 - st.mine_count;
            let cleared = st.safe_revealed >= target_safe;
            (false, cleared, st.safe_revealed, st.multiplier())
        }
    };

    if hit {
        settle_solo(db, session, GameOutcome::Loss, 0, None, safe as i64).await?;
    } else if cleared {
        let reward = if session.wager > 0 {
            ((session.wager as f64) * mult * 1.25).round() as i64
        } else {
            180
        };
        settle_solo(db, session, GameOutcome::Win, reward, None, safe as i64).await?;
    }
    Ok(())
}

pub fn render_minesweeper(session: &GameSession) -> Vec<Component> {
    let GameState::Minesweeper(st) = &session.state else {
        return vec![];
    };
    let safe_total = 20 - st.mine_count;
    let status = if st.hit_mine.is_some() {
        "💥 **BOOM!** Kamu menginjak ranjau!".to_string()
    } else if st.cashed_out {
        format!(
            "💰 **CASH OUT!** Aman dengan **{}** kotak terbuka ({:.2}x)!",
            st.safe_revealed,
            st.multiplier()
        )
    } else if session.finished {
        "🏆 **SWEEP SEMPURNA!** Seluruh kotak aman terbuka!".to_string()
    } else {
        format!(
            "💣 Ranjau: **{}** • Aman: **{}/{}** • Multiplier: **{:.2}x** • Mode: **{}**",
            st.mine_count,
            st.safe_revealed,
            safe_total,
            st.multiplier(),
            if st.flag_mode { "🚩 Flag" } else { "⛏️ Reveal" }
        )
    };

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## 💣 Minesweeper — `{}`", session.id),
                format!(
                    "Pemain: **{}** • Taruhan: **{}🪙**\n{status}",
                    session.player_name(&session.owner_id),
                    format_coins(session.wager)
                ),
            ],
            v2_raw_btn(
                format!("g:{}:flag", session.id),
                Some(if st.flag_mode { "Mode: Flag" } else { "Mode: Reveal" }),
                Some(if st.flag_mode { "🚩" } else { "⛏️" }),
                if st.flag_mode {
                    ButtonStyle::Primary
                } else {
                    ButtonStyle::Secondary
                },
                session.finished,
            ),
        ),
        v2_divider(),
    ];

    for r in 0..4 {
        let mut row = Vec::with_capacity(5);
        for c in 0..5 {
            let idx = r * 5 + c;
            let (label, style, disabled) = if st.hit_mine == Some(idx) {
                ("💥".to_string(), ButtonStyle::Danger, true)
            } else if session.finished && st.mines[idx] {
                ("💣".to_string(), ButtonStyle::Danger, true)
            } else if st.revealed[idx] {
                let adj = st.adjacent_mines(idx);
                let txt = if adj == 0 {
                    "·".to_string()
                } else {
                    adj.to_string()
                };
                (txt, ButtonStyle::Success, true)
            } else if st.flagged[idx] {
                ("🚩".to_string(), ButtonStyle::Primary, session.finished)
            } else {
                ("?".to_string(), ButtonStyle::Secondary, session.finished)
            };
            row.push(v2_btn(format!("g:{}:{idx}", session.id), label, style, disabled));
        }
        children.push(v2_action_row(row));
    }

    if session.finished {
        if let Some(sum) = session.last_rewards.get(&session.owner_id) {
            children.push(v2_text(format_reward_block_lang(sum, session.lang)));
        }
        children.push(v2_action_row(rematch_and_menu_buttons(session)));
    } else {
        children.push(v2_action_row(vec![v2_btn(
            format!("g:{}:cashout", session.id),
            format!("💰 Cash Out ({:.2}x)", st.multiplier()),
            ButtonStyle::Success,
            st.safe_revealed == 0,
        )]));
    }

    let accent = if st.hit_mine.is_some() {
        COLOR_DANGER
    } else if session.finished {
        COLOR_SUCCESS
    } else {
        COLOR_BLUE
    };
    vec![v2_container(accent, children)]
}

// ============================================================================
// 6. CONNECT FOUR (7x6 Board + Tactical AI / PvP)
// ============================================================================

#[derive(Debug)]
pub struct ConnectFourState {
    pub grid: [[u8; 7]; 6], // 0 = empty, 1 = 🔴 (p0), 2 = 🟡 (p1/AI)
    pub turn_idx: usize,
    pub vs_ai: bool,
    pub winner: Option<u8>,
}

impl ConnectFourState {
    pub fn new(vs_ai: bool) -> Self {
        Self {
            grid: [[0; 7]; 6],
            turn_idx: 0,
            vs_ai,
            winner: None,
        }
    }

    fn drop_disc(&mut self, col: usize, player: u8) -> Option<usize> {
        for r in (0..6).rev() {
            if self.grid[r][col] == 0 {
                self.grid[r][col] = player;
                return Some(r);
            }
        }
        None
    }

    fn check_winner(&self) -> Option<u8> {
        for r in 0..6 {
            for c in 0..7 {
                let p = self.grid[r][c];
                if p == 0 {
                    continue;
                }
                if c + 3 < 7 && (0..4).all(|k| self.grid[r][c + k] == p) {
                    return Some(p);
                }
                if r + 3 < 6 && (0..4).all(|k| self.grid[r + k][c] == p) {
                    return Some(p);
                }
                if r + 3 < 6 && c + 3 < 7 && (0..4).all(|k| self.grid[r + k][c + k] == p) {
                    return Some(p);
                }
                if r >= 3 && c + 3 < 7 && (0..4).all(|k| self.grid[r - k][c + k] == p) {
                    return Some(p);
                }
            }
        }
        if (0..7).all(|c| self.grid[0][c] != 0) {
            return Some(0);
        }
        None
    }

    fn ai_pick(&self) -> Option<usize> {
        let valid: Vec<usize> = (0..7).filter(|&c| self.grid[0][c] == 0).collect();
        if valid.is_empty() {
            return None;
        }
        // Win if possible
        for &c in &valid {
            let mut copy = ConnectFourState {
                grid: self.grid,
                turn_idx: self.turn_idx,
                vs_ai: self.vs_ai,
                winner: None,
            };
            copy.drop_disc(c, 2);
            if copy.check_winner() == Some(2) {
                return Some(c);
            }
        }
        // Block opponent
        for &c in &valid {
            let mut copy = ConnectFourState {
                grid: self.grid,
                turn_idx: self.turn_idx,
                vs_ai: self.vs_ai,
                winner: None,
            };
            copy.drop_disc(c, 1);
            if copy.check_winner() == Some(1) {
                return Some(c);
            }
        }
        if valid.contains(&3) {
            return Some(3);
        }
        let mut rng = rand::rng();
        Some(valid[rng.random_range(0..valid.len())])
    }
}

pub fn create_connect4(
    id: String,
    p1: PlayerInfo,
    p2: Option<PlayerInfo>,
    wager: i64,
) -> GameSession {
    let vs_ai = p2.is_none();
    let mut players = vec![p1.clone()];
    if let Some(opp) = p2 {
        players.push(opp);
    } else {
        players.push(PlayerInfo {
            user_id: "BOT_AI".into(),
            name: "Vexora AI".into(),
        });
    }
    GameSession {
        id,
        game: GameId::ConnectFour,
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
        state: GameState::ConnectFour(ConnectFourState::new(vs_ai)),
    }
}

pub async fn handle_connect4_action(
    db: &Database,
    session: &mut GameSession,
    user_id: &str,
    action: &str,
) -> VexoraResult<()> {
    if session.finished {
        return Err(VexoraError::SessionEnded);
    }
    let col: usize = action
        .parse()
        .map_err(|_| VexoraError::Validation("Kolom tidak valid.".into()))?;
    if col >= 7 {
        return Err(VexoraError::Validation("Kolom harus 0-6.".into()));
    }

    let (vs_ai, expected_id, mark) = {
        let GameState::ConnectFour(st) = &session.state else {
            return Err(VexoraError::SessionEnded);
        };
        if st.grid[0][col] != 0 {
            return Err(VexoraError::Validation("Kolom ini sudah penuh!".into()));
        }
        (
            st.vs_ai,
            session.players[st.turn_idx].user_id.clone(),
            (st.turn_idx + 1) as u8,
        )
    };
    if user_id != expected_id {
        return Err(VexoraError::UnauthorizedAction);
    }

    let winner = {
        let GameState::ConnectFour(st) = &mut session.state else {
            return Err(VexoraError::SessionEnded);
        };
        st.drop_disc(col, mark);
        let mut w = st.check_winner();
        if w.is_none() && vs_ai {
            if let Some(ai_col) = st.ai_pick() {
                st.drop_disc(ai_col, 2);
                w = st.check_winner();
            }
        } else if w.is_none() {
            st.turn_idx = 1 - st.turn_idx;
        }
        st.winner = w;
        w
    };

    if let Some(w) = winner {
        if vs_ai {
            let outcome = match w {
                1 => GameOutcome::Win,
                2 => GameOutcome::Loss,
                _ => GameOutcome::Draw,
            };
            let coins = match outcome {
                GameOutcome::Win => (session.wager * 2) + 150,
                GameOutcome::Draw => session.wager + 40,
                GameOutcome::Loss => 0,
            };
            settle_solo(db, session, outcome, coins, None, i64::from(w == 1)).await?;
        } else {
            let mut scores = HashMap::new();
            let winners = match w {
                1 => {
                    scores.insert(session.players[0].user_id.clone(), 1);
                    vec![session.players[0].user_id.clone()]
                }
                2 => {
                    scores.insert(session.players[1].user_id.clone(), 1);
                    vec![session.players[1].user_id.clone()]
                }
                _ => Vec::new(),
            };
            settle_multiplayer(db, session, &winners, w == 0, &scores).await?;
        }
    }
    Ok(())
}

pub fn render_connect4(session: &GameSession) -> Vec<Component> {
    let GameState::ConnectFour(st) = &session.state else {
        return vec![];
    };
    let mut board_lines = Vec::with_capacity(7);
    for r in 0..6 {
        let line: String = (0..7)
            .map(|c| match st.grid[r][c] {
                1 => "🔴",
                2 => "🟡",
                _ => "⚫",
            })
            .collect::<Vec<_>>()
            .join(" ");
        board_lines.push(line);
    }
    board_lines.push("1️⃣ 2️⃣ 3️⃣ 4️⃣ 5️⃣ 6️⃣ 7️⃣".to_string());

    let p1 = &session.players[0];
    let p2 = &session.players[1];
    let status = match st.winner {
        Some(1) => format!("🏆 **{} (🔴)** meraih 4-in-a-row!", p1.name),
        Some(2) => format!("🏆 **{} (🟡)** meraih 4-in-a-row!", p2.name),
        Some(_) => "🤝 **Seri!** Papan penuh.".to_string(),
        None => {
            let cur = &session.players[st.turn_idx];
            let sym = if st.turn_idx == 0 { "🔴" } else { "🟡" };
            format!("🎯 Giliran: **{}** ({sym})", cur.name)
        }
    };

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## 🔴 Connect Four — `{}`", session.id),
                format!(
                    "**{}** (🔴) vs **{}** (🟡)  •  Taruhan: **{}🪙**\n{status}",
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
        v2_text(board_lines.join("\n")),
        v2_action_row(
            (0..4)
                .map(|c| {
                    v2_btn(
                        format!("g:{}:{c}", session.id),
                        format!("Col {}", c + 1),
                        ButtonStyle::Primary,
                        session.finished || st.grid[0][c] != 0,
                    )
                })
                .collect(),
        ),
        v2_action_row(
            (4..7)
                .map(|c| {
                    v2_btn(
                        format!("g:{}:{c}", session.id),
                        format!("Col {}", c + 1),
                        ButtonStyle::Primary,
                        session.finished || st.grid[0][c] != 0,
                    )
                })
                .collect(),
        ),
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

    let accent = if session.finished { COLOR_PURPLE } else { COLOR_BLUE };
    vec![v2_container(accent, children)]
}

// ============================================================================
// 14. MEMORY MATCH (4x4 Emoji Card Pairs)
// ============================================================================

#[derive(Debug)]
pub struct MemoryState {
    pub cards: [&'static str; 16],
    pub matched: [bool; 16],
    pub flipped: Vec<usize>,
    pub moves: usize,
    pub pairs_found: usize,
}

impl MemoryState {
    pub fn new() -> Self {
        const PAIRS: [&str; 8] = ["🐉", "⚡", "💎", "🚀", "🎯", "🔥", "👑", "🌀"];
        let mut cards = [""; 16];
        for (i, &p) in PAIRS.iter().enumerate() {
            cards[i * 2] = p;
            cards[i * 2 + 1] = p;
        }
        {
            let mut rng = rand::rng();
            cards.shuffle(&mut rng);
        }
        Self {
            cards,
            matched: [false; 16],
            flipped: Vec::new(),
            moves: 0,
            pairs_found: 0,
        }
    }
}

pub fn create_memory(id: String, p1: PlayerInfo) -> GameSession {
    GameSession {
        id,
        game: GameId::MemoryMatch,
        owner_id: p1.user_id.clone(),
        players: vec![p1],
        spectators: Default::default(),
        wager: 0,
        settled: false,
        finished: false,
        created_at: crate::utils::now_unix(),
        last_rewards: HashMap::new(),
        guild_id: None,
        rewarded_levels: HashSet::new(),
        lang: crate::utils::Lang::En,
        state: GameState::MemoryMatch(MemoryState::new()),
    }
}

pub async fn handle_memory_action(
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
    if action == "quit" {
        let pairs = if let GameState::MemoryMatch(st) = &session.state {
            st.pairs_found as i64
        } else {
            0
        };
        settle_solo(db, session, GameOutcome::Loss, 0, None, pairs).await?;
        return Ok(());
    }

    let idx: usize = action
        .parse()
        .map_err(|_| VexoraError::Validation("Posisi kartu tidak valid.".into()))?;
    if idx >= 16 {
        return Err(VexoraError::Validation("Posisi kartu di luar papan.".into()));
    }

    let (won, moves) = {
        let GameState::MemoryMatch(st) = &mut session.state else {
            return Err(VexoraError::SessionEnded);
        };
        if st.matched[idx] {
            return Ok(());
        }
        if st.flipped.len() == 2 {
            // Reset previous unmatched pair before flipping new card
            st.flipped.clear();
        }
        if st.flipped.contains(&idx) {
            return Ok(());
        }
        st.flipped.push(idx);
        if st.flipped.len() == 2 {
            st.moves += 1;
            let a = st.flipped[0];
            let b = st.flipped[1];
            if st.cards[a] == st.cards[b] {
                st.matched[a] = true;
                st.matched[b] = true;
                st.pairs_found += 1;
                st.flipped.clear();
            }
        }
        (st.pairs_found >= 8, st.moves)
    };

    if won {
        let efficiency_bonus = (24usize.saturating_sub(moves) as i64) * 10;
        let coins = 140 + efficiency_bonus;
        settle_solo(
            db,
            session,
            GameOutcome::Win,
            coins,
            None,
            (100 - moves as i64).max(10),
        )
        .await?;
    }
    Ok(())
}

pub fn render_memory(session: &GameSession) -> Vec<Component> {
    let GameState::MemoryMatch(st) = &session.state else {
        return vec![];
    };
    let status = if session.finished && st.pairs_found >= 8 {
        format!("🏆 **Semua 8 Pasang Cocok!** Total langkah: **{}**", st.moves)
    } else if session.finished {
        format!("🏳️ Permainan dihentikan ({}/8 pasang).", st.pairs_found)
    } else {
        format!(
            "🧩 Pasangan: **{}/8**  •  Langkah: **{}**",
            st.pairs_found, st.moves
        )
    };

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## 🧩 Memory Match — `{}`", session.id),
                format!("Pemain: **{}**\n{status}", session.player_name(&session.owner_id)),
            ],
            v2_raw_btn(
                format!("g:{}:quit", session.id),
                Some("Menyerah"),
                Some("🏳️"),
                ButtonStyle::Danger,
                session.finished,
            ),
        ),
        v2_divider(),
    ];

    for r in 0..4 {
        let mut row = Vec::with_capacity(4);
        for c in 0..4 {
            let idx = r * 4 + c;
            let is_open = st.matched[idx] || st.flipped.contains(&idx);
            let (label, style, disabled) = if st.matched[idx] {
                (st.cards[idx], ButtonStyle::Success, true)
            } else if st.flipped.contains(&idx) {
                (st.cards[idx], ButtonStyle::Primary, session.finished)
            } else {
                ("❔", ButtonStyle::Secondary, session.finished)
            };
            let _ = is_open;
            row.push(v2_btn(format!("g:{}:{idx}", session.id), label, style, disabled));
        }
        children.push(v2_action_row(row));
    }

    if session.finished {
        if let Some(sum) = session.last_rewards.get(&session.owner_id) {
            children.push(v2_text(format_reward_block_lang(sum, session.lang)));
        }
        children.push(v2_action_row(rematch_and_menu_buttons(session)));
    }

    let accent = if session.finished && st.pairs_found >= 8 {
        COLOR_SUCCESS
    } else {
        COLOR_BLUE
    };
    vec![v2_container(accent, children)]
}
