use crate::database::Database;
use crate::leveling::LevelingService;
use crate::models::{Player, PrestigeHistory, VexoraError, VexoraResult};
use crate::utils::now_unix;

pub struct PrestigeService;

impl PrestigeService {
    pub const MIN_PRESTIGE_LEVEL: i64 = 15;

    pub fn title_for_prestige(prestige: i64) -> &'static str {
        match prestige {
            1 => "Ascended I",
            2 => "Cyber Ascendant II",
            3 => "Astral Monarch III",
            4 => "VEXORA Immortal IV",
            _ => "Nusa Legend",
        }
    }

    pub fn badge_for_prestige(prestige: i64) -> &'static str {
        match prestige {
            1 => "🔱",
            2 => "💠",
            3 => "👑",
            _ => "🌌",
        }
    }

    /// Performs confirmed Prestige: resets Level -> 1 & XP -> 0 while preserving ALL items, pets, cards & transactions!
    pub async fn perform_prestige(
        db: &Database,
        user_id: &str,
        confirmed: bool,
    ) -> VexoraResult<PrestigeHistory> {
        if !confirmed {
            return Err(VexoraError::Validation(
                "Konfirmasi Prestige diperlukan! Level akan di-reset ke 1, sementara seluruh item, pet, kartu, dan saldo tetap aman.".into(),
            ));
        }

        let now = now_unix();
        let mut tx = db.pool.begin().await?;
        let player = sqlx::query_as::<_, Player>("SELECT * FROM players WHERE user_id = ?")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await?;

        if player.level < Self::MIN_PRESTIGE_LEVEL {
            return Err(VexoraError::Validation(format!(
                "Butuh minimal **Player Level {}** untuk melakukan Prestige! (Level saat ini: {})",
                Self::MIN_PRESTIGE_LEVEL,
                player.level
            )));
        }

        let new_prestige = player.prestige_level + 1;
        let bonus_coins = new_prestige * 2_500;
        let title = Self::title_for_prestige(new_prestige);
        let badge = Self::badge_for_prestige(new_prestige);

        sqlx::query(
            r#"
            UPDATE players
            SET level = 1,
                xp = 0,
                prestige_level = ?,
                prestige_badge = ?,
                prestige_bonus_pct = prestige_bonus_pct + 10,
                active_title = ?,
                wallet = wallet + ?,
                total_earned = total_earned + ?,
                updated_at = ?
            WHERE user_id = ?
            "#,
        )
        .bind(new_prestige)
        .bind(badge)
        .bind(title)
        .bind(bonus_coins)
        .bind(bonus_coins)
        .bind(now)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

        let res = sqlx::query(
            "INSERT INTO prestige_history (user_id, prestige_level, from_level, bonus_coins, title_unlocked, created_at) VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(user_id)
        .bind(new_prestige)
        .bind(player.level)
        .bind(bonus_coins)
        .bind(title)
        .bind(now)
        .execute(&mut *tx)
        .await?;

        Database::log_tx(
            &mut *tx,
            user_id,
            "prestige",
            bonus_coins,
            Some(&format!("prestige={new_prestige}")),
        )
        .await?;
        tx.commit().await?;

        let _ = LevelingService::evaluate_achievements(db, user_id).await;
        let hist = sqlx::query_as::<_, PrestigeHistory>("SELECT * FROM prestige_history WHERE id = ?")
            .bind(res.last_insert_rowid())
            .fetch_one(&db.pool)
            .await?;
        Ok(hist)
    }

    pub async fn leaderboard(db: &Database) -> VexoraResult<Vec<Player>> {
        let rows = sqlx::query_as::<_, Player>(
            "SELECT * FROM players ORDER BY prestige_level DESC, level DESC, total_xp DESC LIMIT 10",
        )
        .fetch_all(&db.pool)
        .await?;
        Ok(rows)
    }
}
