pub mod arcade;
pub mod board;
pub mod casino;
pub mod session;
pub mod social;
pub mod word_quiz;

use crate::database::Database;
use crate::models::{GameId, VexoraError, VexoraResult};
use crate::utils::theme::{
    COLOR_BLUE, v2_action_row, v2_container, v2_ephemeral, v2_modal, v2_select_option,
    v2_select_text, v2_text,
};
use session::{GameManager, GameSession, GameState, PlayerInfo, escrow_if_needed};
use twilight_model::{
    channel::message::component::{Component, TextInputStyle},
    http::interaction::InteractionResponse,
};

pub enum DispatchResult {
    UpdateBoard(Vec<Component>),
    Ephemeral(InteractionResponse),
    Modal(InteractionResponse),
    /// Triggers Reaction Test background green-light wakeup.
    SpawnReactionTimer,
}

/// Launches any of the 21 mini-games in solo mode (escrows wager if applicable).
pub async fn launch_solo_game(
    db: &Database,
    games: &GameManager,
    game: GameId,
    player: PlayerInfo,
    wager: i64,
    guild_id: Option<String>,
) -> VexoraResult<String> {
    if wager > 0 {
        if !game.supports_wager() {
            return Err(VexoraError::Validation(format!(
                "**{}** tidak menggunakan taruhan coin.",
                game.display_name()
            )));
        }
        escrow_if_needed(db, &player.user_id, wager, game).await?;
    }

    let id = games.new_id();
    let mut session = match game {
        GameId::TicTacToe => board::create_tictactoe(id.clone(), player, None, wager),
        GameId::Rps => casino::create_rps(id.clone(), player, None, wager),
        GameId::Wordle => word_quiz::create_wordle(id.clone(), player),
        GameId::Hangman => word_quiz::create_hangman(id.clone(), player),
        GameId::Minesweeper => board::create_minesweeper(id.clone(), player, wager, 4),
        GameId::ConnectFour => board::create_connect4(id.clone(), player, None, wager),
        GameId::Blackjack => casino::create_blackjack(db, id.clone(), player, wager).await?,
        GameId::QuizBattle => word_quiz::create_quiz_battle(id.clone(), vec![player], wager),
        GameId::Trivia => word_quiz::create_trivia(id.clone(), player),
        GameId::MathBattle => word_quiz::create_math_battle(id.clone(), vec![player], wager),
        GameId::Bingo => arcade::create_bingo(id.clone(), vec![player], wager),
        GameId::Werewolf => {
            social::create_social_game(social::SocialKind::Werewolf, id.clone(), vec![player], wager)
        }
        GameId::Mafia => {
            social::create_social_game(social::SocialKind::Mafia, id.clone(), vec![player], wager)
        }
        GameId::MemoryMatch => board::create_memory(id.clone(), player),
        GameId::NumberGuess => arcade::create_number_guess(id.clone(), player, 100),
        GameId::ReactionTest => arcade::create_reaction(id.clone(), player),
        GameId::Fishing => arcade::create_fishing(db, id.clone(), player).await?,
        GameId::Mining => arcade::create_mining(db, id.clone(), player).await?,
        GameId::SlotMachine => casino::create_slots(db, id.clone(), player, wager).await?,
        GameId::CoinFlip => casino::create_coinflip(id.clone(), player, None, wager),
        GameId::DiceRoll => casino::create_dice(id.clone(), player, None, wager),
    };
    session.guild_id = guild_id;

    games.insert_session(session);
    Ok(id)
}

