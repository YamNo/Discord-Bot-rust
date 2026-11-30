use crate::database::Database;
use crate::economy::EconomyService;
use crate::leveling::LevelingService;
use crate::models::{
    GameId, GameOutcome, Tournament, TournamentMatch, TournamentPlayer, VexoraError, VexoraResult,
};
use crate::utils::now_unix;
use rand::seq::SliceRandom;
use serde::Serialize;

#[derive(Clone, Debug, Serialize, sqlx::FromRow)]
pub struct TournamentLeaderboardRow {
    pub user_id: String,
    pub display_name: String,
    pub titles_won: i64,
    pub total_coins_won: i64,
}

pub struct TournamentService;

impl TournamentService {
    pub async fn list_tournaments(db: &Database) -> VexoraResult<Vec<Tournament>> {
        let rows = sqlx::query_as::<_, Tournament>(
            "SELECT * FROM tournaments ORDER BY created_at DESC LIMIT 20",
        )
        .fetch_all(&db.pool)
        .await?;
        Ok(rows)
    }

    pub async fn get_tournament(db: &Database, id: i64) -> VexoraResult<Tournament> {
        let t = sqlx::query_as::<_, Tournament>("SELECT * FROM tournaments WHERE id = ?")
            .bind(id)
            .fetch_optional(&db.pool)
            .await?
            .ok_or_else(|| VexoraError::NotFound(format!("Turnamen #{id} tidak ditemukan.")))?;
        Ok(t)
    }

    pub async fn create_tournament(
        db: &Database,
        creator_id: &str,
        name: &str,
        game: GameId,
        format: &str,
        max_players: i64,
        entry_fee: i64,
        reward_pool: i64,
        rules: &str,
    ) -> VexoraResult<Tournament> {
        let clean_name = name.trim();
        if clean_name.len() < 3 || clean_name.len() > 48 {
            return Err(VexoraError::Validation("Nama turnamen harus 3–48 karakter.".into()));
        }
        let fmt = match format {
            "double_elim" | "round_robin" => format,
            _ => "single_elim",
        };
        let max_p = max_players.clamp(4, 32);
        let now = now_unix();

        let res = sqlx::query(
            r#"
            INSERT INTO tournaments (
                name, game_id, format, max_players, entry_fee, reward_pool, rules, status, creator_id, starts_at, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, 'registration', ?, ?, ?)
            "#,
        )
        .bind(clean_name)
        .bind(game.as_str())
        .bind(fmt)
        .bind(max_p)
        .bind(entry_fee.max(0))
        .bind(reward_pool.max(200))
        .bind(rules)
        .bind(creator_id)
        .bind(now + 3600)
        .bind(now)
        .execute(&db.pool)
        .await?;

        Self::get_tournament(db, res.last_insert_rowid()).await
    }

    pub async fn join_tournament(
        db: &Database,
        tournament_id: i64,
        user_id: &str,
    ) -> VexoraResult<Tournament> {
        let t = Self::get_tournament(db, tournament_id).await?;
        if t.status != "registration" {
            return Err(VexoraError::Validation(
                "Pendaftaran turnamen sudah ditutup!".into(),
            ));
        }

        let players = Self::list_players(db, tournament_id).await?;
        if players.iter().any(|p| p.user_id == user_id) {
            return Err(VexoraError::Validation("Kamu sudah terdaftar di turnamen ini!".into()));
        }
        if players.len() as i64 >= t.max_players {
            return Err(VexoraError::Validation("Slot turnamen sudah penuh!".into()));
        }

        if t.entry_fee > 0 {
            EconomyService::escrow_bet(db, user_id, t.entry_fee, &format!("tourney_{tournament_id}")).await?;
        }

        let seed = (players.len() + 1) as i64;
        sqlx::query(
            "INSERT INTO tournament_players (tournament_id, user_id, seed, joined_at) VALUES (?, ?, ?, ?)",
        )
        .bind(tournament_id)
        .bind(user_id)
        .bind(seed)
        .bind(now_unix())
        .execute(&db.pool)
        .await?;

        if t.entry_fee > 0 {
            sqlx::query("UPDATE tournaments SET reward_pool = reward_pool + ? WHERE id = ?")
                .bind(t.entry_fee)
                .bind(tournament_id)
                .execute(&db.pool)
                .await?;
        }

        Self::get_tournament(db, tournament_id).await
    }

