use crate::database::Database;
use crate::economy::EconomyService;
use crate::models::{EventParticipant, SeasonalEvent, VexoraError, VexoraResult};
use crate::utils::now_unix;
use rand::RngExt;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize)]
pub struct EventShopItem {
    pub id: &'static str,
    pub name: &'static str,
    pub cost: i64,
    pub description: &'static str,
}

pub const EVENT_SHOP_ITEMS: &[EventShopItem] = &[
    EventShopItem { id: "ev_coins_500", name: "🪙 500 Event Bonus Coins", cost: 40, description: "Tukar 40 Token menjadi 500 Vexora Coins." },
    EventShopItem { id: "ev_xp_chip", name: "⚡ Event Overdrive XP Chip", cost: 60, description: "Tambahkan 1x 2x XP Booster ke Inventory." },
    EventShopItem { id: "ev_crate", name: "🎁 Event Mystery Crate", cost: 75, description: "Tambahkan 1x Vexora Mystery Crate ke Inventory." },
    EventShopItem { id: "ev_title", name: "💠 Limited Title: Neon Vanguard", cost: 150, description: "Title eksklusif musiman permanen di Profile." },
];

pub struct EventService;

impl EventService {
    pub async fn get_active_event(db: &Database) -> VexoraResult<Option<SeasonalEvent>> {
        let now = now_unix();
        let ev = sqlx::query_as::<_, SeasonalEvent>(
            "SELECT * FROM seasonal_events WHERE active = 1 AND starts_at <= ? AND ends_at >= ? ORDER BY id DESC LIMIT 1",
        )
        .bind(now)
        .bind(now)
        .fetch_optional(&db.pool)
        .await?;
        Ok(ev)
    }

    pub async fn require_active_event(db: &Database) -> VexoraResult<SeasonalEvent> {
        Self::get_active_event(db)
            .await?
            .ok_or_else(|| VexoraError::SessionEnded)
    }

    pub async fn get_or_join_participant(
        db: &Database,
        event_id: i64,
        user_id: &str,
    ) -> VexoraResult<EventParticipant> {
        sqlx::query(
            "INSERT OR IGNORE INTO event_participants (event_id, user_id) VALUES (?, ?)",
        )
        .bind(event_id)
        .bind(user_id)
        .execute(&db.pool)
        .await?;
        let p = sqlx::query_as::<_, EventParticipant>(
            "SELECT * FROM event_participants WHERE event_id = ? AND user_id = ?",
        )
        .bind(event_id)
        .bind(user_id)
        .fetch_one(&db.pool)
        .await?;
        Ok(p)
    }

    /// Attacks the global Seasonal Event Boss (strictly validates event is still active!).
    pub async fn attack_event_boss(
        db: &Database,
        user_id: &str,
    ) -> VexoraResult<(SeasonalEvent, i64, i64, i64)> {
        let ev = Self::require_active_event(db).await?;
        let now = now_unix();
        if now > ev.ends_at || ev.active == 0 {
            return Err(VexoraError::Validation(
                "Event musiman ini sudah berakhir dan tidak dapat memberikan hadiah lagi.".into(),
            ));
        }

        let rem = db.remaining_cooldown(user_id, "event_boss").await?;
        if rem > 0 {
            return Err(VexoraError::CooldownActive { remaining_secs: rem });
        }

        let (dmg, tokens, coins) = {
            let mut rng = rand::rng();
            (
                rng.random_range(180..=450),
                rng.random_range(15..=32),
                rng.random_range(90..=190),
            )
        };

        Self::get_or_join_participant(db, ev.id, user_id).await?;
        let mut tx = db.pool.begin().await?;
        sqlx::query(
            "UPDATE seasonal_events SET boss_hp = CASE WHEN boss_hp - ? <= 0 THEN boss_max_hp ELSE boss_hp - ? END WHERE id = ? AND active = 1 AND ends_at >= ?",
        )
        .bind(dmg)
        .bind(dmg)
        .bind(ev.id)
        .bind(now)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE event_participants SET event_currency = event_currency + ?, event_points = event_points + ?, boss_damage = boss_damage + ?, missions_done = missions_done + 1 WHERE event_id = ? AND user_id = ?",
        )
        .bind(tokens)
        .bind(dmg)
        .bind(dmg)
        .bind(ev.id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        db.set_cooldown(user_id, "event_boss", 120).await?;
        EconomyService::credit_coins(db, user_id, coins, "event_boss", Some(&ev.slug)).await?;
        let updated = Self::require_active_event(db).await?;
        Ok((updated, dmg, tokens, coins))
    }

