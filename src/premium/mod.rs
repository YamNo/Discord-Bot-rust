use crate::database::Database;
use crate::models::{VexoraError, VexoraResult};
use crate::utils::now_unix;
use serde::{Deserialize, Serialize};

pub mod topgg;

/// Default Discord channel ID where QRIS buyers send payment proof.
pub const DEFAULT_PROOF_CHANNEL_ID: &str = "1577309391462334514";

/// Premium subscription duration for one manual purchase (30 days).
pub const PREMIUM_PERIOD_SECS: i64 = 30 * 86_400;
/// top.gg vote grants Basic Premium for this long.
pub const VOTE_BONUS_SECS: i64 = 3_600;
/// Minimum spacing between counted top.gg votes (top.gg itself allows one vote per 12h).
pub const VOTE_COOLDOWN_SECS: i64 = 12 * 3_600;

/// Returns the configured Discord channel ID for QRIS transfer proof submissions.
pub fn proof_channel_id() -> String {
    std::env::var("PREMIUM_PROOF_CHANNEL_ID")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_PROOF_CHANNEL_ID.to_string())
}

/// Returns a clickable Discord URL to the QRIS proof channel when guild ID or override URL is known,
/// falling back to `SUPPORT_DISCORD_URL`.
pub fn proof_channel_url(guild_id: Option<&str>) -> String {
    if let Ok(explicit) = std::env::var("PREMIUM_PROOF_CHANNEL_URL") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    let ch_id = proof_channel_id();
    let resolved_guild = guild_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| {
            std::env::var("PREMIUM_PROOF_GUILD_ID")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        })
        .or_else(|| {
            std::env::var("DISCORD_GUILD_ID")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        });
    if let Some(gid) = resolved_guild {
        return format!("https://discord.com/channels/{gid}/{ch_id}");
    }
    std::env::var("SUPPORT_DISCORD_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "https://discord.gg/Nu4a9ytera".to_string())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PremiumTier {
    Basic,
    Pro,
    Elite,
}

#[derive(Clone, Debug, Serialize)]
pub struct PremiumTierDef {
    pub tier: &'static str,
    pub rank: i64,
    pub name: &'static str,
    pub price_usd_cents: i64,
    pub xp_multiplier: f64,
    pub coin_multiplier: f64,
    pub daily_bonus: i64,
    pub badge: &'static str,
    pub perks: &'static [&'static str],
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct PremiumPurchase {
    pub id: i64,
    pub user_id: String,
    pub tier: String,
    pub amount_usd_cents: i64,
    pub status: String,
    pub payment_method: String,
    pub proof: Option<String>,
    pub reviewer_id: Option<String>,
    pub note: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct PremiumEntitlement {
    pub id: i64,
    pub user_id: String,
    pub tier: String,
    pub source: String,
    pub purchase_id: Option<i64>,
    pub starts_at: i64,
    pub expires_at: i64,
    pub created_at: i64,
}

impl PremiumTier {
    pub const ALL: [Self; 3] = [Self::Basic, Self::Pro, Self::Elite];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Basic => "basic",
            Self::Pro => "pro",
            Self::Elite => "elite",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Basic => "Basic",
            Self::Pro => "Pro",
            Self::Elite => "Elite",
        }
    }

    pub fn from_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "basic" => Some(Self::Basic),
            "pro" => Some(Self::Pro),
            "elite" => Some(Self::Elite),
            _ => None,
        }
    }
}

pub struct PremiumService;

