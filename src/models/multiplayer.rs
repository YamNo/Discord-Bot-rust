use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use super::GameId;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum LobbyVisibility {
    Public,
    Private,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum LobbyStatus {
    Waiting,
    InGame,
    Closed,
}

/// Represents a multiplayer room/lobby before and during match launch.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LobbyRoom {
    pub code: String,
    pub game: GameId,
    pub host_id: String,
    pub host_name: String,
    pub channel_id: u64,
    pub message_id: Option<u64>,
    pub visibility: LobbyVisibility,
    pub status: LobbyStatus,
    pub max_players: usize,
    pub wager: i64,
    pub players: Vec<LobbyMember>,
    pub invited_users: HashSet<String>,
    pub spectators: HashSet<String>,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LobbyMember {
    pub user_id: String,
    pub display_name: String,
}

/// Entry waiting in matchmaking queue for a given game.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MatchmakingTicket {
    pub user_id: String,
    pub display_name: String,
    pub game: GameId,
    pub channel_id: u64,
    pub queued_at: i64,
}

/// Direct 1v1 challenge invite between two players.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChallengeInvite {
    pub challenge_id: String,
    pub game: GameId,
    pub challenger_id: String,
    pub challenger_name: String,
    pub target_id: String,
    pub target_name: String,
    pub wager: i64,
    pub channel_id: u64,
    pub expires_at: i64,
}
