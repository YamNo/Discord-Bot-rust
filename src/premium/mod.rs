use crate::database::Database;
use crate::models::{VexoraError, VexoraResult};
use crate::utils::now_unix;
use serde::{Deserialize, Serialize};

pub mod topgg;

/// Default Discord channel ID where QRIS buyers send payment proof.
pub const DEFAULT_PROOF_CHANNEL_ID: &str = "1577309391462334514";

/// Premium subscription duration for one standard purchase (30 days).
pub const PREMIUM_PERIOD_SECS: i64 = 30 * 86_400;
/// Duration stored for Permanent tiers (100 years).
pub const PREMIUM_PERMANENT_SECS: i64 = 100 * 365 * 86_400;
/// Threshold above which an entitlement is considered Permanent / Lifetime.
pub const PERMANENT_THRESHOLD_SECS: i64 = 50 * 365 * 86_400;
/// top.gg vote grants Basic Premium for this long.
pub const VOTE_BONUS_SECS: i64 = 3_600;
/// Minimum spacing between counted top.gg votes (top.gg itself allows one vote per 12h).
pub const VOTE_COOLDOWN_SECS: i64 = 12 * 3_600;

/// Returns configured `(paypal_me_url, paypal_email)` from environment variables.
pub fn paypal_info() -> (Option<String>, Option<String>) {
    let url = std::env::var("PAYPAL_ME_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let email = std::env::var("PAYPAL_EMAIL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    (url, email)
}

/// Returns `true` if the entitlement duration represents a Permanent / Lifetime rank.
pub fn is_permanent_entitlement(ent: &PremiumEntitlement) -> bool {
    ent.expires_at - ent.starts_at >= PERMANENT_THRESHOLD_SECS
}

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
    pub price_idr: i64,
    pub admin_fee_idr: i64,
    pub total_idr: i64,
    pub duration_days: Option<i64>,
    pub is_permanent: bool,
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
    pub guild_id: Option<String>,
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
    pub guild_id: Option<String>,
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

    pub const fn is_permanent(self) -> bool {
        matches!(self, Self::Elite)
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
                price_idr: 32_000,
                admin_fee_idr: 2_000,
                total_idr: 34_000,
                duration_days: Some(30),
                is_permanent: false,
                xp_multiplier: 1.10,
                coin_multiplier: 1.10,
                daily_bonus: 500,
                badge: "⭐ Basic",
                perks: &[
                    "Server-wide +10% XP & Coins for all members in mini-games",
                    "Server-wide +500 bonus Coins on /daily for every member",
                    "⭐ Basic Server badge & active server rank status",
                ],
            },
            PremiumTierDef {
                tier: "pro",
                rank: 2,
                name: "Pro",
                price_usd_cents: 500,
                price_idr: 80_000,
                admin_fee_idr: 3_000,
                total_idr: 83_000,
                duration_days: Some(30),
                is_permanent: false,
                xp_multiplier: 1.25,
                coin_multiplier: 1.25,
                daily_bonus: 1_500,
                badge: "💎 Pro",
                perks: &[
                    "Server-wide +25% XP & Coins for all members in mini-games",
                    "Server-wide +1,500 bonus Coins on /daily for every member",
                    "💎 Pro Server badge, event multiplier support & priority support",
                ],
            },
            PremiumTierDef {
                tier: "elite",
                rank: 3,
                name: "Elite",
                price_usd_cents: 1_000,
                price_idr: 160_000,
                admin_fee_idr: 5_000,
                total_idr: 165_000,
                duration_days: None,
                is_permanent: true,
                xp_multiplier: 1.50,
                coin_multiplier: 1.50,
                daily_bonus: 3_000,
                badge: "👑 Elite",
                perks: &[
                    "Permanent Server Rank (Lifetime access — no expiry!)",
                    "Server-wide +50% XP & Coins for all members in mini-games",
                    "Server-wide +3,000 bonus Coins on /daily for every member",
                    "👑 Elite Server badge, early event access & VIP priority support",
                ],
            },
        ]
    }

    pub fn find_tier(raw: &str) -> Option<PremiumTierDef> {
        let tier = PremiumTier::from_str(raw)?;
        Self::tiers().into_iter().find(|t| t.tier == tier.as_str())
    }

    /// Returns the highest active entitlement for a server (`guild_id`) and/or personal fallback (`user_id`).
    pub async fn active_entitlement_for(
        db: &Database,
        guild_id: Option<&str>,
        user_id: Option<&str>,
    ) -> VexoraResult<Option<PremiumEntitlement>> {
        let now = now_unix();
        let mut rows: Vec<PremiumEntitlement> = Vec::new();
        if let Some(gid) = guild_id.map(str::trim).filter(|s| !s.is_empty()) {
            let server_rows = sqlx::query_as::<_, PremiumEntitlement>(
                "SELECT * FROM premium_entitlements WHERE guild_id = ? AND expires_at > ? ORDER BY expires_at DESC",
            )
            .bind(gid)
            .bind(now)
            .fetch_all(&db.pool)
            .await?;
            rows.extend(server_rows);
        }
        if let Some(uid) = user_id.map(str::trim).filter(|s| !s.is_empty()) {
            let personal_rows = sqlx::query_as::<_, PremiumEntitlement>(
                "SELECT * FROM premium_entitlements WHERE (guild_id IS NULL OR guild_id = '') AND user_id = ? AND expires_at > ? ORDER BY expires_at DESC",
            )
            .bind(uid)
            .bind(now)
            .fetch_all(&db.pool)
            .await?;
            rows.extend(personal_rows);
        }
        Ok(rows.into_iter().max_by_key(|r| {
            PremiumTier::from_str(&r.tier)
                .map(|t| t as i64)
                .unwrap_or(-1)
        }))
    }

    pub async fn active_tier_for(
        db: &Database,
        guild_id: Option<&str>,
        user_id: Option<&str>,
    ) -> Option<PremiumTierDef> {
        Self::active_entitlement_for(db, guild_id, user_id)
            .await
            .ok()
            .flatten()
            .and_then(|e| Self::find_tier(&e.tier))
    }

    /// `(xp_multiplier, coin_multiplier)` from active server/personal premium tier (1.0 when inactive).
    pub async fn reward_multipliers_for(
        db: &Database,
        guild_id: Option<&str>,
        user_id: &str,
    ) -> (f64, f64) {
        match Self::active_tier_for(db, guild_id, Some(user_id)).await {
            Some(t) => (t.xp_multiplier, t.coin_multiplier),
            None => (1.0, 1.0),
        }
    }

    pub async fn daily_bonus_for(
        db: &Database,
        guild_id: Option<&str>,
        user_id: &str,
    ) -> i64 {
        Self::active_tier_for(db, guild_id, Some(user_id))
            .await
            .map(|t| t.daily_bonus)
            .unwrap_or(0)
    }

    /// Returns the highest active personal entitlement for the user, if any.
    pub async fn active_entitlement(
        db: &Database,
        user_id: &str,
    ) -> VexoraResult<Option<PremiumEntitlement>> {
        Self::active_entitlement_for(db, None, Some(user_id)).await
    }

    /// Returns the active personal premium tier, if any.
    pub async fn active_tier(db: &Database, user_id: &str) -> Option<PremiumTierDef> {
        Self::active_tier_for(db, None, Some(user_id)).await
    }

    /// `(xp_multiplier, coin_multiplier)` from the active personal premium tier (1.0 when inactive).
    pub async fn reward_multipliers(db: &Database, user_id: &str) -> (f64, f64) {
        Self::reward_multipliers_for(db, None, user_id).await
    }

    pub async fn daily_bonus(db: &Database, user_id: &str) -> i64 {
        Self::daily_bonus_for(db, None, user_id).await
    }

    /// Inserts a new pending manual purchase (`qris` or `paypal`). Only one open purchase per tier per server/user.
    pub async fn create_purchase(
        db: &Database,
        user_id: &str,
        tier: PremiumTier,
    ) -> VexoraResult<PremiumPurchase> {
        Self::create_purchase_for_server(db, user_id, None, tier, "qris").await
    }

    pub async fn create_purchase_with_method(
        db: &Database,
        user_id: &str,
        tier: PremiumTier,
        payment_method: &str,
    ) -> VexoraResult<PremiumPurchase> {
        Self::create_purchase_for_server(db, user_id, None, tier, payment_method).await
    }

    pub async fn create_purchase_for_server(
        db: &Database,
        user_id: &str,
        guild_id: Option<&str>,
        tier: PremiumTier,
        payment_method: &str,
    ) -> VexoraResult<PremiumPurchase> {
        let method = match payment_method.trim().to_ascii_lowercase().as_str() {
            "paypal" => "paypal",
            "qris" | "" => "qris",
            _ => {
                return Err(VexoraError::Validation(
                    "Metode pembayaran harus QRIS atau PayPal.".into(),
                ));
            }
        };
        let normalized_guild = guild_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        let def = Self::find_tier(tier.as_str())
            .ok_or_else(|| VexoraError::Validation("Rank premium tidak valid.".into()))?;
        let open: Option<(i64,)> = if let Some(gid) = &normalized_guild {
            sqlx::query_as(
                "SELECT id FROM premium_purchases WHERE guild_id = ? AND tier = ? AND status IN ('pending_payment', 'submitted')",
            )
            .bind(gid)
            .bind(def.tier)
            .fetch_optional(&db.pool)
            .await?
        } else {
            sqlx::query_as(
                "SELECT id FROM premium_purchases WHERE user_id = ? AND (guild_id IS NULL OR guild_id = '') AND tier = ? AND status IN ('pending_payment', 'submitted')",
            )
            .bind(user_id)
            .bind(def.tier)
            .fetch_optional(&db.pool)
            .await?
        };
        if open.is_some() {
            return Err(VexoraError::Validation(
                "Masih ada invoice premium yang belum diselesaikan untuk rank ini di server tersebut.".into(),
            ));
        }
        let now = now_unix();
        let res = sqlx::query(
            r#"
            INSERT INTO premium_purchases (user_id, guild_id, tier, amount_usd_cents, status, payment_method, created_at, updated_at)
            VALUES (?, ?, ?, ?, 'pending_payment', ?, ?, ?)
            "#,
        )
        .bind(user_id)
        .bind(&normalized_guild)
        .bind(def.tier)
        .bind(def.price_usd_cents)
        .bind(method)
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

    pub async fn list_server_purchases(
        db: &Database,
        guild_id: &str,
        limit: i64,
    ) -> VexoraResult<Vec<PremiumPurchase>> {
        let rows = sqlx::query_as::<_, PremiumPurchase>(
            "SELECT * FROM premium_purchases WHERE guild_id = ? ORDER BY created_at DESC LIMIT ?",
        )
        .bind(guild_id.trim())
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

    /// Stores payment proof (and optional target Server ID) so an admin can review it.
    pub async fn submit_proof(
        db: &Database,
        purchase_id: i64,
        user_id: &str,
        proof: &str,
    ) -> VexoraResult<PremiumPurchase> {
        Self::submit_proof_with_server(db, purchase_id, user_id, None, proof).await
    }

    pub async fn submit_proof_with_server(
        db: &Database,
        purchase_id: i64,
        user_id: &str,
        guild_id: Option<&str>,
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
        let next_guild = guild_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .or(purchase.guild_id);
        sqlx::query(
            "UPDATE premium_purchases SET proof = ?, guild_id = ?, status = 'submitted', updated_at = ? WHERE id = ?",
        )
        .bind(proof)
        .bind(next_guild)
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
        let grant_secs = if tier.is_permanent() {
            PREMIUM_PERMANENT_SECS
        } else {
            PREMIUM_PERIOD_SECS
        };
        sqlx::query(
            r#"
            INSERT INTO premium_entitlements (user_id, guild_id, tier, source, purchase_id, starts_at, expires_at, created_at)
            VALUES (?, ?, ?, 'purchase', ?, ?, ?, ?)
            "#,
        )
        .bind(&purchase.user_id)
        .bind(&purchase.guild_id)
        .bind(tier.as_str())
        .bind(purchase_id)
        .bind(now)
        .bind(now + grant_secs)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        Database::log_tx(
            &mut *tx,
            &purchase.user_id,
            "premium_purchase",
            0,
            Some(&format!(
                "tier={} guild={} usd={}",
                tier.as_str(),
                purchase.guild_id.as_deref().unwrap_or("personal"),
                purchase.amount_usd_cents
            )),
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

    /// Grants a premium entitlement directly to a server (`guild_id`) or personal user (`None`).
    pub async fn grant_tier(
        db: &Database,
        user_id: &str,
        tier: PremiumTier,
        source: &str,
        duration_secs: i64,
    ) -> VexoraResult<PremiumEntitlement> {
        Self::grant_tier_for_server(db, user_id, None, tier, source, duration_secs).await
    }

    pub async fn grant_tier_for_server(
        db: &Database,
        user_id: &str,
        guild_id: Option<&str>,
        tier: PremiumTier,
        source: &str,
        duration_secs: i64,
    ) -> VexoraResult<PremiumEntitlement> {
        let now = now_unix();
        let normalized_guild = guild_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        let res = sqlx::query(
            r#"
            INSERT INTO premium_entitlements (user_id, guild_id, tier, source, purchase_id, starts_at, expires_at, created_at)
            VALUES (?, ?, ?, ?, NULL, ?, ?, ?)
            "#,
        )
        .bind(user_id)
        .bind(&normalized_guild)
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