impl PremiumService {
    pub fn tiers() -> Vec<PremiumTierDef> {
        vec![
            PremiumTierDef {
                tier: "basic",
                rank: 1,
                name: "Basic",
                price_usd_cents: 200,
                xp_multiplier: 1.10,
                coin_multiplier: 1.10,
                daily_bonus: 500,
                badge: "⭐ Basic",
                perks: &[
                    "+10% XP & Coins from every mini-game",
                    "+500 bonus Coins on /daily",
                    "Premium badge on your profile",
                ],
            },
            PremiumTierDef {
                tier: "pro",
                rank: 2,
                name: "Pro",
                price_usd_cents: 500,
                xp_multiplier: 1.25,
                coin_multiplier: 1.25,
                daily_bonus: 1_500,
                badge: "💎 Pro",
                perks: &[
                    "+25% XP & Coins from every mini-game",
                    "+1,500 bonus Coins on /daily",
                    "Pro badge & priority support",
                ],
            },
            PremiumTierDef {
                tier: "elite",
                rank: 3,
                name: "Elite",
                price_usd_cents: 1_000,
                xp_multiplier: 1.50,
                coin_multiplier: 1.50,
                daily_bonus: 3_000,
                badge: "👑 Elite",
                perks: &[
                    "+50% XP & Coins from every mini-game",
                    "+3,000 bonus Coins on /daily",
                    "Elite badge, early event access & priority support",
                ],
            },
        ]
    }

    pub fn find_tier(raw: &str) -> Option<PremiumTierDef> {
        let tier = PremiumTier::from_str(raw)?;
        Self::tiers().into_iter().find(|t| t.tier == tier.as_str())
    }

    /// Returns the highest active entitlement for the user, if any.
    pub async fn active_entitlement(
        db: &Database,
        user_id: &str,
    ) -> VexoraResult<Option<PremiumEntitlement>> {
        let now = now_unix();
        let rows = sqlx::query_as::<_, PremiumEntitlement>(
            "SELECT * FROM premium_entitlements WHERE user_id = ? AND expires_at > ? ORDER BY expires_at DESC",
        )
        .bind(user_id)
        .bind(now)
        .fetch_all(&db.pool)
        .await?;
        Ok(rows.into_iter().max_by_key(|r| {
            PremiumTier::from_str(&r.tier)
                .map(|t| t as i64)
                .unwrap_or(-1)
        }))
    }

    /// Returns the active premium tier (Basic when none active).
    pub async fn active_tier(db: &Database, user_id: &str) -> Option<PremiumTierDef> {
        Self::active_entitlement(db, user_id)
            .await
            .ok()
            .flatten()
            .and_then(|e| Self::find_tier(&e.tier))
    }

    /// `(xp_multiplier, coin_multiplier)` from the active premium tier (1.0 when inactive).
    pub async fn reward_multipliers(db: &Database, user_id: &str) -> (f64, f64) {
        match Self::active_tier(db, user_id).await {
            Some(t) => (t.xp_multiplier, t.coin_multiplier),
            None => (1.0, 1.0),
        }
    }

    pub async fn daily_bonus(db: &Database, user_id: &str) -> i64 {
        Self::active_tier(db, user_id)
            .await
            .map(|t| t.daily_bonus)
            .unwrap_or(0)
    }

    /// Inserts a new pending manual purchase. Only one open purchase per tier per user.
    pub async fn create_purchase(
        db: &Database,
        user_id: &str,
        tier: PremiumTier,
    ) -> VexoraResult<PremiumPurchase> {
        let def = Self::find_tier(tier.as_str())
            .ok_or_else(|| VexoraError::Validation("Rank premium tidak valid.".into()))?;
        let open: Option<(i64,)> = sqlx::query_as(
            "SELECT id FROM premium_purchases WHERE user_id = ? AND tier = ? AND status IN ('pending_payment', 'submitted')",
        )
        .bind(user_id)
        .bind(def.tier)
        .fetch_optional(&db.pool)
        .await?;
        if open.is_some() {
            return Err(VexoraError::Validation(
                "Kamu masih punya invoice premium yang belum diselesaikan untuk rank ini.".into(),
            ));
        }
        let now = now_unix();
        let res = sqlx::query(
            r#"
            INSERT INTO premium_purchases (user_id, tier, amount_usd_cents, status, payment_method, created_at, updated_at)
            VALUES (?, ?, ?, 'pending_payment', 'qris', ?, ?)
            "#,
        )
        .bind(user_id)
        .bind(def.tier)
        .bind(def.price_usd_cents)
        .bind(now)
        .bind(now)
        .execute(&db.pool)
        .await?;
        Self::get_purchase(db, res.last_insert_rowid()).await
    }