/// Launches a multiplayer game from a Lobby, Matchmaking pair, or 1v1 Challenge.
pub async fn launch_multiplayer_game(
    db: &Database,
    games: &GameManager,
    game: GameId,
    players: Vec<PlayerInfo>,
    wager: i64,
    guild_id: Option<String>,
) -> VexoraResult<String> {
    if !game.supports_multiplayer() {
        return Err(VexoraError::Validation(format!(
            "**{}** adalah game solo.",
            game.display_name()
        )));
    }
    if players.len() < 2 && !matches!(game, GameId::Werewolf | GameId::Mafia | GameId::Bingo) {
        return Err(VexoraError::Validation(
            "Butuh minimal 2 pemain untuk mode multiplayer.".into(),
        ));
    }

    if wager > 0 {
        for (idx, p) in players.iter().enumerate() {
            if let Err(err) = escrow_if_needed(db, &p.user_id, wager, game).await {
                // Refund prior escrowed players atomically on failure
                for prev in players.iter().take(idx) {
                    let _ = crate::economy::EconomyService::credit_coins(
                        db,
                        &prev.user_id,
                        wager,
                        "refund",
                        Some(game.as_str()),
                    )
                    .await;
                }
                return Err(err);
            }
        }
    }

    let id = games.new_id();
    let p1 = players[0].clone();
    let p2 = players.get(1).cloned();
    let mut session = match game {
        GameId::TicTacToe => board::create_tictactoe(id.clone(), p1, p2, wager),
        GameId::Rps => casino::create_rps(id.clone(), p1, p2, wager),
        GameId::ConnectFour => board::create_connect4(id.clone(), p1, p2, wager),
        GameId::QuizBattle => word_quiz::create_quiz_battle(id.clone(), players, wager),
        GameId::MathBattle => word_quiz::create_math_battle(id.clone(), players, wager),
        GameId::Bingo => arcade::create_bingo(id.clone(), players, wager),
        GameId::Werewolf => {
            social::create_social_game(social::SocialKind::Werewolf, id.clone(), players, wager)
        }
        GameId::Mafia => {
            social::create_social_game(social::SocialKind::Mafia, id.clone(), players, wager)
        }
        GameId::CoinFlip => casino::create_coinflip(id.clone(), p1, p2, wager),
        GameId::DiceRoll => casino::create_dice(id.clone(), p1, p2, wager),
        _ => return Err(VexoraError::Validation("Game tidak mendukung multiplayer.".into())),
    };
    session.guild_id = guild_id;

    games.insert_session(session);
    Ok(id)
}

pub fn render_session(session: &GameSession) -> Vec<Component> {
    match &session.state {
        GameState::TicTacToe(_) => board::render_tictactoe(session),
        GameState::Rps(_) => casino::render_rps(session),
        GameState::Wordle(_) => word_quiz::render_wordle(session),
        GameState::Hangman(_) => word_quiz::render_hangman(session),
        GameState::Minesweeper(_) => board::render_minesweeper(session),
        GameState::ConnectFour(_) => board::render_connect4(session),
        GameState::Blackjack(_) => casino::render_blackjack(session),
        GameState::QuizBattle(_) => word_quiz::render_quiz_battle(session),
        GameState::Trivia(_) => word_quiz::render_trivia(session),
        GameState::MathBattle(_) => word_quiz::render_math_battle(session),
        GameState::Bingo(_) => arcade::render_bingo(session),
        GameState::Werewolf(_) | GameState::Mafia(_) => social::render_social(session),
        GameState::MemoryMatch(_) => board::render_memory(session),
        GameState::NumberGuess(_) => arcade::render_number_guess(session),
        GameState::ReactionTest(_) => arcade::render_reaction(session),
        GameState::Fishing(_) => arcade::render_fishing(session),
        GameState::Mining(_) => arcade::render_mining(session),
        GameState::SlotMachine(_) => casino::render_slots(session),
        GameState::CoinFlip(_) => casino::render_coinflip(session),
        GameState::DiceRoll(_) => casino::render_dice(session),
    }
}

