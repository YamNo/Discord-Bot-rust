use crate::database::Database;
use crate::leveling::LevelingService;
use crate::models::{UserQuest, VexoraError, VexoraResult};
use crate::progression::BattlePassService;
use crate::utils::now_unix;
use chrono::Datelike;
use rand::RngExt;

#[derive(Clone, Copy, Debug)]
pub struct QuestDef {
    pub id: &'static str,
    pub title: &'static str,
    pub cadence: &'static str, // "daily" | "weekly"
    pub category: &'static str,
    pub difficulty: &'static str,
    pub target: i64,
    pub reward_coins: i64,
    pub reward_xp: i64,
    pub reward_bp_exp: i64,
}

pub const QUEST_DEFS: &[QuestDef] = &[
    // Daily Quests
    QuestDef { id: "d_play_3", title: "Play 3 Games", cadence: "daily", category: "Gaming", difficulty: "Easy", target: 3, reward_coins: 180, reward_xp: 60, reward_bp_exp: 80 },
    QuestDef { id: "d_win_2", title: "Win 2 Games", cadence: "daily", category: "Gaming", difficulty: "Medium", target: 2, reward_coins: 250, reward_xp: 90, reward_bp_exp: 100 },
    QuestDef { id: "d_earn_500", title: "Earn 500 Coins", cadence: "daily", category: "Economy", difficulty: "Medium", target: 500, reward_coins: 220, reward_xp: 75, reward_bp_exp: 90 },
    QuestDef { id: "d_adv_1", title: "Complete 1 RPG Adventure", cadence: "daily", category: "RPG", difficulty: "Easy", target: 1, reward_coins: 200, reward_xp: 80, reward_bp_exp: 95 },
    QuestDef { id: "d_feed_1", title: "Feed Your Pet", cadence: "daily", category: "Pets", difficulty: "Easy", target: 1, reward_coins: 140, reward_xp: 50, reward_bp_exp: 70 },
    QuestDef { id: "d_mp_1", title: "Play With Friends", cadence: "daily", category: "Multiplayer", difficulty: "Medium", target: 1, reward_coins: 260, reward_xp: 100, reward_bp_exp: 110 },
    // Weekly Quests
    QuestDef { id: "w_win_20", title: "Win 20 Games", cadence: "weekly", category: "Gaming", difficulty: "Hard", target: 20, reward_coins: 1200, reward_xp: 400, reward_bp_exp: 350 },
    QuestDef { id: "w_mon_10", title: "Defeat 10 RPG Monsters", cadence: "weekly", category: "RPG", difficulty: "Medium", target: 10, reward_coins: 850, reward_xp: 300, reward_bp_exp: 280 },
    QuestDef { id: "w_dung_5", title: "Complete 5 Dungeons", cadence: "weekly", category: "RPG", difficulty: "Hard", target: 5, reward_coins: 1100, reward_xp: 380, reward_bp_exp: 320 },
    QuestDef { id: "w_tourney_3", title: "Join 3 Tournaments", cadence: "weekly", category: "Tournament", difficulty: "Hard", target: 3, reward_coins: 950, reward_xp: 350, reward_bp_exp: 300 },
    QuestDef { id: "w_card_5", title: "Collect 5 Character Cards", cadence: "weekly", category: "Cards", difficulty: "Medium", target: 5, reward_coins: 800, reward_xp: 260, reward_bp_exp: 250 },
    QuestDef { id: "w_gw_1", title: "Participate in Guild War", cadence: "weekly", category: "Guild", difficulty: "Hard", target: 1, reward_coins: 1000, reward_xp: 350, reward_bp_exp: 320 },
];

pub fn find_quest_def(id: &str) -> Option<&'static QuestDef> {
    QUEST_DEFS.iter().find(|q| q.id == id)
}

pub struct QuestService;

impl QuestService {
    pub fn current_daily_key() -> String {
        chrono::Utc::now().format("%Y-%m-%d").to_string()
    }

    pub fn current_weekly_key() -> String {
        let now = chrono::Utc::now();
        let iso = now.iso_week();
        format!("{}-W{:02}", iso.year(), iso.week())
    }

    pub async fn ensure_user_quests(db: &Database, user_id: &str) -> VexoraResult<Vec<UserQuest>> {
        let d_key = Self::current_daily_key();
        let w_key = Self::current_weekly_key();
        let now = now_unix();

        for q in QUEST_DEFS {
            let p_key = if q.cadence == "daily" { &d_key } else { &w_key };
            sqlx::query(
                r#"
                INSERT OR IGNORE INTO user_quests (
                    user_id, quest_id, cadence, period_key, progress, target, completed, claimed, rerolled, updated_at
                ) VALUES (?, ?, ?, ?, 0, ?, 0, 0, 0, ?)
                "#,
            )
            .bind(user_id)
            .bind(q.id)
            .bind(q.cadence)
            .bind(p_key)
            .bind(q.target)
            .bind(now)
            .execute(&db.pool)
            .await?;
        }

        let rows = sqlx::query_as::<_, UserQuest>(
            "SELECT * FROM user_quests WHERE user_id = ? AND (period_key = ? OR period_key = ?) ORDER BY cadence ASC, id ASC",
        )
        .bind(user_id)
        .bind(&d_key)
        .bind(&w_key)
        .fetch_all(&db.pool)
        .await?;
        Ok(rows)
    }