    pub async fn buy_event_item(
        db: &Database,
        user_id: &str,
        item_id: &str,
    ) -> VexoraResult<String> {
        let ev = Self::require_active_event(db).await?;
        let item = EVENT_SHOP_ITEMS
            .iter()
            .find(|i| i.id == item_id)
            .ok_or_else(|| VexoraError::NotFound("Item Event Shop tidak ditemukan.".into()))?;

        Self::get_or_join_participant(db, ev.id, user_id).await?;
        let now = now_unix();
        let mut tx = db.pool.begin().await?;
        let res = sqlx::query(
            "UPDATE event_participants SET event_currency = event_currency - ? WHERE event_id = ? AND user_id = ? AND event_currency >= ?",
        )
        .bind(item.cost)
        .bind(ev.id)
        .bind(user_id)
        .bind(item.cost)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(VexoraError::Validation(format!(
                "{} tidak cukup (butuh {}).",
                ev.currency_name, item.cost
            )));
        }

        match item.id {
            "ev_coins_500" => {
                sqlx::query("UPDATE players SET wallet = wallet + 500, total_earned = total_earned + 500 WHERE user_id = ?")
                    .bind(user_id)
                    .execute(&mut *tx)
                    .await?;
            }
            "ev_xp_chip" => {
                sqlx::query("INSERT INTO inventory (user_id, item_id, quantity, acquired_at) VALUES (?, 'boost_xp_1h', 1, ?) ON CONFLICT(user_id, item_id) DO UPDATE SET quantity = quantity + 1")
                    .bind(user_id)
                    .bind(now)
                    .execute(&mut *tx)
                    .await?;
            }
            "ev_crate" => {
                sqlx::query("INSERT INTO inventory (user_id, item_id, quantity, acquired_at) VALUES (?, 'crate_vexora', 1, ?) ON CONFLICT(user_id, item_id) DO UPDATE SET quantity = quantity + 1")
                    .bind(user_id)
                    .bind(now)
                    .execute(&mut *tx)
                    .await?;
            }
            _ => {
                sqlx::query("UPDATE players SET active_title = 'Neon Vanguard' WHERE user_id = ?")
                    .bind(user_id)
                    .execute(&mut *tx)
                    .await?;
            }
        }

        sqlx::query(
            "INSERT INTO event_shop_purchases (event_id, user_id, item_key, cost, purchased_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(ev.id)
        .bind(user_id)
        .bind(item.id)
        .bind(item.cost)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(format!("Berhasil menukar **{} {}** untuk **{}**!", item.cost, ev.currency_name, item.name))
    }

    pub async fn leaderboard(db: &Database, event_id: i64) -> VexoraResult<Vec<(String, i64, i64)>> {
        let rows: Vec<(String, i64, i64)> = sqlx::query_as(
            "SELECT p.display_name, ep.event_points, ep.boss_damage FROM event_participants ep JOIN players p ON p.user_id = ep.user_id WHERE ep.event_id = ? ORDER BY ep.event_points DESC LIMIT 10",
        )
        .bind(event_id)
        .fetch_all(&db.pool)
        .await?;
        Ok(rows)
    }

    pub async fn create_admin_event(
        db: &Database,
        slug: &str,
        name: &str,
        theme: &str,
        description: &str,
        currency_name: &str,
        boss_name: &str,
        duration_days: i64,
        created_by: &str,
    ) -> VexoraResult<SeasonalEvent> {
        let now = now_unix();
        let ends = now + duration_days.clamp(1, 90) * 86_400;
        let res = sqlx::query(
            r#"
            INSERT INTO seasonal_events (
                slug, name, theme, description, currency_name, boss_name, boss_hp, boss_max_hp, starts_at, ends_at, active, created_by
            ) VALUES (?, ?, ?, ?, ?, ?, 75000, 75000, ?, ?, 1, ?)
            "#,
        )
        .bind(slug)
        .bind(name)
        .bind(theme)
        .bind(description)
        .bind(currency_name)
        .bind(boss_name)
        .bind(now)
        .bind(ends)
        .bind(created_by)
        .execute(&db.pool)
        .await?;

        let ev = sqlx::query_as::<_, SeasonalEvent>("SELECT * FROM seasonal_events WHERE id = ?")
            .bind(res.last_insert_rowid())
            .fetch_one(&db.pool)
            .await?;
        Ok(ev)
    }
}