/// Handles button clicks prefixed with `g:<session_id>:<action>`.
pub async fn handle_button(
    db: &Database,
    session: &mut GameSession,
    user_id: &str,
    action: &str,
) -> VexoraResult<DispatchResult> {
    if action == "spec" {
        if session.is_participant(user_id) {
            return Ok(DispatchResult::Ephemeral(v2_ephemeral(vec![v2_container(
                COLOR_BLUE,
                vec![v2_text("🎮 Kamu adalah peserta aktif di pertandingan ini!")],
            )])));
        }
        let added = if session.spectators.contains(user_id) {
            session.spectators.remove(user_id);
            false
        } else {
            session.spectators.insert(user_id.to_string());
            true
        };
        if session.finished {
            let msg = if added { "👁️ Mode Spectator aktif." } else { "👁️ Keluar dari Spectator." };
            return Ok(DispatchResult::Ephemeral(v2_ephemeral(vec![v2_container(
                COLOR_BLUE,
                vec![v2_text(msg)],
            )])));
        }
        return Ok(DispatchResult::UpdateBoard(render_session(session)));
    }

    // Modal triggers
    if action == "modal" {
        if user_id != session.owner_id {
            return Err(VexoraError::UnauthorizedAction);
        }
        let modal = match &session.state {
            GameState::Wordle(_) => v2_modal(
                format!("gm:{}:wordle", session.id),
                "Wordle — Tebak Kata 5 Huruf",
                vec![(
                    "guess",
                    "Masukkan kata 5 huruf (A-Z)",
                    Some("Contoh: Vexora"),
                    true,
                    5,
                    5,
                    TextInputStyle::Short,
                )],
            ),
            GameState::Hangman(_) => v2_modal(
                format!("gm:{}:hangman", session.id),
                "Hangman — Tebak Kata Penuh",
                vec![(
                    "guess",
                    "Masukkan huruf atau kata penuh",
                    Some("Contoh: VALORANT"),
                    true,
                    1,
                    24,
                    TextInputStyle::Short,
                )],
            ),
            GameState::NumberGuess(st) => v2_modal(
                format!("gm:{}:num", session.id),
                "Number Guessing — Tebak Angka",
                vec![(
                    "guess",
                    "Masukkan angka tebakanmu",
                    Some(&format!("1 - {}", st.max_range)),
                    true,
                    1,
                    5,
                    TextInputStyle::Short,
                )],
            ),
            _ => return Err(VexoraError::Validation("Modal tidak tersedia untuk game ini.".into())),
        };
        return Ok(DispatchResult::Modal(modal));
    }

    match &mut session.state {
        GameState::TicTacToe(_) => {
            board::handle_tictactoe_action(db, session, user_id, action).await?;
        }
        GameState::Minesweeper(_) => {
            board::handle_minesweeper_action(db, session, user_id, action).await?;
        }
        GameState::ConnectFour(_) => {
            board::handle_connect4_action(db, session, user_id, action).await?;
        }
        GameState::MemoryMatch(_) => {
            board::handle_memory_action(db, session, user_id, action).await?;
        }
        GameState::Wordle(_) if action == "quit" => {
            word_quiz::handle_wordle_giveup(db, session, user_id).await?;
        }
        GameState::Hangman(_) if action == "quit" => {
            word_quiz::handle_hangman_action(db, session, user_id, "quit").await?;
        }
        GameState::Trivia(_) => {
            word_quiz::handle_trivia_action(db, session, user_id, action).await?;
        }
        GameState::QuizBattle(_) => {
            word_quiz::handle_quiz_action(db, session, user_id, action).await?;
        }
        GameState::MathBattle(_) => {
            word_quiz::handle_math_action(db, session, user_id, action).await?;
        }
        GameState::Rps(_) => {
            casino::handle_rps_action(db, session, user_id, action).await?;
        }
        GameState::Blackjack(_) => {
            casino::handle_blackjack_action(db, session, user_id, action).await?;
        }
        GameState::CoinFlip(_) => {
            casino::handle_coinflip_action(db, session, user_id, action).await?;
        }
        GameState::DiceRoll(_) => {
            casino::handle_dice_action(db, session, user_id, action).await?;
        }
        GameState::Bingo(st) if action == "mycard" => {
            let card_text = st
                .cards
                .get(user_id)
                .map(|c| c.render_ascii())
                .ok_or(VexoraError::UnauthorizedAction)?;
            return Ok(DispatchResult::Ephemeral(v2_ephemeral(vec![v2_container(
                COLOR_BLUE,
                vec![v2_text(format!("### 🪪 Kartu Bingo Milikmu\n{card_text}"))],
            )])));
        }
        GameState::Bingo(_) => {
            arcade::handle_bingo_action(db, session, user_id, action).await?;
        }
        GameState::NumberGuess(st) if action == "range100" || action == "range500" => {
            if user_id != session.owner_id {
                return Err(VexoraError::UnauthorizedAction);
            }
            let max_r = if action == "range500" { 500 } else { 100 };
            *st = arcade::NumberGuessState::new(max_r);
        }
        GameState::ReactionTest(_) => {
            let spawn_timer =
                arcade::handle_reaction_click(db, session, user_id, action).await?;
            if spawn_timer {
                return Ok(DispatchResult::SpawnReactionTimer);
            }
        }
        GameState::Fishing(_) => {
            arcade::handle_fishing_action(db, session, user_id, action).await?;
        }
        GameState::Mining(_) => {
            arcade::handle_mining_action(db, session, user_id, action).await?;
        }
        GameState::Werewolf(_) | GameState::Mafia(_) => {
            if action == "role" {
                let (desc, targets, can_act) = social::build_role_secret_info(session, user_id)?;
                let mut comps = vec![v2_text(desc)];
                if can_act && !targets.is_empty() {
                    let opts: Vec<_> = targets
                        .into_iter()
                        .map(|(n, id)| v2_select_option(n, id, None, Some("🎯"), false))
                        .collect();
                    comps.push(v2_action_row(vec![v2_select_text(
                        format!("g:{}:night", session.id),
                        "Pilih target aksi malam...",
                        opts,
                        false,
                    )]));
                }
                return Ok(DispatchResult::Ephemeral(v2_ephemeral(vec![v2_container(
                    COLOR_BLUE,
                    comps,
                )])));
            }
            let _ = social::handle_social_action(db, session, user_id, action).await?;
        }
        _ => return Err(VexoraError::Validation("Aksi tidak didukung.".into())),
    }

    Ok(DispatchResult::UpdateBoard(render_session(session)))
}

