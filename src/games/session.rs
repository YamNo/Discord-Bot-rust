use crate::database::Database;
use crate::economy::EconomyService;
use crate::leveling::LevelingService;
use crate::models::{GameId, GameOutcome, GameRewardSummary, VexoraError, VexoraResult};
use crate::premium::PremiumService;
use crate::progression::{BattlePassService, QuestService};
use crate::utils::formatting::{format_coins, generate_room_code, now_unix};
use crate::utils::theme::{COLOR_BLUE, COLOR_PURPLE, v2_btn, v2_text};
use crate::utils::{Lang, tr};
use dashmap::DashMap;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::Mutex;
use twilight_model::channel::message::component::{ButtonStyle, Component};

use super::{arcade, board, casino, social, word_quiz};

#[derive(Clone, Debug)]
pub struct PlayerInfo {
    pub user_id: String,
    pub name: String,
}

#[derive(Debug)]
pub enum GameState {
    TicTacToe(board::TicTacToeState),
    Rps(casino::RpsState),
    Wordle(word_quiz::WordleState),
    Hangman(word_quiz::HangmanState),
    Minesweeper(board::MinesweeperState),
    ConnectFour(board::ConnectFourState),
    Blackjack(casino::BlackjackState),
    QuizBattle(word_quiz::QuizBattleState),
    Trivia(word_quiz::TriviaState),
    MathBattle(word_quiz::MathBattleState),
    Bingo(arcade::BingoState),
    Werewolf(social::WerewolfState),
    Mafia(social::MafiaState),
    MemoryMatch(board::MemoryState),
    NumberGuess(arcade::NumberGuessState),
    ReactionTest(arcade::ReactionState),
    Fishing(arcade::FishingState),
    Mining(arcade::MiningState),
    SlotMachine(casino::SlotsState),
    CoinFlip(casino::CoinFlipState),
    DiceRoll(casino::DiceState),
}

#[derive(Debug)]
pub struct GameSession {
    pub id: String,
    pub game: GameId,
    pub owner_id: String,
    pub players: Vec<PlayerInfo>,
    pub spectators: HashSet<String>,
    pub wager: i64,
    pub settled: bool,
    pub finished: bool,
    pub created_at: i64,
    pub last_rewards: HashMap<String, GameRewardSummary>,
    pub lang: Lang,
    pub guild_id: Option<String>,
    pub rewarded_levels: HashSet<String>,
    pub state: GameState,
}

impl GameSession {
    pub fn is_participant(&self, user_id: &str) -> bool {
        self.players.iter().any(|p| p.user_id == user_id)
    }

    pub fn player_name(&self, user_id: &str) -> String {
        self.players
            .iter()
            .find(|p| p.user_id == user_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| format!("<@{user_id}>"))
    }
}

#[derive(Debug, Default)]
pub struct GameManager {
    pub sessions: DashMap<String, Arc<Mutex<GameSession>>>,
}

impl GameManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_session(&self, session: GameSession) -> Arc<Mutex<GameSession>> {
        // Light cleanup of sessions older than 2 hours
        if self.sessions.len() > 500 {
            let cutoff = now_unix() - 7200;
            self.sessions
                .retain(|_, arc| arc.try_lock().map(|s| s.created_at >= cutoff).unwrap_or(true));
        }
        let id = session.id.clone();
        let arc = Arc::new(Mutex::new(session));
        self.sessions.insert(id, Arc::clone(&arc));
        arc
    }

    pub fn get_session(&self, session_id: &str) -> VexoraResult<Arc<Mutex<GameSession>>> {
        self.sessions
            .get(session_id)
            .map(|e| Arc::clone(e.value()))
            .ok_or(VexoraError::SessionEnded)
    }

    pub fn new_id(&self) -> String {
        let mut id = generate_room_code();
        while self.sessions.contains_key(&id) {
            id = generate_room_code();
        }
        id
    }
}

