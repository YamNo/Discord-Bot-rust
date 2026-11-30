use crate::database::Database;
use crate::notifications::{reminder_channel, send_channel_message, send_dm};
use crate::utils::now_unix;
use std::sync::Arc;
use std::time::Duration;
use tracing::{info, warn};
use twilight_http::Client as HttpClient;
use twilight_model::id::{Id, marker::UserMarker};

const DM_RATE_LIMIT_SECS: i64 = 6 * 3600;
const DRAIN_BATCH: i64 = 25;

/// Spawns the reminder worker: enqueues due reminders, then drains the outbox.
pub fn spawn_reminder_worker(db: Database, http: Arc<HttpClient>, interval_secs: u64) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(interval_secs.max(60)));
        loop {
            ticker.tick().await;
            if let Err(err) = enqueue_due(&db).await {
                warn!(error = ?err, "Reminder enqueue failed");
            }
            if let Err(err) = drain(&db, &http).await {
                warn!(error = ?err, "Reminder delivery failed");
            }
        }
    });
}

async fn enqueue_due(db: &Database) -> anyhow::Result<()> {
    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();

    // Daily reward ready: cooldown expired (or never claimed).
    let daily_users: Vec<String> = sqlx::query_as(
        r#"
        SELECT p.user_id FROM players p
        JOIN reminder_prefs r ON r.user_id = p.user_id
        LEFT JOIN cooldowns c ON c.user_id = p.user_id AND c.action_key = 'daily'
        JOIN user_settings s ON s.user_id = p.user_id
        WHERE r.notify_daily = 1 AND s.notifications_enabled = 1
          AND (c.expires_at IS NULL OR c.expires_at <= ?)
        LIMIT 200
        "#,
    )
    .bind(now_unix())
    .fetch_all(&db.pool)
    .await?
    .into_iter()
    .map(|(u,): (String,)| u)
    .collect();

    for user_id in daily_users {
        let key = format!("daily:{user_id}:{today}");
        let _ = db
            .enqueue_notification(
                &user_id,
                None,
                "daily",
                "dm",
                &key,
                "🎁 Your VEXORA daily reward is ready! Use `/daily` now.",
            )
            .await;
    }

    // Claimable quests.
    let quest_users: Vec<String> = sqlx::query_as(
        r#"
        SELECT DISTINCT q.user_id FROM user_quests q
        JOIN reminder_prefs r ON r.user_id = q.user_id
        JOIN user_settings s ON s.user_id = q.user_id
        WHERE q.completed = 1 AND q.claimed = 0
          AND r.notify_quests = 1 AND s.notifications_enabled = 1
        LIMIT 200
        "#,
    )
    .fetch_all(&db.pool)
    .await?
    .into_iter()
    .map(|(u,): (String,)| u)
    .collect();

    for user_id in quest_users {
        let key = format!("quest:{user_id}:{today}");
        let _ = db
            .enqueue_notification(
                &user_id,
                None,
                "quest",
                "dm",
                &key,
                "📜 You have completed quests waiting to be claimed! Use `/quest claim`.",
            )
            .await;
    }

    // Active events ending within 24 hours.
    let ending: Vec<(String,)> = sqlx::query_as(
        "SELECT slug FROM seasonal_events WHERE active = 1 AND ends_at BETWEEN ? AND ?",
    )
    .bind(now_unix())
    .bind(now_unix() + 86_400)
    .fetch_all(&db.pool)
    .await?;

    if !ending.is_empty() {
        let slugs = ending
            .iter()
            .map(|(s,)| s.clone())
            .collect::<Vec<_>>()
            .join(",");
        let event_users: Vec<String> = sqlx::query_as(
            r#"
            SELECT p.user_id FROM players p
            JOIN reminder_prefs r ON r.user_id = p.user_id
            JOIN user_settings s ON s.user_id = p.user_id
            WHERE r.notify_events = 1 AND s.notifications_enabled = 1
            LIMIT 200
            "#,
        )
        .fetch_all(&db.pool)
        .await?
        .into_iter()
        .map(|(u,): (String,)| u)
        .collect();

        for user_id in event_users {
            let key = format!("event:{user_id}:{today}");
            let _ = db
                .enqueue_notification(
                    &user_id,
                    None,
                    "event",
                    "dm",
                    &key,
                    &format!("⏳ Seasonal event ending soon: `{slugs}`. Join before it ends with `/event`."),
                )
                .await;
        }
    }

    Ok(())
}

async fn drain(db: &Database, http: &HttpClient) -> anyhow::Result<()> {
    let rows = db.claim_due_notifications(DRAIN_BATCH).await?;
    if rows.is_empty() {
        return Ok(());
    }

    for row in rows {
        let result = deliver(db, http, &row).await;
        match result {
            Ok(true) => {
                db.mark_notification_sent(row.id).await?;
            }
            Ok(false) => {
                db.skip_notification(row.id, "Skipped: recipient disabled reminders")
                    .await?;
            }
            Err(err) => {
                warn!(error = ?err, outbox_id = row.id, "Reminder delivery attempt failed");
                db.mark_notification_failed(row.id, row.attempts + 1)
                    .await?;
            }
        }
    }
    Ok(())
}

async fn deliver(
    db: &Database,
    http: &HttpClient,
    row: &crate::models::OutboxEntry,
) -> anyhow::Result<bool> {
    let prefs = db.get_or_create_reminder_prefs(&row.user_id).await?;
    let user_settings = db.get_or_create_user_settings(&row.user_id).await?;

    if row.kind == "test" {
        // Test reminders honor the DM opt-in but bypass the 6h rate limit.
        if prefs.dm_enabled == 0 {
            return Ok(false);
        }
        let user_id: Id<UserMarker> = Id::new(
            row.user_id
                .parse::<u64>()
                .map_err(|_| anyhow::anyhow!("invalid user id"))?,
        );
        send_dm(http, user_id, &row.payload).await?;
        db.touch_reminder_dm(&row.user_id).await?;
        return Ok(true);
    }

    // DM delivery.
    if row.destination == "dm" {
        if prefs.dm_enabled == 0 || user_settings.notifications_enabled == 0 {
            return Ok(false);
        }
        if prefs.last_dm_at > 0 && now_unix() - prefs.last_dm_at < DM_RATE_LIMIT_SECS {
            // Rate-limited: keep it pending for the next window instead of dropping it.
            return Err(anyhow::anyhow!("dm rate limited"));
        }
        let user_id: Id<UserMarker> = Id::new(
            row.user_id
                .parse::<u64>()
                .map_err(|_| anyhow::anyhow!("invalid user id"))?,
        );
        send_dm(http, user_id, &row.payload).await?;
        db.touch_reminder_dm(&row.user_id).await?;
        return Ok(true);
    }

    // Server channel delivery.
    if row.destination == "channel" {
        let Some(guild_id) = row.guild_id.as_deref() else {
            return Ok(false);
        };
        let settings = db
            .get_or_create_server_settings(guild_id, "VEXORA Discord Server")
            .await?;
        let Some(channel_id) = reminder_channel(&settings) else {
            return Ok(false);
        };
        send_channel_message(http, channel_id, &row.payload).await?;
        return Ok(true);
    }

    Ok(false)
}

/// Exposed so `/reminder test` or future admin tooling can log worker startup.
pub fn log_startup(interval_secs: u64) {
    info!(interval_secs, "Opt-in reminder worker armed.");
}