    pub async fn get_purchase(db: &Database, purchase_id: i64) -> VexoraResult<PremiumPurchase> {
        sqlx::query_as::<_, PremiumPurchase>("SELECT * FROM premium_purchases WHERE id = ?")
            .bind(purchase_id)
            .fetch_optional(&db.pool)
            .await?
            .ok_or_else(|| VexoraError::NotFound("Invoice premium tidak ditemukan.".into()))
    }

    pub async fn list_user_purchases(
        db: &Database,
        user_id: &str,
        limit: i64,
    ) -> VexoraResult<Vec<PremiumPurchase>> {
        let rows = sqlx::query_as::<_, PremiumPurchase>(
            "SELECT * FROM premium_purchases WHERE user_id = ? ORDER BY created_at DESC LIMIT ?",
        )
        .bind(user_id)
        .bind(limit)
        .fetch_all(&db.pool)
        .await?;
        Ok(rows)
    }

    pub async fn list_pending_purchases(db: &Database) -> VexoraResult<Vec<PremiumPurchase>> {
        let rows = sqlx::query_as::<_, PremiumPurchase>(
            "SELECT * FROM premium_purchases WHERE status IN ('pending_payment', 'submitted') ORDER BY created_at ASC",
        )
        .fetch_all(&db.pool)
        .await?;
        Ok(rows)
    }

    /// Stores payment proof (e.g. QRIS reference/URL) so an admin can review it.
    pub async fn submit_proof(
        db: &Database,
        purchase_id: i64,
        user_id: &str,
        proof: &str,
    ) -> VexoraResult<PremiumPurchase> {
        let purchase = Self::get_purchase(db, purchase_id).await?;
        if purchase.user_id != user_id {
            return Err(VexoraError::UnauthorizedAction);
        }
        if purchase.status != "pending_payment" && purchase.status != "submitted" {
            return Err(VexoraError::Validation(
                "Invoice ini sudah diproses dan tidak bisa diubah.".into(),
            ));
        }
        let proof = proof.trim();
        if proof.is_empty() || proof.len() > 500 {
            return Err(VexoraError::Validation(
                "Bukti pembayaran harus 1-500 karakter.".into(),
            ));
        }
        sqlx::query(
            "UPDATE premium_purchases SET proof = ?, status = 'submitted', updated_at = ? WHERE id = ?",
        )
        .bind(proof)
        .bind(now_unix())
        .bind(purchase_id)
        .execute(&db.pool)
        .await?;
        Self::get_purchase(db, purchase_id).await
    }