/// Settles solo game result cleanly once (`session.settled` guard prevents double rewards).
pub async fn settle_solo(
    db: &Database,
    session: &mut GameSession,
    outcome: GameOutcome,
    coins_delta: i64,
    xp_override: Option<i64>,
    score: i64,
) -> VexoraResult<GameRewardSummary> {
    if session.settled {
        if let Some(prev) = session.last_rewards.get(&session.owner_id) {
            return Ok(prev.clone());
        }
    }
    session.settled = true;
    session.finished = true;

    let (base_c, base_x) = session.game.base_rewards();
    let xp = xp_override.unwrap_or(match outcome {
        GameOutcome::Win => base_x,
        GameOutcome::Draw => base_x / 2,
        GameOutcome::Loss => (base_x / 4).max(8),
    });
    let final_coins = if coins_delta == i64::MIN {
        match outcome {
            GameOutcome::Win => base_c,
            GameOutcome::Draw => base_c / 3,
            GameOutcome::Loss => 0,
        }
    } else {
        coins_delta
    };

    let (xp_mult, economy_mult) = db.server_reward_multipliers(session.guild_id.as_deref()).await;
    let (prem_xp_mult, prem_coin_mult) =
        PremiumService::reward_multipliers_for(db, session.guild_id.as_deref(), &session.owner_id).await;
    let scaled_coins =
        ((final_coins as f64) * economy_mult * prem_coin_mult).round().max(0.0) as i64;
    let scaled_xp = ((xp as f64) * xp_mult * prem_xp_mult).round().max(0.0) as i64;

    let summary = LevelingService::record_game_result(
        db,
        &session.owner_id,
        session.game,
        outcome,
        scaled_coins,
        scaled_xp,
        score,
    )
    .await?;

    track_game_progression(db, &session.owner_id, outcome, summary.coins_delta, false).await;

    let players_json = serde_json::to_string(
        &session
            .players
            .iter()
            .map(|p| p.user_id.as_str())
            .collect::<Vec<_>>(),
    )
    .unwrap_or_else(|_| "[]".into());

    let winner = if outcome == GameOutcome::Win {
        Some(session.owner_id.as_str())
    } else {
        None
    };
    let _ = db
        .record_match(
            session.game.as_str(),
            "solo",
            winner,
            &players_json,
            session.wager,
        )
        .await;

    session
        .last_rewards
        .insert(session.owner_id.clone(), summary.clone());
    Ok(summary)
}

/// Advances daily/weekly quests and season Battle Pass EXP after a completed mini-game.
async fn track_game_progression(
    db: &Database,
    user_id: &str,
    outcome: GameOutcome,
    coins_delta: i64,
    is_multiplayer: bool,
) {
    let _ = QuestService::advance(db, user_id, "d_play_3", 1).await;
    if outcome == GameOutcome::Win {
        let _ = QuestService::advance(db, user_id, "d_win_2", 1).await;
        let _ = QuestService::advance(db, user_id, "w_win_20", 1).await;
    }
    if coins_delta > 0 {
        let _ = QuestService::advance(db, user_id, "d_earn_500", coins_delta).await;
    }
    if is_multiplayer {
        let _ = QuestService::advance(db, user_id, "d_mp_1", 1).await;
    }
    let bp_exp = match outcome {
        GameOutcome::Win => 25,
        GameOutcome::Draw => 15,
        GameOutcome::Loss => 10,
    };
    let _ = BattlePassService::add_exp(db, user_id, bp_exp).await;
}

