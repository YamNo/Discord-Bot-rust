use crate::cache::CacheService;
use crate::models::{
    AuditLog, EconomyTxRow, GameStat, InventoryEntry, LeaderboardCategory, LeaderboardEntry,
    OutboxEntry, Player, PlayerAchievement, ReminderPref, ServerSettings, UserSettings, VexoraResult,
};
use crate::utils::{Lang, now_unix};
use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};
use std::time::Duration;
use tracing::info;

#[derive(Clone, Debug)]
pub struct Database {
    pub pool: SqlitePool,
}

impl Database {
    /// Connects to SQLite, configures WAL & foreign keys, and runs SQLx migrations.
    pub async fn connect_and_migrate(database_url: &str) -> anyhow::Result<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(16)
            .acquire_timeout(Duration::from_secs(10))
            .connect(database_url)
            .await?;

        sqlx::query("PRAGMA journal_mode = WAL;")
            .execute(&pool)
            .await?;
        sqlx::query("PRAGMA busy_timeout = 5000;")
            .execute(&pool)
            .await?;
        sqlx::query("PRAGMA foreign_keys = ON;")
            .execute(&pool)
            .await?;
        sqlx::query("PRAGMA synchronous = NORMAL;")
            .execute(&pool)
            .await?;

        sqlx::migrate!("./migrations").run(&pool).await?;
        info!("Database connected and migrations applied successfully.");

