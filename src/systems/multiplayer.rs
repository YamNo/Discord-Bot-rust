use crate::models::{
    ChallengeInvite, GameId, LobbyRoom, LobbyStatus, LobbyVisibility, MatchmakingTicket, VexoraError,
    VexoraResult, multiplayer::LobbyMember,
};
use crate::utils::{generate_room_code, now_unix};
use dashmap::DashMap;
use std::collections::HashSet;

#[derive(Debug, Default)]
pub struct MultiplayerManager {
    pub lobbies: DashMap<String, LobbyRoom>,
    pub matchmaking: DashMap<GameId, Vec<MatchmakingTicket>>,
    pub challenges: DashMap<String, ChallengeInvite>,
}

impl MultiplayerManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a public or private game lobby with a unique room code.
    pub fn create_lobby(
        &self,
        game: GameId,
        host_id: String,
        host_name: String,
        channel_id: u64,
        visibility: LobbyVisibility,
        wager: i64,
    ) -> VexoraResult<LobbyRoom> {
        if !game.supports_multiplayer() {
            return Err(VexoraError::Validation(format!(
                "**{}** adalah game solo.",
                game.display_name()
            )));
        }

        let mut code = generate_room_code();
        while self.lobbies.contains_key(&code) {
            code = generate_room_code();
        }

        let room = LobbyRoom {
            code: code.clone(),
            game,
            host_id: host_id.clone(),
            host_name: host_name.clone(),
            channel_id,
            message_id: None,
            visibility,
            status: LobbyStatus::Waiting,
            max_players: game.max_players(),
            wager,
            players: vec![LobbyMember {
                user_id: host_id,
                display_name: host_name,
            }],
            invited_users: HashSet::new(),
            spectators: HashSet::new(),
            created_at: now_unix(),
        };
        self.lobbies.insert(code, room.clone());
        Ok(room)
    }

    /// Joins an existing lobby if open & not full.
    pub fn join_lobby(
        &self,
        code: &str,
        user_id: String,
        display_name: String,
        via_code: bool,
    ) -> VexoraResult<LobbyRoom> {
        let mut entry = self
            .lobbies
            .get_mut(code)
            .ok_or_else(|| VexoraError::NotFound(format!("Lobby `{code}` tidak ditemukan.")))?;
        let room = entry.value_mut();

        if room.status != LobbyStatus::Waiting {
            return Err(VexoraError::Validation(
                "Lobby sudah dimulai atau ditutup.".into(),
            ));
        }
        if room.players.iter().any(|p| p.user_id == user_id) {
            return Ok(room.clone());
        }
        if room.visibility == LobbyVisibility::Private
            && !via_code
            && !room.invited_users.contains(&user_id)
            && room.host_id != user_id
        {
            return Err(VexoraError::Validation(
                "Ini Private Room! Gunakan tombol **Join Room Code** atau minta invite dari Host."
                    .into(),
            ));
        }
        if room.players.len() >= room.max_players {
            return Err(VexoraError::Validation("Lobby sudah penuh!".into()));
        }

        room.spectators.remove(&user_id);
        room.players.push(LobbyMember {
            user_id,
            display_name,
        });
        Ok(room.clone())
    }

    /// Leaves a lobby; closes room if host leaves or room becomes empty.
    pub fn leave_lobby(&self, code: &str, user_id: &str) -> VexoraResult<LobbyRoom> {
        let mut entry = self
            .lobbies
            .get_mut(code)
            .ok_or_else(|| VexoraError::NotFound(format!("Lobby `{code}` tidak ditemukan.")))?;
        let room = entry.value_mut();
        room.players.retain(|p| p.user_id != user_id);
        room.spectators.remove(user_id);
        if room.players.is_empty() || room.host_id == user_id {
            room.status = LobbyStatus::Closed;
        }
        Ok(room.clone())
    }

    /// Invites a friend to a lobby (grants private access too).
    pub fn invite_friend(&self, code: &str, friend_id: String) -> VexoraResult<LobbyRoom> {
        let mut entry = self
            .lobbies
            .get_mut(code)
            .ok_or_else(|| VexoraError::NotFound(format!("Lobby `{code}` tidak ditemukan.")))?;
        let room = entry.value_mut();
        room.invited_users.insert(friend_id);
        Ok(room.clone())
    }

    /// Toggles spectator membership in a lobby.
    pub fn toggle_spectator(&self, code: &str, user_id: String) -> VexoraResult<(LobbyRoom, bool)> {
        let mut entry = self
            .lobbies
            .get_mut(code)
            .ok_or_else(|| VexoraError::NotFound(format!("Lobby `{code}` tidak ditemukan.")))?;
        let room = entry.value_mut();
        if room.players.iter().any(|p| p.user_id == user_id) {
            return Err(VexoraError::Validation(
                "Kamu sudah terdaftar sebagai pemain di lobby ini.".into(),
            ));
        }
        let added = if room.spectators.contains(&user_id) {
            room.spectators.remove(&user_id);
            false
        } else {
            room.spectators.insert(user_id);
            true
        };
        Ok((room.clone(), added))
    }

    /// Marks lobby as InGame when launched.
    pub fn mark_in_game(&self, code: &str) -> VexoraResult<LobbyRoom> {
        let mut entry = self
            .lobbies
            .get_mut(code)
            .ok_or_else(|| VexoraError::NotFound(format!("Lobby `{code}` tidak ditemukan.")))?;
        let room = entry.value_mut();
        room.status = LobbyStatus::InGame;
        Ok(room.clone())
    }

    /// Matchmaking queue: pairs immediately if someone is waiting for `game`, otherwise queues.
    pub fn enqueue_or_match(
        &self,
        game: GameId,
        user_id: String,
        display_name: String,
        channel_id: u64,
    ) -> VexoraResult<Result<(MatchmakingTicket, MatchmakingTicket), usize>> {
        if !game.supports_multiplayer() {
            return Err(VexoraError::Validation(format!(
                "**{}** tidak mendukung matchmaking.",
                game.display_name()
            )));
        }

        let now = now_unix();
        let mut queue = self.matchmaking.entry(game).or_default();
        // Prune stale tickets > 10 minutes
        queue.retain(|t| now - t.queued_at < 600);

        if let Some(pos) = queue.iter().position(|t| t.user_id != user_id) {
            let opponent = queue.remove(pos);
            let mine = MatchmakingTicket {
                user_id,
                display_name,
                game,
                channel_id,
                queued_at: now,
            };
            return Ok(Ok((opponent, mine)));
        }

        if !queue.iter().any(|t| t.user_id == user_id) {
            queue.push(MatchmakingTicket {
                user_id,
                display_name,
                game,
                channel_id,
                queued_at: now,
            });
        }
        Ok(Err(queue.len()))
    }

    pub fn leave_queue(&self, game: GameId, user_id: &str) -> bool {
        if let Some(mut queue) = self.matchmaking.get_mut(&game) {
            let before = queue.len();
            queue.retain(|t| t.user_id != user_id);
            return queue.len() < before;
        }
        false
    }

    /// Creates a direct 1v1 challenge invitation.
    pub fn create_challenge(
        &self,
        game: GameId,
        challenger_id: String,
        challenger_name: String,
        target_id: String,
        target_name: String,
        wager: i64,
        channel_id: u64,
    ) -> VexoraResult<ChallengeInvite> {
        if challenger_id == target_id {
            return Err(VexoraError::Validation("Kamu tidak bisa menantang dirimu sendiri!".into()));
        }
        if !game.supports_multiplayer() {
            return Err(VexoraError::Validation(format!(
                "**{}** tidak mendukung duel multiplayer.",
                game.display_name()
            )));
        }
        let id = generate_room_code();
        let invite = ChallengeInvite {
            challenge_id: id.clone(),
            game,
            challenger_id,
            challenger_name,
            target_id,
            target_name,
            wager,
            channel_id,
            expires_at: now_unix() + 180,
        };
        self.challenges.insert(id, invite.clone());
        Ok(invite)
    }

    pub fn take_challenge(&self, challenge_id: &str) -> VexoraResult<ChallengeInvite> {
        let (_, invite) = self
            .challenges
            .remove(challenge_id)
            .ok_or_else(|| VexoraError::NotFound("Tantangan sudah kedaluwarsa atau dibatalkan.".into()))?;
        if now_unix() > invite.expires_at {
            return Err(VexoraError::SessionEnded);
        }
        Ok(invite)
    }
}