/// Settles a multiplayer match atomically across all human participants.
pub async fn settle_multiplayer(
    db: &Database,
    session: &mut GameSession,
    winners: &[String],
    draw: bool,
    scores: &HashMap<String, i64>,
) -> VexoraResult<HashMap<String, GameRewardSummary>> {
    if session.settled {
        return Ok(session.last_rewards.clone());
    }
    session.settled = true;
    session.finished = true;

    let (base_c, base_x) = session.game.base_rewards();
    let total_pot = session.wager.saturating_mul(session.players.len() as i64);
    let (xp_mult, economy_mult) = db.server_reward_multipliers(session.guild_id.as_deref()).await;
    let mut results = HashMap::new();

    for p in &session.players {
        if p.user_id.starts_with("BOT_") {
            continue;
        }
        let is_win = !draw && winners.contains(&p.user_id);
        let outcome = if draw {
            GameOutcome::Draw
        } else if is_win {
            GameOutcome::Win
        } else {
            GameOutcome::Loss
        };

        let coins = if draw {
            session.wager + (base_c / 3)
        } else if is_win {
            let pot_share = if !winners.is_empty() && total_pot > 0 {
                total_pot / winners.len() as i64
            } else {
                0
            };
            pot_share + base_c
        } else {
            0
        };

        let xp = match outcome {
            GameOutcome::Win => base_x + 20,
            GameOutcome::Draw => (base_x / 2) + 10,
            GameOutcome::Loss => (base_x / 3).max(10),
        };
        let sc = scores.get(&p.user_id).copied().unwrap_or(0);
        let (prem_xp_mult, prem_coin_mult) =
            PremiumService::reward_multipliers_for(db, session.guild_id.as_deref(), &p.user_id).await;
        let scaled_coins =
            ((coins as f64) * economy_mult * prem_coin_mult).round().max(0.0) as i64;
        let scaled_xp = ((xp as f64) * xp_mult * prem_xp_mult).round().max(0.0) as i64;

        let sum = LevelingService::record_game_result(
            db,
            &p.user_id,
            session.game,
            outcome,
            scaled_coins,
            scaled_xp,
            sc,
        )
        .await?;
        track_game_progression(db, &p.user_id, outcome, sum.coins_delta, true).await;
        results.insert(p.user_id.clone(), sum);
    }

    let players_json = serde_json::to_string(
        &session
            .players
            .iter()
            .map(|p| p.user_id.as_str())
            .collect::<Vec<_>>(),
    )
    .unwrap_or_else(|_| "[]".into());
    let winner_str = if draw {
        None
    } else {
        winners.first().map(String::as_str)
    };
    let _ = db
        .record_match(
            session.game.as_str(),
            "multiplayer",
            winner_str,
            &players_json,
            session.wager,
        )
        .await;

    session.last_rewards = results.clone();
    Ok(results)
}

/// Validates and escrows wager for solo or multiplayer start.
pub async fn escrow_if_needed(db: &Database, user_id: &str, wager: i64, game: GameId) -> VexoraResult<()> {
    if wager > 0 && !user_id.starts_with("BOT_") {
        EconomyService::escrow_bet(db, user_id, wager, game.as_str()).await?;
    }
    Ok(())
}

pub fn spectator_footer_text(session: &GameSession) -> String {
    if session.spectators.is_empty() {
        tr(session.lang, "👁️ 0 Spectators", "👁️ 0 Spectator").to_string()
    } else {
        match session.lang {
            Lang::En => format!("👁️ {} Spectator(s) watching", session.spectators.len()),
            Lang::Id => format!("👁️ {} Spectator menonton", session.spectators.len()),
        }
    }
}

pub fn rematch_and_menu_buttons(session: &GameSession) -> Vec<Component> {
    let mut btns = vec![
        v2_btn(
            format!("game:replay:{}", session.game.as_str()),
            tr(session.lang, "🔄 Play Again", "🔄 Main Lagi"),
            ButtonStyle::Primary,
            false,
        ),
        v2_btn(
            "nav:games",
            tr(session.lang, "🎮 Pick Game", "🎮 Pilih Game"),
            ButtonStyle::Secondary,
            false,
        ),
    ];
    if session.wager > 0 {
        btns.push(v2_btn(
            "nav:balance",
            format!("💰 {}: {}", tr(session.lang, "Wager", "Taruhan"), format_coins(session.wager)),
            ButtonStyle::Secondary,
            false,
        ));
    }
    btns
}

pub fn header_accent(finished: bool, is_multi: bool) -> u32 {
    if finished {
        COLOR_PURPLE
    } else if is_multi {
        COLOR_PURPLE
    } else {
        COLOR_BLUE
    }
}

pub fn multi_summary_text(session: &GameSession) -> Component {
    let mut lines = Vec::new();
    for p in &session.players {
        if let Some(sum) = session.last_rewards.get(&p.user_id) {
            let sign = if sum.coins_delta >= 0 { "+" } else { "" };
            let lvl = sum
                .leveled_up_to
                .map(|l| format!(" 🎊 **LVL {l}!**"))
                .unwrap_or_default();
            lines.push(format!(
                "• **{}**: {}{}🪙 • +{} XP{}",
                p.name,
                sign,
                format_coins(sum.coins_delta),
                format_coins(sum.xp_gained),
                lvl
            ));
        }
    }
    if lines.is_empty() {
        v2_text(tr(session.lang, "Match finished.", "Pertandingan selesai."))
    } else {
        v2_text(lines.join("\n"))
    }
}