/// Handles Select Menu interactions inside a game (`g:<session_id>:<kind>`).
pub async fn handle_select(
    db: &Database,
    session: &mut GameSession,
    user_id: &str,
    kind: &str,
    value: &str,
) -> VexoraResult<DispatchResult> {
    match (&session.state, kind) {
        (GameState::Hangman(_), "am" | "nz") => {
            word_quiz::handle_hangman_action(db, session, user_id, value).await?;
            Ok(DispatchResult::UpdateBoard(render_session(session)))
        }
        (GameState::Trivia(_), "cat") => {
            word_quiz::handle_trivia_action(db, session, user_id, &format!("cat:{value}")).await?;
            Ok(DispatchResult::UpdateBoard(render_session(session)))
        }
        (GameState::Werewolf(_) | GameState::Mafia(_), "night") => {
            let fb = social::handle_social_action(
                db,
                session,
                user_id,
                &format!("night:{value}"),
            )
            .await?;
            let text = fb.unwrap_or_else(|| "✅ Aksi malam tersimpan.".into());
            Ok(DispatchResult::Ephemeral(v2_ephemeral(vec![v2_container(
                COLOR_BLUE,
                vec![v2_text(text)],
            )])))
        }
        (GameState::Werewolf(_) | GameState::Mafia(_), "vote") => {
            let _ = social::handle_social_action(
                db,
                session,
                user_id,
                &format!("vote:{value}"),
            )
            .await?;
            Ok(DispatchResult::UpdateBoard(render_session(session)))
        }
        _ => Err(VexoraError::Validation("Pilihan menu tidak valid.".into())),
    }
}

/// Handles Modal Submit interactions inside a game (`gm:<session_id>:<kind>`).
pub async fn handle_modal(
    db: &Database,
    session: &mut GameSession,
    user_id: &str,
    kind: &str,
    input: &str,
) -> VexoraResult<Vec<Component>> {
    match kind {
        "wordle" => word_quiz::handle_wordle_guess(db, session, user_id, input).await?,
        "hangman" => word_quiz::handle_hangman_action(db, session, user_id, input).await?,
        "num" => arcade::handle_number_guess_input(db, session, user_id, input).await?,
        _ => return Err(VexoraError::Validation("Form game tidak dikenali.".into())),
    }
    Ok(render_session(session))
}