    /// Server-side validated quest progress increment.
    pub async fn advance(
        db: &Database,
        user_id: &str,
        quest_id: &str,
        delta: i64,
    ) -> VexoraResult<()> {
        if delta <= 0 {
            return Ok(());
        }
        let Some(def) = find_quest_def(quest_id) else {
            return Ok(());
        };
        let p_key = if def.cadence == "daily" {
            Self::current_daily_key()
        } else {
            Self::current_weekly_key()
        };
        Self::ensure_user_quests(db, user_id).await?;
        sqlx::query(
            r#"
            UPDATE user_quests
            SET progress = MIN(target, progress + ?),
                completed = CASE WHEN progress + ? >= target THEN 1 ELSE completed END,
                updated_at = ?
            WHERE user_id = ? AND quest_id = ? AND period_key = ? AND claimed = 0
            "#,
        )
        .bind(delta)
        .bind(delta)
        .bind(now_unix())
        .bind(user_id)
        .bind(quest_id)
        .bind(p_key)
        .execute(&db.pool)
        .await?;
        Ok(())
    }

    pub async fn claim_all_completed(
        db: &Database,
        user_id: &str,
    ) -> VexoraResult<(usize, i64, i64, i64)> {
        let quests = Self::ensure_user_quests(db, user_id).await?;
        let now = now_unix();
        let mut tx = db.pool.begin().await?;

        let mut count = 0usize;
        let mut coins = 0i64;
        let mut xp = 0i64;
        let mut bp_exp = 0i64;

        for q in quests {
            if q.completed != 0 && q.claimed == 0 {
                let res = sqlx::query(
                    "UPDATE user_quests SET claimed = 1, updated_at = ? WHERE id = ? AND claimed = 0 AND completed = 1",
                )
                .bind(now)
                .bind(q.id)
                .execute(&mut *tx)
                .await?;
                if res.rows_affected() > 0 {
                    if let Some(def) = find_quest_def(&q.quest_id) {
                        count += 1;
                        coins += def.reward_coins;
                        xp += def.reward_xp;
                        bp_exp += def.reward_bp_exp;
                    }
                }
            }
        }

        if count == 0 {
            return Err(VexoraError::Validation(
                "Belum ada quest yang selesai atau siap diklaim!".into(),
            ));
        }

        sqlx::query(
            "UPDATE players SET wallet = wallet + ?, total_earned = total_earned + ?, updated_at = ? WHERE user_id = ?",
        )
        .bind(coins)
        .bind(coins)
        .bind(now)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        Database::log_tx(&mut *tx, user_id, "quest_claim", coins, Some(&format!("count={count}"))).await?;
        tx.commit().await?;

        let _ = LevelingService::record_game_result(
            db,
            user_id,
            crate::models::GameId::Trivia,
            crate::models::GameOutcome::Draw,
            0,
            xp,
            0,
        )
        .await;
        let _ = BattlePassService::add_exp(db, user_id, bp_exp).await;

        Ok((count, coins, xp, bp_exp))
    }

    /// Rerolls one uncompleted daily quest progress/bonus once per day.
    pub async fn reroll_daily(db: &Database, user_id: &str) -> VexoraResult<String> {
        let d_key = Self::current_daily_key();
        let rows = Self::ensure_user_quests(db, user_id).await?;
        if rows.iter().any(|r| r.period_key == d_key && r.rerolled != 0) {
            return Err(VexoraError::Validation(
                "Kamu sudah menggunakan reroll harian hari ini!".into(),
            ));
        }
        let uncompleted: Vec<&UserQuest> = rows
            .iter()
            .filter(|r| r.period_key == d_key && r.completed == 0)
            .collect();
        if uncompleted.is_empty() {
            return Err(VexoraError::Validation("Semua daily quest sudah selesai!".into()));
        }
        let pick = {
            let mut rng = rand::rng();
            uncompleted[rng.random_range(0..uncompleted.len())]
        };
        let half = (pick.target / 2).max(1);
        sqlx::query(
            "UPDATE user_quests SET progress = MIN(target, progress + ?), completed = CASE WHEN progress + ? >= target THEN 1 ELSE completed END, rerolled = 1, updated_at = ? WHERE id = ?",
        )
        .bind(half)
        .bind(half)
        .bind(now_unix())
        .bind(pick.id)
        .execute(&db.pool)
        .await?;

        let title = find_quest_def(&pick.quest_id).map(|d| d.title).unwrap_or(&pick.quest_id);
        Ok(format!("🔄 Quest **{title}** mendapat boost progres **+{half}**!"))
    }
}