        Ok(Self { pool })
    }

    /// Cached version of `ensure_player` that skips redundant DB writes within 120s for fast Discord ACK (<3s).
    pub async fn ensure_player_cached(
        &self,
        cache: &crate::cache::CacheService,
        user_id: &str,
        username: &str,
        display_name: &str,
        avatar_url: Option<&str>,
    ) -> VexoraResult<Player> {
        if !cache.should_sync_player(user_id) {
            if let Ok(Some(player)) = self.find_player(user_id).await {
                return Ok(player);
            }
        }
        let player = self
            .ensure_player(user_id, username, display_name, avatar_url)
            .await?;
        cache.mark_player_synced(user_id);
        Ok(player)
    }

    /// Creates a player profile if missing, or updates their latest username/avatar.
    pub async fn ensure_player(
        &self,
        user_id: &str,
        username: &str,
        display_name: &str,
        avatar_url: Option<&str>,
    ) -> VexoraResult<Player> {
        let now = now_unix();
        sqlx::query(
            r#"
            INSERT INTO players (
                user_id, username, display_name, avatar_url, created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?, ?)
            ON CONFLICT(user_id) DO UPDATE SET
                username = excluded.username,
                display_name = excluded.display_name,
                avatar_url = COALESCE(excluded.avatar_url, players.avatar_url),
                updated_at = excluded.updated_at
            "#,
        )
        .bind(user_id)
        .bind(username)
        .bind(display_name)
        .bind(avatar_url)
        .bind(now)
        .bind(now)
        .execute(&self.pool)
        .await?;

        self.get_player(user_id).await
    }

    /// Fetches a player profile by Discord user ID.
    pub async fn get_player(&self, user_id: &str) -> VexoraResult<Player> {
        let player = sqlx::query_as::<_, Player>("SELECT * FROM players WHERE user_id = ?")
            .bind(user_id)
            .fetch_one(&self.pool)
            .await?;
        Ok(player)
    }

    /// Fetches optional player profile without erroring if missing.
    pub async fn find_player(&self, user_id: &str) -> VexoraResult<Option<Player>> {
        let player = sqlx::query_as::<_, Player>("SELECT * FROM players WHERE user_id = ?")
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(player)
    }

    /// Returns paginated leaderboard entries for the specified category.
    pub async fn get_leaderboard(
        &self,
        category: LeaderboardCategory,
        limit: i64,
        offset: i64,
    ) -> VexoraResult<Vec<LeaderboardEntry>> {
        let query: &'static str = match category {
            LeaderboardCategory::Richest => {
                "SELECT user_id, display_name, level, total_xp, (wallet + bank) AS net_worth, total_wins, games_played FROM players ORDER BY (wallet + bank) DESC, total_xp DESC LIMIT ? OFFSET ?"
            }
            LeaderboardCategory::HighestLevel => {
                "SELECT user_id, display_name, level, total_xp, (wallet + bank) AS net_worth, total_wins, games_played FROM players ORDER BY level DESC, total_xp DESC LIMIT ? OFFSET ?"
            }
            LeaderboardCategory::MostWins => {
                "SELECT user_id, display_name, level, total_xp, (wallet + bank) AS net_worth, total_wins, games_played FROM players ORDER BY total_wins DESC, games_played DESC LIMIT ? OFFSET ?"
            }
            LeaderboardCategory::MostXp => {
                "SELECT user_id, display_name, level, total_xp, (wallet + bank) AS net_worth, total_wins, games_played FROM players ORDER BY total_xp DESC, level DESC LIMIT ? OFFSET ?"
            }
            LeaderboardCategory::MostGamesPlayed => {
                "SELECT user_id, display_name, level, total_xp, (wallet + bank) AS net_worth, total_wins, games_played FROM players ORDER BY games_played DESC, total_wins DESC LIMIT ? OFFSET ?"
            }
        };

        let entries = sqlx::query_as::<_, LeaderboardEntry>(query)
            .bind(limit)
            .bind(offset)
            .fetch_all(&self.pool)
            .await?;
        Ok(entries)
    }

    /// Counts total registered players.
    pub async fn count_players(&self) -> VexoraResult<i64> {
        let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM players")
            .fetch_one(&self.pool)
            .await?;
        Ok(count)
    }

    /// Computes a player's 1-based global rank in the requested category.
    pub async fn get_player_rank(
        &self,
        user_id: &str,
        category: LeaderboardCategory,
    ) -> VexoraResult<Option<i64>> {
        let query: &'static str = match category {
            LeaderboardCategory::Richest => {
                "SELECT rank_pos FROM (SELECT user_id, ROW_NUMBER() OVER (ORDER BY (wallet + bank) DESC, total_xp DESC) AS rank_pos FROM players) WHERE user_id = ?"
            }
            LeaderboardCategory::HighestLevel => {
                "SELECT rank_pos FROM (SELECT user_id, ROW_NUMBER() OVER (ORDER BY level DESC, total_xp DESC) AS rank_pos FROM players) WHERE user_id = ?"
            }
            LeaderboardCategory::MostWins => {
                "SELECT rank_pos FROM (SELECT user_id, ROW_NUMBER() OVER (ORDER BY total_wins DESC, games_played DESC) AS rank_pos FROM players) WHERE user_id = ?"
            }
            LeaderboardCategory::MostXp => {
                "SELECT rank_pos FROM (SELECT user_id, ROW_NUMBER() OVER (ORDER BY total_xp DESC, level DESC) AS rank_pos FROM players) WHERE user_id = ?"
            }
            LeaderboardCategory::MostGamesPlayed => {
                "SELECT rank_pos FROM (SELECT user_id, ROW_NUMBER() OVER (ORDER BY games_played DESC, total_wins DESC) AS rank_pos FROM players) WHERE user_id = ?"
            }
        };
        let row: Option<(i64,)> = sqlx::query_as(query)
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(|(r,)| r))
    }

    /// Fetches all per-game statistics for a user.
    pub async fn get_game_stats(&self, user_id: &str) -> VexoraResult<Vec<GameStat>> {
        let stats = sqlx::query_as::<_, GameStat>(
            "SELECT * FROM game_stats WHERE user_id = ? ORDER BY played DESC, wins DESC",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(stats)
    }

    /// Fetches statistics for a specific game.
    pub async fn get_game_stat(
        &self,
        user_id: &str,
        game_id: &str,
    ) -> VexoraResult<Option<GameStat>> {
        let stat = sqlx::query_as::<_, GameStat>(
            "SELECT * FROM game_stats WHERE user_id = ? AND game_id = ?",
        )
        .bind(user_id)
        .bind(game_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(stat)
    }

    /// Fetches all owned inventory entries with quantity > 0.
    pub async fn get_inventory(&self, user_id: &str) -> VexoraResult<Vec<InventoryEntry>> {
        let items = sqlx::query_as::<_, InventoryEntry>(
            "SELECT * FROM inventory WHERE user_id = ? AND quantity > 0 ORDER BY acquired_at DESC",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(items)
    }

    /// Fetches all unlocked achievements for a user.
    pub async fn get_achievements(&self, user_id: &str) -> VexoraResult<Vec<PlayerAchievement>> {
        let rows = sqlx::query_as::<_, PlayerAchievement>(
            "SELECT * FROM player_achievements WHERE user_id = ? ORDER BY unlocked_at DESC",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows)
    }

    /// Checks remaining cooldown seconds in persistent storage (`0` if ready).
    pub async fn remaining_cooldown(&self, user_id: &str, action_key: &str) -> VexoraResult<i64> {
        let row: Option<(i64,)> =
            sqlx::query_as("SELECT expires_at FROM cooldowns WHERE user_id = ? AND action_key = ?")
                .bind(user_id)
                .bind(action_key)
                .fetch_optional(&self.pool)
                .await?;
        let now = now_unix();
        Ok(row.map(|(exp,)| (exp - now).max(0)).unwrap_or(0))
    }

    /// Checks last used timestamp for streak calculations (e.g., `/daily`).
    pub async fn last_cooldown_usage(
        &self,
        user_id: &str,
        action_key: &str,
    ) -> VexoraResult<Option<(i64, i64)>> {
        let row: Option<(i64, i64)> = sqlx::query_as(
            "SELECT expires_at, last_used_at FROM cooldowns WHERE user_id = ? AND action_key = ?",
        )
        .bind(user_id)
        .bind(action_key)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row)
    }

    /// Sets persistent cooldown for an action.
    pub async fn set_cooldown(
        &self,
        user_id: &str,
        action_key: &str,
        duration_secs: i64,
    ) -> VexoraResult<i64> {
        let now = now_unix();
        let expires_at = now + duration_secs;
        sqlx::query(
            r#"
            INSERT INTO cooldowns (user_id, action_key, expires_at, last_used_at)
            VALUES (?, ?, ?, ?)
            ON CONFLICT(user_id, action_key) DO UPDATE SET
                expires_at = excluded.expires_at,
                last_used_at = excluded.last_used_at
            "#,
        )
        .bind(user_id)
        .bind(action_key)
        .bind(expires_at)
        .bind(now)
        .execute(&self.pool)
        .await?;
        Ok(expires_at)
    }

    /// Logs a completed match to match history.
    pub async fn record_match(
        &self,
        game_id: &str,
        mode: &str,
        winner_id: Option<&str>,
        players_json: &str,
        wager: i64,
    ) -> VexoraResult<()> {
        sqlx::query(
            r#"
            INSERT INTO match_history (game_id, mode, winner_id, players_json, wager, created_at)
            VALUES (?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(game_id)
        .bind(mode)
        .bind(winner_id)
        .bind(players_json)
        .bind(wager)
        .bind(now_unix())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Records an economy transaction audit event inside an existing SQLite transaction or pool.
    pub async fn log_tx<'e, E: sqlx::Executor<'e, Database = sqlx::Sqlite>>(
        executor: E,
        user_id: &str,
        tx_type: &str,
        amount: i64,
        metadata: Option<&str>,
    ) -> VexoraResult<()> {
        sqlx::query(
            r#"
            INSERT INTO economy_transactions (user_id, tx_type, amount, metadata, created_at)
            VALUES (?, ?, ?, ?, ?)
            "#,
        )
        .bind(user_id)
        .bind(tx_type)
        .bind(amount)
        .bind(metadata)
        .bind(now_unix())
        .execute(executor)
        .await?;
        Ok(())
    }

    /// Lists recent economy transactions for a player.
    pub async fn get_economy_transactions(
        &self,
        user_id: &str,
        limit: i64,
    ) -> VexoraResult<Vec<EconomyTxRow>> {
        let rows = sqlx::query_as::<_, EconomyTxRow>(
            "SELECT * FROM economy_transactions WHERE user_id = ? ORDER BY created_at DESC LIMIT ?",
        )
        .bind(user_id)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows)
    }

    /// Fetches or initializes player dashboard settings.
    pub async fn get_or_create_user_settings(&self, user_id: &str) -> VexoraResult<UserSettings> {
        let now = now_unix();
        sqlx::query(
            "INSERT OR IGNORE INTO user_settings (user_id, updated_at) VALUES (?, ?)",
        )
        .bind(user_id)
        .bind(now)
        .execute(&self.pool)
        .await?;
        let s = sqlx::query_as::<_, UserSettings>("SELECT * FROM user_settings WHERE user_id = ?")
            .bind(user_id)
            .fetch_one(&self.pool)
            .await?;
        Ok(s)
    }

    pub async fn update_user_settings(
        &self,
        user_id: &str,
        bio: &str,
        theme_accent: &str,
        notifications_enabled: bool,
        trade_enabled: bool,
        language: Option<&str>,
    ) -> VexoraResult<UserSettings> {
        let now = now_unix();
        let cur = self.get_or_create_user_settings(user_id).await?;
        let lang_str = language
            .map(|l| Lang::from_str(l).as_str().to_string())
            .unwrap_or(cur.language);
        sqlx::query(
            "UPDATE user_settings SET bio = ?, theme_accent = ?, notifications_enabled = ?, trade_enabled = ?, language = ?, updated_at = ? WHERE user_id = ?",
        )
        .bind(bio)
        .bind(theme_accent)
        .bind(i64::from(notifications_enabled))
        .bind(i64::from(trade_enabled))
        .bind(lang_str)
        .bind(now)
        .bind(user_id)
        .execute(&self.pool)
        .await?;
        self.get_or_create_user_settings(user_id).await
    }

    /// Reads the user's preferred bot language (defaults to English `Lang::En`).
    pub async fn get_user_language(&self, user_id: &str) -> Lang {
        let row: Result<Option<(String,)>, _> =
            sqlx::query_as("SELECT language FROM user_settings WHERE user_id = ?")
                .bind(user_id)
                .fetch_optional(&self.pool)
                .await;
        match row {
            Ok(Some((raw,))) => Lang::from_str(&raw),
            _ => Lang::En,
        }
    }

    /// Reads the user's preferred bot language with fast in-memory caching.
    pub async fn get_user_language_cached(&self, cache: &CacheService, user_id: &str) -> Lang {
        if let Some(lang) = cache.get_cached_lang(user_id) {
            return lang;
        }
        let lang = self.get_user_language(user_id).await;
        cache.set_cached_lang(user_id, lang);
        lang
    }

    /// Persists the user's preferred bot language and updates the cache.
    pub async fn set_user_language(
        &self,
        cache: &CacheService,
        user_id: &str,
        lang: Lang,
    ) -> VexoraResult<()> {
        let now = now_unix();
        sqlx::query("INSERT OR IGNORE INTO user_settings (user_id, language, updated_at) VALUES (?, ?, ?)")
            .bind(user_id)
            .bind(lang.as_str())
            .bind(now)
            .execute(&self.pool)
            .await?;
        sqlx::query("UPDATE user_settings SET language = ?, updated_at = ? WHERE user_id = ?")
            .bind(lang.as_str())
            .bind(now)
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        cache.set_cached_lang(user_id, lang);
        Ok(())
    }

    pub async fn get_or_create_server_settings(
        &self,
        guild_id: &str,
        guild_name: &str,
    ) -> VexoraResult<ServerSettings> {
        let now = now_unix();
        sqlx::query(
            "INSERT OR IGNORE INTO server_settings (guild_id, guild_name, updated_at) VALUES (?, ?, ?)",
        )
        .bind(guild_id)
        .bind(guild_name)
        .bind(now)
        .execute(&self.pool)
        .await?;
        let s = sqlx::query_as::<_, ServerSettings>(
            "SELECT * FROM server_settings WHERE guild_id = ?",
        )
        .bind(guild_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(s)
    }

    pub async fn update_server_settings(
        &self,
        guild_id: &str,
        welcome_enabled: bool,
        welcome_channel_id: Option<&str>,
        level_up_notify: bool,
        xp_multiplier: f64,
        economy_multiplier: f64,
        market_tax_bps: i64,
    ) -> VexoraResult<ServerSettings> {
        let now = now_unix();
        self.get_or_create_server_settings(guild_id, "VEXORA Guild")
            .await?;
        sqlx::query(
            r#"
            UPDATE server_settings
            SET welcome_enabled = ?,
                welcome_channel_id = ?,
                level_up_notify = ?,
                xp_multiplier = ?,
                economy_multiplier = ?,
                market_tax_bps = ?,
                updated_at = ?
            WHERE guild_id = ?
            "#,
        )
        .bind(i64::from(welcome_enabled))
        .bind(welcome_channel_id)
        .bind(i64::from(level_up_notify))
        .bind(xp_multiplier.clamp(0.5, 5.0))
        .bind(economy_multiplier.clamp(0.5, 5.0))
        .bind(market_tax_bps.clamp(0, 2000))
        .bind(now)
        .bind(guild_id)
        .execute(&self.pool)
        .await?;
        self.get_or_create_server_settings(guild_id, "VEXORA Guild")
            .await
    }

    /// Reads the guild's reward multipliers, defaulting to `(1.0, 1.0)` and clamping bad data.
    pub async fn server_reward_multipliers(&self, guild_id: Option<&str>) -> (f64, f64) {
        let Some(guild_id) = guild_id.filter(|g| !g.is_empty()) else {
            return (1.0, 1.0);
        };
        let row: Result<Option<(f64, f64)>, _> = sqlx::query_as(
            "SELECT xp_multiplier, economy_multiplier FROM server_settings WHERE guild_id = ?",
        )
        .bind(guild_id)
        .fetch_optional(&self.pool)
        .await;
        match row {
            Ok(Some((xp, eco))) => (xp.clamp(0.1, 5.0), eco.clamp(0.1, 5.0)),
            _ => (1.0, 1.0),
        }
    }

    /// Sets the guild's reminder feature state and target channel.
    pub async fn set_server_reminder_channel(
        &self,
        guild_id: &str,
        enabled: bool,
        channel_id: Option<&str>,
    ) -> VexoraResult<ServerSettings> {
        self.get_or_create_server_settings(guild_id, "VEXORA Guild")
            .await?;
        sqlx::query(
            "UPDATE server_settings SET reminder_enabled = ?, reminder_channel_id = ?, updated_at = ? WHERE guild_id = ?",
        )
        .bind(i64::from(enabled))
        .bind(channel_id)
        .bind(now_unix())
        .bind(guild_id)
        .execute(&self.pool)
        .await?;
        self.get_or_create_server_settings(guild_id, "VEXORA Guild")
            .await
    }

    /// Fetches or initializes a user's reminder preferences.
    pub async fn get_or_create_reminder_prefs(
        &self,
        user_id: &str,
    ) -> VexoraResult<ReminderPref> {
        let now = now_unix();
        sqlx::query("INSERT OR IGNORE INTO reminder_prefs (user_id, updated_at) VALUES (?, ?)")
            .bind(user_id)
            .bind(now)
            .execute(&self.pool)
            .await?;
        let prefs = sqlx::query_as::<_, ReminderPref>(
            "SELECT * FROM reminder_prefs WHERE user_id = ?",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(prefs)
    }

    /// Updates DM opt-in and per-category reminder toggles.
    pub async fn update_reminder_prefs(
        &self,
        user_id: &str,
        dm_enabled: Option<bool>,
        notify_daily: Option<bool>,
        notify_quests: Option<bool>,
        notify_events: Option<bool>,
    ) -> VexoraResult<ReminderPref> {
        let cur = self.get_or_create_reminder_prefs(user_id).await?;
        sqlx::query(
            "UPDATE reminder_prefs SET dm_enabled = ?, notify_daily = ?, notify_quests = ?, notify_events = ?, updated_at = ? WHERE user_id = ?",
        )
        .bind(dm_enabled.map_or(cur.dm_enabled, i64::from))
        .bind(notify_daily.map_or(cur.notify_daily, i64::from))
        .bind(notify_quests.map_or(cur.notify_quests, i64::from))
        .bind(notify_events.map_or(cur.notify_events, i64::from))
        .bind(now_unix())
        .bind(user_id)
        .execute(&self.pool)
        .await?;
        self.get_or_create_reminder_prefs(user_id).await
    }

    /// Inserts an outbox row, ignoring duplicates via `dedupe_key`.
    pub async fn enqueue_notification(
        &self,
        user_id: &str,
        guild_id: Option<&str>,
        kind: &str,
        destination: &str,
        dedupe_key: &str,
        payload: &str,
    ) -> VexoraResult<bool> {
        let now = now_unix();
        let res = sqlx::query(
            r#"
            INSERT OR IGNORE INTO notification_outbox (
                user_id, guild_id, kind, destination, dedupe_key, payload, status, attempts, next_attempt_at, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, 'pending', 0, ?, ?)
            "#,
        )
        .bind(user_id)
        .bind(guild_id)
        .bind(kind)
        .bind(destination)
        .bind(dedupe_key)
        .bind(payload)
        .bind(now)
        .bind(now)
        .execute(&self.pool)
        .await?;
        Ok(res.rows_affected() > 0)
    }

    /// Claims a batch of due outbox rows and marks them as `sending` so they are not duplicated.
    pub async fn claim_due_notifications(&self, limit: i64) -> VexoraResult<Vec<OutboxEntry>> {
        let now = now_unix();
        let mut tx = self.pool.begin().await?;
        let rows = sqlx::query_as::<_, OutboxEntry>(
            "SELECT * FROM notification_outbox WHERE status = 'pending' AND next_attempt_at <= ? ORDER BY id ASC LIMIT ?",
        )
        .bind(now)
        .bind(limit)
        .fetch_all(&mut *tx)
        .await?;
        for row in &rows {
            sqlx::query("UPDATE notification_outbox SET status = 'sending' WHERE id = ? AND status = 'pending'")
                .bind(row.id)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(rows)
    }

    /// Marks a claimed notification as sent.
    pub async fn mark_notification_sent(&self, id: i64) -> VexoraResult<()> {
        sqlx::query("UPDATE notification_outbox SET status = 'sent', sent_at = ? WHERE id = ?")
            .bind(now_unix())
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Reschedules a failed notification with backoff, or marks it `failed` after max attempts.
    pub async fn mark_notification_failed(&self, id: i64, attempts: i64) -> VexoraResult<()> {
        let backoff = match attempts {
            1 => 60,
            2 => 300,
            3 => 1800,
            _ => 0,
        };
        if backoff == 0 {
            sqlx::query("UPDATE notification_outbox SET status = 'failed', attempts = ? WHERE id = ?")
                .bind(attempts)
                .bind(id)
                .execute(&self.pool)
                .await?;
        } else {
            sqlx::query(
                "UPDATE notification_outbox SET status = 'pending', attempts = ?, next_attempt_at = ? WHERE id = ?",
            )
            .bind(attempts)
            .bind(now_unix() + backoff)
            .bind(id)
            .execute(&self.pool)
            .await?;
        }
        Ok(())
    }

    /// Skips a notification that no longer applies (e.g. user disabled DMs).
    pub async fn skip_notification(&self, id: i64, reason: &str) -> VexoraResult<()> {
        sqlx::query("UPDATE notification_outbox SET status = 'skipped', payload = ? WHERE id = ?")
            .bind(reason)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Records the last DM timestamp so reminders respect the per-user rate limit.
    pub async fn touch_reminder_dm(&self, user_id: &str) -> VexoraResult<()> {
        sqlx::query("UPDATE reminder_prefs SET last_dm_at = ? WHERE user_id = ?")
            .bind(now_unix())
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn record_audit(
        &self,
        actor_id: &str,
        scope: &str,
        action: &str,
        details: Option<&str>,
    ) -> VexoraResult<()> {
        sqlx::query(
            "INSERT INTO audit_logs (actor_id, scope, action, details, created_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(actor_id)
        .bind(scope)
        .bind(action)
        .bind(details)
        .bind(now_unix())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_audit_logs(&self, limit: i64) -> VexoraResult<Vec<AuditLog>> {
        let logs = sqlx::query_as::<_, AuditLog>(
            "SELECT * FROM audit_logs ORDER BY created_at DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        Ok(logs)
    }
}