    pub async fn leave_tournament(
        db: &Database,
        tournament_id: i64,
        user_id: &str,
    ) -> VexoraResult<()> {
        let t = Self::get_tournament(db, tournament_id).await?;
        if t.status != "registration" {
            return Err(VexoraError::Validation(
                "Tidak bisa keluar setelah turnamen dimulai!".into(),
            ));
        }
        let mut tx = db.pool.begin().await?;
        let res = sqlx::query(
            "DELETE FROM tournament_players WHERE tournament_id = ? AND user_id = ?",
        )
        .bind(tournament_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(VexoraError::NotFound("Kamu tidak terdaftar di turnamen ini.".into()));
        }
        if t.entry_fee > 0 {
            sqlx::query("UPDATE players SET wallet = wallet + ? WHERE user_id = ?")
                .bind(t.entry_fee)
                .bind(user_id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("UPDATE tournaments SET reward_pool = MAX(0, reward_pool - ?) WHERE id = ?")
                .bind(t.entry_fee)
                .bind(tournament_id)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Cancels a tournament and atomically refunds all registered players.
    pub async fn cancel_tournament(
        db: &Database,
        tournament_id: i64,
        actor_id: &str,
    ) -> VexoraResult<usize> {
        let t = Self::get_tournament(db, tournament_id).await?;
        if t.creator_id != actor_id && actor_id != "ADMIN" {
            return Err(VexoraError::UnauthorizedAction);
        }
        if t.status == "finished" || t.status == "cancelled" {
            return Err(VexoraError::Validation("Turnamen sudah berakhir atau dibatalkan.".into()));
        }

        let players = Self::list_players(db, tournament_id).await?;
        let mut tx = db.pool.begin().await?;
        let res = sqlx::query(
            "UPDATE tournaments SET status = 'cancelled' WHERE id = ? AND status NOT IN ('finished', 'cancelled')",
        )
        .bind(tournament_id)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(VexoraError::SessionEnded);
        }

        let mut refunded = 0usize;
        if t.entry_fee > 0 {
            for p in &players {
                sqlx::query("UPDATE players SET wallet = wallet + ? WHERE user_id = ?")
                    .bind(t.entry_fee)
                    .bind(&p.user_id)
                    .execute(&mut *tx)
                    .await?;
                Database::log_tx(
                    &mut *tx,
                    &p.user_id,
                    "tournament_refund",
                    t.entry_fee,
                    Some(&t.name),
                )
                .await?;
                refunded += 1;
            }
        }
        tx.commit().await?;
        Ok(refunded)
    }

    /// Starts tournament and generates bracket / round-robin matchups automatically.
    pub async fn start_tournament(db: &Database, tournament_id: i64) -> VexoraResult<Vec<TournamentMatch>> {
        let t = Self::get_tournament(db, tournament_id).await?;
        if t.status != "registration" {
            return Err(VexoraError::Validation("Turnamen tidak dalam tahap registrasi.".into()));
        }
        let mut players = Self::list_players(db, tournament_id).await?;
        if players.len() < 2 {
            return Err(VexoraError::Validation("Butuh minimal 2 peserta untuk memulai turnamen!".into()));
        }
        {
            let mut rng = rand::rng();
            players.shuffle(&mut rng);
        }

        let now = now_unix();
        let mut tx = db.pool.begin().await?;
        sqlx::query("UPDATE tournaments SET status = 'active' WHERE id = ?")
            .bind(tournament_id)
            .execute(&mut *tx)
            .await?;

        if t.format == "round_robin" {
            let mut m_num = 1i64;
            for i in 0..players.len() {
                for j in (i + 1)..players.len() {
                    sqlx::query(
                        "INSERT INTO tournament_matches (tournament_id, round_num, match_num, bracket_side, player1_id, player2_id, status, scheduled_at) VALUES (?, 1, ?, 'round_robin', ?, ?, 'ready', ?)",
                    )
                    .bind(tournament_id)
                    .bind(m_num)
                    .bind(&players[i].user_id)
                    .bind(&players[j].user_id)
                    .bind(now)
                    .execute(&mut *tx)
                    .await?;
                    m_num += 1;
                }
            }
        } else {
            let mut m_num = 1i64;
            for pair in players.chunks(2) {
                let p1 = &pair[0].user_id;
                let p2 = pair.get(1).map(|p| p.user_id.as_str());
                let (status, winner) = if p2.is_none() {
                    ("completed", Some(p1.as_str()))
                } else {
                    ("ready", None)
                };
                sqlx::query(
                    "INSERT INTO tournament_matches (tournament_id, round_num, match_num, bracket_side, player1_id, player2_id, winner_id, status, scheduled_at) VALUES (?, 1, ?, 'winners', ?, ?, ?, ?, ?)",
                )
                .bind(tournament_id)
                .bind(m_num)
                .bind(p1)
                .bind(p2)
                .bind(winner)
                .bind(status)
                .bind(now)
                .execute(&mut *tx)
                .await?;
                m_num += 1;
            }
        }

        tx.commit().await?;
        Self::list_matches(db, tournament_id).await
    }

    /// Participant reports a result; standings stay untouched until the opponent confirms.
    pub async fn submit_match_report(
        db: &Database,
        match_id: i64,
        reporter_id: &str,
        winner_id: &str,
        score_text: &str,
    ) -> VexoraResult<TournamentMatch> {
        let m = sqlx::query_as::<_, TournamentMatch>(
            "SELECT * FROM tournament_matches WHERE id = ?",
        )
        .bind(match_id)
        .fetch_optional(&db.pool)
        .await?
        .ok_or_else(|| VexoraError::NotFound("Match tidak ditemukan.".into()))?;

        if m.status == "completed" {
            return Err(VexoraError::Validation("Hasil match ini sudah dicatat.".into()));
        }
        if m.player1_id.as_deref() != Some(reporter_id)
            && m.player2_id.as_deref() != Some(reporter_id)
        {
            return Err(VexoraError::UnauthorizedAction);
        }
        if m.player1_id.as_deref() != Some(winner_id) && m.player2_id.as_deref() != Some(winner_id) {
            return Err(VexoraError::Validation("Pemenang bukan peserta di match ini.".into()));
        }
        let res = sqlx::query(
            r#"
            UPDATE tournament_matches
            SET report_status = 'pending', reported_by = ?, reported_winner_id = ?,
                reported_score = ?, reported_at = ?
            WHERE id = ? AND status != 'completed'
            "#,
        )
        .bind(reporter_id)
        .bind(winner_id)
        .bind(score_text)
        .bind(now_unix())
        .bind(match_id)
        .execute(&db.pool)
        .await?;
        if res.rows_affected() == 0 {
            return Err(VexoraError::Validation("Hasil match ini sudah dicatat.".into()));
        }
        Self::get_match(db, match_id).await
    }

    pub async fn get_match(db: &Database, match_id: i64) -> VexoraResult<TournamentMatch> {
        sqlx::query_as::<_, TournamentMatch>("SELECT * FROM tournament_matches WHERE id = ?")
            .bind(match_id)
            .fetch_optional(&db.pool)
            .await?
            .ok_or_else(|| VexoraError::NotFound("Match tidak ditemukan.".into()))
    }

    /// Opponent confirms a pending report, then the match advances exactly once.
    pub async fn confirm_match_report(
        db: &Database,
        match_id: i64,
        confirmer_id: &str,
    ) -> VexoraResult<Tournament> {
        let m = Self::get_match(db, match_id).await?;
        if m.status == "completed" {
            return Err(VexoraError::Validation("Hasil match ini sudah dicatat.".into()));
        }
        if m.report_status != "pending" {
            return Err(VexoraError::Validation(
                "Tidak ada laporan hasil yang menunggu konfirmasi.".into(),
            ));
        }
        let reporter = m.reported_by.as_deref().unwrap_or_default();
        let is_participant = m.player1_id.as_deref() == Some(confirmer_id)
            || m.player2_id.as_deref() == Some(confirmer_id);
        if !is_participant || reporter == confirmer_id {
            return Err(VexoraError::UnauthorizedAction);
        }
        let winner_id = m
            .reported_winner_id
            .clone()
            .ok_or_else(|| VexoraError::Validation("Laporan pemenang tidak valid.".into()))?;
        let score_text = m.reported_score.clone().unwrap_or_default();

        let claimed = sqlx::query(
            "UPDATE tournament_matches SET report_status = 'confirmed' WHERE id = ? AND report_status = 'pending'",
        )
        .bind(match_id)
        .execute(&db.pool)
        .await?;
        if claimed.rows_affected() == 0 {
            return Err(VexoraError::Validation(
                "Laporan sudah dikonfirmasi pemain lain.".into(),
            ));
        }

        Self::finalize_match_result(db, match_id, &winner_id, &score_text).await
    }

    pub async fn dispute_match_report(
        db: &Database,
        match_id: i64,
        confirmer_id: &str,
    ) -> VexoraResult<TournamentMatch> {
        let m = Self::get_match(db, match_id).await?;
        if m.report_status != "pending" {
            return Err(VexoraError::Validation(
                "Tidak ada laporan hasil yang bisa disanggah.".into(),
            ));
        }
        let is_participant = m.player1_id.as_deref() == Some(confirmer_id)
            || m.player2_id.as_deref() == Some(confirmer_id);
        if !is_participant || m.reported_by.as_deref() == Some(confirmer_id) {
            return Err(VexoraError::UnauthorizedAction);
        }
        sqlx::query("UPDATE tournament_matches SET report_status = 'disputed' WHERE id = ?")
            .bind(match_id)
            .execute(&db.pool)
            .await?;
        Self::get_match(db, match_id).await
    }

    /// Tournament creator (or ADMIN) resolves a disputed match by forcing the winner.
    pub async fn resolve_dispute(
        db: &Database,
        match_id: i64,
        actor_id: &str,
        winner_id: &str,
    ) -> VexoraResult<Tournament> {
        let m = Self::get_match(db, match_id).await?;
        let t = Self::get_tournament(db, m.tournament_id).await?;
        if t.creator_id != actor_id && actor_id != "ADMIN" {
            return Err(VexoraError::UnauthorizedAction);
        }
        if m.status == "completed" {
            return Err(VexoraError::Validation("Hasil match ini sudah dicatat.".into()));
        }
        if m.player1_id.as_deref() != Some(winner_id) && m.player2_id.as_deref() != Some(winner_id) {
            return Err(VexoraError::Validation("Pemenang bukan peserta di match ini.".into()));
        }
        sqlx::query("UPDATE tournament_matches SET report_status = 'confirmed' WHERE id = ?")
            .bind(match_id)
            .execute(&db.pool)
            .await?;
        Self::finalize_match_result(db, match_id, winner_id, "resolved by tournament creator").await
    }

    /// Kept for backward compatibility: directly finalizes a match without confirmation.
    pub async fn report_match_result(
        db: &Database,
        match_id: i64,
        winner_id: &str,
        score_text: &str,
    ) -> VexoraResult<Tournament> {
        Self::finalize_match_result(db, match_id, winner_id, score_text).await
    }

    async fn finalize_match_result(
        db: &Database,
        match_id: i64,
        winner_id: &str,
        score_text: &str,
    ) -> VexoraResult<Tournament> {
        let mut tx = db.pool.begin().await?;
        let m = sqlx::query_as::<_, TournamentMatch>(
            "SELECT * FROM tournament_matches WHERE id = ?",
        )
        .bind(match_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| VexoraError::NotFound("Match tidak ditemukan.".into()))?;

        if m.status == "completed" {
            return Err(VexoraError::Validation("Hasil match ini sudah dicatat.".into()));
        }
        let loser_id = if m.player1_id.as_deref() == Some(winner_id) {
            m.player2_id.clone()
        } else if m.player2_id.as_deref() == Some(winner_id) {
            m.player1_id.clone()
        } else {
            return Err(VexoraError::Validation("Pemenang bukan peserta di match ini.".into()));
        };

        sqlx::query(
            "UPDATE tournament_matches SET winner_id = ?, score_text = ?, status = 'completed' WHERE id = ?",
        )
        .bind(winner_id)
        .bind(score_text)
        .bind(match_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE tournament_players SET wins = wins + 1, points = points + 3 WHERE tournament_id = ? AND user_id = ?",
        )
        .bind(m.tournament_id)
        .bind(winner_id)
        .execute(&mut *tx)
        .await?;

        let t = sqlx::query_as::<_, Tournament>("SELECT * FROM tournaments WHERE id = ?")
            .bind(m.tournament_id)
            .fetch_one(&mut *tx)
            .await?;

        if let Some(lid) = loser_id {
            let elim = i64::from(t.format == "single_elim");
            sqlx::query(
                "UPDATE tournament_players SET losses = losses + 1, eliminated = MAX(eliminated, ?) WHERE tournament_id = ? AND user_id = ?",
            )
            .bind(elim)
            .bind(m.tournament_id)
            .bind(lid)
            .execute(&mut *tx)
            .await?;
        }

        // Check if current round is completely finished
        let (pending_cnt,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM tournament_matches WHERE tournament_id = ? AND status != 'completed'",
        )
        .bind(m.tournament_id)
        .fetch_one(&mut *tx)
        .await?;

        let mut finish_champion: Option<String> = None;
        if pending_cnt == 0 {
            if t.format == "round_robin" {
                let top: Option<(String,)> = sqlx::query_as(
                    "SELECT user_id FROM tournament_players WHERE tournament_id = ? ORDER BY points DESC, wins DESC LIMIT 1",
                )
                .bind(m.tournament_id)
                .fetch_optional(&mut *tx)
                .await?;
                finish_champion = top.map(|(u,)| u);
            } else {
                let survivors = sqlx::query_as::<_, TournamentPlayer>(
                    "SELECT * FROM tournament_players WHERE tournament_id = ? AND eliminated = 0 ORDER BY wins DESC",
                )
                .bind(m.tournament_id)
                .fetch_all(&mut *tx)
                .await?;

                if survivors.len() <= 1 {
                    finish_champion = survivors.first().map(|p| p.user_id.clone());
                } else {
                    let next_round = m.round_num + 1;
                    let mut m_num = 1i64;
                    for pair in survivors.chunks(2) {
                        let p1 = &pair[0].user_id;
                        let p2 = pair.get(1).map(|p| p.user_id.as_str());
                        let (st, win) = if p2.is_none() {
                            ("completed", Some(p1.as_str()))
                        } else {
                            ("ready", None)
                        };
                        sqlx::query(
                            "INSERT INTO tournament_matches (tournament_id, round_num, match_num, bracket_side, player1_id, player2_id, winner_id, status, scheduled_at) VALUES (?, ?, ?, 'winners', ?, ?, ?, ?, ?)",
                        )
                        .bind(m.tournament_id)
                        .bind(next_round)
                        .bind(m_num)
                        .bind(p1)
                        .bind(p2)
                        .bind(win)
                        .bind(st)
                        .bind(now_unix())
                        .execute(&mut *tx)
                        .await?;
                        m_num += 1;
                    }
                }
            }
        }

        if let Some(champ_id) = &finish_champion {
            sqlx::query(
                "UPDATE tournaments SET status = 'finished', winner_id = ? WHERE id = ?",
            )
            .bind(champ_id)
            .bind(t.id)
            .execute(&mut *tx)
            .await?;

            sqlx::query(
                "INSERT INTO tournament_rewards (tournament_id, user_id, placement, coins, xp, awarded_at) VALUES (?, ?, 1, ?, 350, ?)",
            )
            .bind(t.id)
            .bind(champ_id)
            .bind(t.reward_pool)
            .bind(now_unix())
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;

        if let Some(champ_id) = finish_champion {
            let game = GameId::from_str(&t.game_id).unwrap_or(GameId::TicTacToe);
            let _ = LevelingService::record_game_result(
                db,
                &champ_id,
                game,
                GameOutcome::Win,
                t.reward_pool,
                350,
                1,
            )
            .await;
        }

        Self::get_tournament(db, t.id).await
    }

    pub async fn list_players(db: &Database, tournament_id: i64) -> VexoraResult<Vec<TournamentPlayer>> {
        let rows = sqlx::query_as::<_, TournamentPlayer>(
            "SELECT * FROM tournament_players WHERE tournament_id = ? ORDER BY seed ASC",
        )
        .bind(tournament_id)
        .fetch_all(&db.pool)
        .await?;
        Ok(rows)
    }

    pub async fn list_matches(db: &Database, tournament_id: i64) -> VexoraResult<Vec<TournamentMatch>> {
        let rows = sqlx::query_as::<_, TournamentMatch>(
            "SELECT * FROM tournament_matches WHERE tournament_id = ? ORDER BY round_num ASC, match_num ASC",
        )
        .bind(tournament_id)
        .fetch_all(&db.pool)
        .await?;
        Ok(rows)
    }

    pub async fn leaderboard(db: &Database) -> VexoraResult<Vec<TournamentLeaderboardRow>> {
        let rows = sqlx::query_as::<_, TournamentLeaderboardRow>(
            r#"
            SELECT tr.user_id, p.display_name, COUNT(*) AS titles_won, COALESCE(SUM(tr.coins), 0) AS total_coins_won
            FROM tournament_rewards tr
            JOIN players p ON p.user_id = tr.user_id
            WHERE tr.placement = 1
            GROUP BY tr.user_id, p.display_name
            ORDER BY titles_won DESC, total_coins_won DESC
            LIMIT 10
            "#,
        )
        .fetch_all(&db.pool)
        .await?;
        Ok(rows)
    }
}