    /// Admin approves a submitted invoice and grants one premium period.
    pub async fn approve_purchase(
        db: &Database,
        purchase_id: i64,
        reviewer_id: &str,
    ) -> VexoraResult<PremiumPurchase> {
        let purchase = Self::get_purchase(db, purchase_id).await?;
        if purchase.status == "approved" {
            return Err(VexoraError::Validation("Invoice ini sudah disetujui.".into()));
        }
        if purchase.status == "rejected" {
            return Err(VexoraError::Validation("Invoice ini sudah ditolak.".into()));
        }
        let tier = PremiumTier::from_str(&purchase.tier)
            .ok_or_else(|| VexoraError::Validation("Rank premium pada invoice tidak valid.".into()))?;
        let now = now_unix();
        let mut tx = db.pool.begin().await?;
        let res = sqlx::query(
            "UPDATE premium_purchases SET status = 'approved', reviewer_id = ?, updated_at = ? WHERE id = ? AND status IN ('pending_payment', 'submitted')",
        )
        .bind(reviewer_id)
        .bind(now)
        .bind(purchase_id)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(VexoraError::Validation(
                "Invoice ini sudah diproses oleh admin lain.".into(),
            ));
        }
        sqlx::query(
            r#"
            INSERT INTO premium_entitlements (user_id, tier, source, purchase_id, starts_at, expires_at, created_at)
            VALUES (?, ?, 'purchase', ?, ?, ?, ?)
            "#,
        )
        .bind(&purchase.user_id)
        .bind(tier.as_str())
        .bind(purchase_id)
        .bind(now)
        .bind(now + PREMIUM_PERIOD_SECS)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        Database::log_tx(
            &mut *tx,
            &purchase.user_id,
            "premium_purchase",
            0,
            Some(&format!("tier={} usd={}", tier.as_str(), purchase.amount_usd_cents)),
        )
        .await?;
        tx.commit().await?;
        Self::get_purchase(db, purchase_id).await
    }

    pub async fn reject_purchase(
        db: &Database,
        purchase_id: i64,
        reviewer_id: &str,
        note: Option<&str>,
    ) -> VexoraResult<PremiumPurchase> {
        let purchase = Self::get_purchase(db, purchase_id).await?;
        if purchase.status == "approved" {
            return Err(VexoraError::Validation("Invoice ini sudah disetujui.".into()));
        }
        sqlx::query(
            "UPDATE premium_purchases SET status = 'rejected', reviewer_id = ?, note = ?, updated_at = ? WHERE id = ?",
        )
        .bind(reviewer_id)
        .bind(note)
        .bind(now_unix())
        .bind(purchase_id)
        .execute(&db.pool)
        .await?;
        Self::get_purchase(db, purchase_id).await
    }

    /// Grants a premium entitlement directly (admin gift, vote bonus, etc.).
    pub async fn grant_tier(
        db: &Database,
        user_id: &str,
        tier: PremiumTier,
        source: &str,
        duration_secs: i64,
    ) -> VexoraResult<PremiumEntitlement> {
        let now = now_unix();
        let res = sqlx::query(
            r#"
            INSERT INTO premium_entitlements (user_id, tier, source, purchase_id, starts_at, expires_at, created_at)
            VALUES (?, ?, ?, NULL, ?, ?, ?)
            "#,
        )
        .bind(user_id)
        .bind(tier.as_str())
        .bind(source)
        .bind(now)
        .bind(now + duration_secs.max(60))
        .bind(now)
        .execute(&db.pool)
        .await?;
        sqlx::query_as::<_, PremiumEntitlement>("SELECT * FROM premium_entitlements WHERE id = ?")
            .bind(res.last_insert_rowid())
            .fetch_one(&db.pool)
            .await
            .map_err(VexoraError::from)
    }

    /// Handles a top.gg vote: Basic premium for 1 hour, at most once per 12h per user.
    /// Returns the granted entitlement, or `None` when the vote is inside the cooldown.
    pub async fn handle_topgg_vote(
        db: &Database,
        user_id: &str,
    ) -> VexoraResult<Option<PremiumEntitlement>> {
        let now = now_unix();
        let last: Option<(i64,)> =
            sqlx::query_as("SELECT last_voted_at FROM topgg_votes WHERE user_id = ?")
                .bind(user_id)
                .fetch_optional(&db.pool)
                .await?;
        if let Some((last_at,)) = last {
            if now - last_at < VOTE_COOLDOWN_SECS {
                return Ok(None);
            }
            sqlx::query(
                "UPDATE topgg_votes SET last_voted_at = ?, total_votes = total_votes + 1 WHERE user_id = ?",
            )
            .bind(now)
            .bind(user_id)
            .execute(&db.pool)
            .await?;
        } else {
            sqlx::query(
                "INSERT INTO topgg_votes (user_id, last_voted_at, total_votes) VALUES (?, ?, 1)",
            )
            .bind(user_id)
            .bind(now)
            .execute(&db.pool)
            .await?;
        }
        let ent = Self::grant_tier(db, user_id, PremiumTier::Basic, "vote", VOTE_BONUS_SECS).await?;
        Ok(Some(ent))
    }
}
