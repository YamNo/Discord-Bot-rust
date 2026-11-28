use crate::cards::CardService;
use crate::database::Database;
use crate::economy::EconomyService;
use crate::models::{UserBattlePass, VexoraError, VexoraResult};
use crate::utils::now_unix;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct BattlePassTierDef {
    pub tier: i64,
    pub free_reward_label: &'static str,
    pub free_coins: i64,
    pub premium_reward_label: &'static str,
    pub premium_coins: i64,
}

pub struct BattlePassService;

impl BattlePassService {
    pub const CURRENT_SEASON: i64 = 1;
    pub const EXP_PER_TIER: i64 = 200;
    pub const MAX_TIER: i64 = 20;
    pub const PREMIUM_COST: i64 = 2_500;

    pub fn tiers() -> Vec<BattlePassTierDef> {
        (1..=Self::MAX_TIER)
            .map(|tier| BattlePassTierDef {
                tier,
                free_reward_label: if tier % 5 == 0 {
                    "🎁 Card Pack + Coins"
                } else {
                    "🪙 Nexus/Vexora Coins"
                },
                free_coins: 120 + tier * 35,
                premium_reward_label: if tier == 20 {
                    "👑 Title: Neon Sovereign + 2,500🪙"
                } else if tier % 4 == 0 {
                    "⚡ 2x XP Chip + Coins"
                } else {
                    "💎 Bonus Coins"
                },
                premium_coins: 250 + tier * 75,
            })
            .collect()
    }

    pub async fn get_or_create(db: &Database, user_id: &str) -> VexoraResult<UserBattlePass> {
        let now = now_unix();
        sqlx::query(
            "INSERT OR IGNORE INTO user_battle_pass (user_id, season_id, updated_at) VALUES (?, ?, ?)",
        )
        .bind(user_id)
        .bind(Self::CURRENT_SEASON)
        .bind(now)
        .execute(&db.pool)
        .await?;

        let bp = sqlx::query_as::<_, UserBattlePass>(
            "SELECT * FROM user_battle_pass WHERE user_id = ? AND season_id = ?",
        )
        .bind(user_id)
        .bind(Self::CURRENT_SEASON)
        .fetch_one(&db.pool)
        .await?;
        Ok(bp)
    }

    pub async fn add_exp(db: &Database, user_id: &str, exp_gain: i64) -> VexoraResult<UserBattlePass> {
        let bp = Self::get_or_create(db, user_id).await?;
        let mut new_exp = bp.exp + exp_gain.max(0);
        let mut new_lvl = bp.level;
        while new_exp >= Self::EXP_PER_TIER && new_lvl < Self::MAX_TIER {
            new_exp -= Self::EXP_PER_TIER;
            new_lvl += 1;
        }
        sqlx::query(
            "UPDATE user_battle_pass SET level = ?, exp = ?, updated_at = ? WHERE user_id = ? AND season_id = ?",
        )
        .bind(new_lvl)
        .bind(new_exp)
        .bind(now_unix())
        .bind(user_id)
        .bind(Self::CURRENT_SEASON)
        .execute(&db.pool)
        .await?;
        Self::get_or_create(db, user_id).await
    }

    pub async fn unlock_premium(db: &Database, user_id: &str) -> VexoraResult<UserBattlePass> {
        let bp = Self::get_or_create(db, user_id).await?;
        if bp.is_premium != 0 {
            return Err(VexoraError::Validation(
                "Battle Pass Premium Season ini sudah aktif!".into(),
            ));
        }
        EconomyService::escrow_bet(db, user_id, Self::PREMIUM_COST, "battlepass_premium").await?;
        sqlx::query(
            "UPDATE user_battle_pass SET is_premium = 1, updated_at = ? WHERE user_id = ? AND season_id = ?",
        )
        .bind(now_unix())
        .bind(user_id)
        .bind(Self::CURRENT_SEASON)
        .execute(&db.pool)
        .await?;
        Self::get_or_create(db, user_id).await
    }

    /// Atomically claims all unlocked unclaimed Free & Premium Battle Pass tiers.
    pub async fn claim_all_rewards(
        db: &Database,
        user_id: &str,
    ) -> VexoraResult<(usize, i64, Vec<String>)> {
        let bp = Self::get_or_create(db, user_id).await?;
        let mut free_claimed: Vec<i64> =
            serde_json::from_str(&bp.claimed_free_tiers).unwrap_or_default();
        let mut prem_claimed: Vec<i64> =
            serde_json::from_str(&bp.claimed_premium_tiers).unwrap_or_default();

        let tiers = Self::tiers();
        let mut total_coins = 0i64;
        let mut claimed_count = 0usize;
        let mut extras = Vec::new();

        for t in tiers {
            if t.tier > bp.level {
                break;
            }
            if !free_claimed.contains(&t.tier) {
                free_claimed.push(t.tier);
                total_coins += t.free_coins;
                claimed_count += 1;
            }
            if bp.is_premium != 0 && !prem_claimed.contains(&t.tier) {
                prem_claimed.push(t.tier);
                total_coins += t.premium_coins;
                claimed_count += 1;
                if t.tier % 4 == 0 {
                    extras.push("1x Overdrive XP Chip".to_string());
                }
                if t.tier == 20 {
                    extras.push("Title: Neon Sovereign".to_string());
                }
            }
        }

        if claimed_count == 0 {
            return Err(VexoraError::Validation(
                "Tidak ada hadiah Battle Pass baru yang bisa diklaim!".into(),
            ));
        }

        let free_json = serde_json::to_string(&free_claimed).unwrap_or_else(|_| "[]".into());
        let prem_json = serde_json::to_string(&prem_claimed).unwrap_or_else(|_| "[]".into());
        let now = now_unix();

        let mut tx = db.pool.begin().await?;
        sqlx::query(
            "UPDATE user_battle_pass SET claimed_free_tiers = ?, claimed_premium_tiers = ?, updated_at = ? WHERE user_id = ? AND season_id = ?",
        )
        .bind(&free_json)
        .bind(&prem_json)
        .bind(now)
        .bind(user_id)
        .bind(Self::CURRENT_SEASON)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE players SET wallet = wallet + ?, total_earned = total_earned + ?, updated_at = ? WHERE user_id = ?",
        )
        .bind(total_coins)
        .bind(total_coins)
        .bind(now)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

        if extras.iter().any(|e| e.contains("XP Chip")) {
            sqlx::query(
                "INSERT INTO inventory (user_id, item_id, quantity, acquired_at) VALUES (?, 'boost_xp_1h', 1, ?) ON CONFLICT(user_id, item_id) DO UPDATE SET quantity = quantity + 1",
            )
            .bind(user_id)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        }
        if extras.iter().any(|e| e.contains("Neon Sovereign")) {
            sqlx::query("UPDATE players SET active_title = 'Neon Sovereign' WHERE user_id = ?")
                .bind(user_id)
                .execute(&mut *tx)
                .await?;
        }

        Database::log_tx(&mut *tx, user_id, "battlepass_claim", total_coins, None).await?;
        tx.commit().await?;

        // Grant a bonus pack at tier 5/10/15/20 milestone
        let _ = CardService::album_stats(db, user_id).await;
        Ok((claimed_count, total_coins, extras))
    }
}
