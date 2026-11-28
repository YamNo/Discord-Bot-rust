use crate::database::Database;
use crate::models::{
    ACHIEVEMENTS, AchievementStatus, GameId, GameOutcome, GameRewardSummary, VexoraResult, Player,
};
use crate::utils::now_unix;
use std::collections::HashMap;

pub struct LevelingService;

impl LevelingService {
    /// XP required to advance from `level` to `level + 1`.
    pub const fn xp_for_next_level(level: i64) -> i64 {
        let lvl = if level < 1 { 1 } else { level };
        100 * lvl + 45 * lvl * (lvl - 1)
    }

    /// Bonus coins granted upon reaching `new_level`.
    pub const fn level_up_bonus(new_level: i64) -> i64 {
        new_level * 120
    }

    /// Atomically applies match rewards (coins, XP, boosters, level-up, game_stats, achievements).
    pub async fn record_game_result(
        db: &Database,
        user_id: &str,
        game: GameId,
        outcome: GameOutcome,
        coins_delta: i64,
        base_xp: i64,
        score: i64,
    ) -> VexoraResult<GameRewardSummary> {
        let now = now_unix();
        let mut tx = db.pool.begin().await?;

        let player = sqlx::query_as::<_, Player>("SELECT * FROM players WHERE user_id = ?")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await?;

        let xp_multiplier = if player.xp_boost_until > now { 2 } else { 1 };
        let actual_xp = (base_xp.max(0)) * xp_multiplier;

        let mut new_xp = player.xp + actual_xp;
        let mut new_level = player.level;
        let mut leveled_up_to = None;
        let mut level_up_bonus_total = 0i64;

        while new_xp >= Self::xp_for_next_level(new_level) {
            new_xp -= Self::xp_for_next_level(new_level);
            new_level += 1;
            leveled_up_to = Some(new_level);
            level_up_bonus_total += Self::level_up_bonus(new_level);
        }

        let (win_inc, loss_inc, draw_inc) = match outcome {
            GameOutcome::Win => (1, 0, 0),
            GameOutcome::Loss => (0, 1, 0),
            GameOutcome::Draw => (0, 0, 1),
        };

        let new_streak = match outcome {
            GameOutcome::Win => player.win_streak + 1,
            GameOutcome::Draw => player.win_streak,
            GameOutcome::Loss => 0,
        };
        let new_best_streak = player.best_win_streak.max(new_streak);

        let wallet_credit = coins_delta + level_up_bonus_total;
        let earned_add = coins_delta.max(0) + level_up_bonus_total;

        sqlx::query(
            r#"
            UPDATE players
            SET wallet = MAX(0, wallet + ?),
                xp = ?,
                level = ?,
                total_xp = total_xp + ?,
                total_wins = total_wins + ?,
                total_losses = total_losses + ?,
                total_draws = total_draws + ?,
                games_played = games_played + 1,
                win_streak = ?,
                best_win_streak = ?,
                total_earned = total_earned + ?,
                updated_at = ?
            WHERE user_id = ?
            "#,
        )
        .bind(wallet_credit)
        .bind(new_xp)
        .bind(new_level)
        .bind(actual_xp)
        .bind(win_inc)
        .bind(loss_inc)
        .bind(draw_inc)
        .bind(new_streak)
        .bind(new_best_streak)
        .bind(earned_add)
        .bind(now)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

        if coins_delta > 0 {
            Database::log_tx(&mut *tx, user_id, "game_win", coins_delta, Some(game.as_str())).await?;
        }
        if level_up_bonus_total > 0 {
            Database::log_tx(
                &mut *tx,
                user_id,
                "level_up",
                level_up_bonus_total,
                Some(&format!("level={new_level}")),
            )
            .await?;
        }

        // Upsert per-game statistics
        let existing_stat = sqlx::query_as::<_, crate::models::GameStat>(
            "SELECT * FROM game_stats WHERE user_id = ? AND game_id = ?",
        )
        .bind(user_id)
        .bind(game.as_str())
        .fetch_optional(&mut *tx)
        .await?;

        let (game_cur_streak, game_best_streak, best_score) = match existing_stat {
            Some(st) => {
                let cs = match outcome {
                    GameOutcome::Win => st.current_streak + 1,
                    GameOutcome::Draw => st.current_streak,
                    GameOutcome::Loss => 0,
                };
                (cs, st.best_streak.max(cs), st.best_score.max(score))
            }
            None => {
                let cs = i64::from(matches!(outcome, GameOutcome::Win));
                (cs, cs, score.max(0))
            }
        };

        sqlx::query(
            r#"
            INSERT INTO game_stats (
                user_id, game_id, played, wins, losses, draws,
                best_score, coins_won, xp_earned, current_streak, best_streak
            ) VALUES (?, ?, 1, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(user_id, game_id) DO UPDATE SET
                played = game_stats.played + 1,
                wins = game_stats.wins + excluded.wins,
                losses = game_stats.losses + excluded.losses,
                draws = game_stats.draws + excluded.draws,
                best_score = MAX(game_stats.best_score, excluded.best_score),
                coins_won = game_stats.coins_won + excluded.coins_won,
                xp_earned = game_stats.xp_earned + excluded.xp_earned,
                current_streak = ?,
                best_streak = ?
            "#,
        )
        .bind(user_id)
        .bind(game.as_str())
        .bind(win_inc)
        .bind(loss_inc)
        .bind(draw_inc)
        .bind(best_score)
        .bind(coins_delta.max(0))
        .bind(actual_xp)
        .bind(game_cur_streak)
        .bind(game_best_streak)
        .bind(game_cur_streak)
        .bind(game_best_streak)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        let newly_unlocked = Self::evaluate_achievements(db, user_id).await?;

        Ok(GameRewardSummary {
            outcome,
            coins_delta,
            xp_gained: actual_xp,
            leveled_up_to,
            level_up_bonus: level_up_bonus_total,
            newly_unlocked_achievements: newly_unlocked,
        })
    }

    /// Evaluates achievement conditions and persists newly unlocked badges.
    pub async fn evaluate_achievements(db: &Database, user_id: &str) -> VexoraResult<Vec<String>> {
        let statuses = Self::get_achievement_statuses(db, user_id).await?;
        let now = now_unix();
        let mut unlocked_names = Vec::new();

        for st in statuses {
            if !st.unlocked && st.progress_current >= st.progress_target {
                let res = sqlx::query(
                    r#"
                    INSERT OR IGNORE INTO player_achievements (user_id, achievement_id, unlocked_at, claimed)
                    VALUES (?, ?, ?, 0)
                    "#,
                )
                .bind(user_id)
                .bind(st.id)
                .bind(now)
                .execute(&db.pool)
                .await?;

                if res.rows_affected() > 0 {
                    unlocked_names.push(format!("{} {}", st.badge, st.name));
                }
            }
        }

        Ok(unlocked_names)
    }

    /// Computes live progress & unlock status for all 16 achievements.
    pub async fn get_achievement_statuses(
        db: &Database,
        user_id: &str,
    ) -> VexoraResult<Vec<AchievementStatus>> {
        let player = db.get_player(user_id).await?;
        let stats = db.get_game_stats(user_id).await?;
        let unlocked_rows = db.get_achievements(user_id).await?;

        let unlocked_map: HashMap<&str, bool> = unlocked_rows
            .iter()
            .map(|r| (r.achievement_id.as_str(), r.claimed != 0))
            .collect();
        let stat_map: HashMap<&str, &crate::models::GameStat> =
            stats.iter().map(|s| (s.game_id.as_str(), s)).collect();

        let wordle_wins = stat_map.get("wordle").map(|s| s.wins).unwrap_or(0);
        let brain_wins = stat_map.get("trivia").map(|s| s.wins).unwrap_or(0)
            + stat_map.get("quiz_battle").map(|s| s.wins).unwrap_or(0)
            + stat_map.get("math_battle").map(|s| s.wins).unwrap_or(0);
        let fishing_plays = stat_map.get("fishing").map(|s| s.played).unwrap_or(0);
        let mining_plays = stat_map.get("mining").map(|s| s.played).unwrap_or(0);
        let social_wins = stat_map.get("werewolf").map(|s| s.wins).unwrap_or(0)
            + stat_map.get("mafia").map(|s| s.wins).unwrap_or(0);

        let rpg_row: Option<(i64, i64, i64)> = sqlx::query_as(
            "SELECT adventures_done, dungeons_cleared, bosses_defeated FROM rpg_characters WHERE user_id = ?",
        )
        .bind(user_id)
        .fetch_optional(&db.pool)
        .await?;
        let (adv_done, dung_done, boss_done) = rpg_row.unwrap_or((0, 0, 0));

        let (pet_count,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM user_pets WHERE user_id = ?")
                .bind(user_id)
                .fetch_one(&db.pool)
                .await?;
        let (card_count,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM user_cards WHERE user_id = ?")
                .bind(user_id)
                .fetch_one(&db.pool)
                .await?;
        let (tourney_wins,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM tournament_rewards WHERE user_id = ? AND placement = 1",
        )
        .bind(user_id)
        .fetch_one(&db.pool)
        .await?;
        let (guild_count,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM guild_members WHERE user_id = ?")
                .bind(user_id)
                .fetch_one(&db.pool)
                .await?;

        let mut list = Vec::with_capacity(ACHIEVEMENTS.len());
        for def in ACHIEVEMENTS {
            let (cur, target) = match def.id {
                "first_blood" => (player.total_wins, 1),
                "veteran_10" => (player.total_wins, 10),
                "champion_50" => (player.total_wins, 50),
                "streak_5" => (player.best_win_streak, 5),
                "wordle_master" => (wordle_wins, 3),
                "brainiac" => (brain_wins, 5),
                "angler_pro" => (fishing_plays, 10),
                "deep_miner" => (mining_plays, 10),
                "social_deduction" => (social_wins, 1),
                "level_5" => (player.level, 5),
                "level_10" => (player.level, 10),
                "rich_5k" => (player.net_worth(), 5_000),
                "rich_25k" => (player.net_worth(), 25_000),
                "daily_streak_3" => (player.daily_streak, 3),
                "gamer_25" => (player.games_played, 25),
                "high_roller" => (player.total_wagered, 5_000),
                "dungeon_explorer" => (adv_done + dung_done, 5),
                "pet_collector" => (pet_count, 3),
                "legendary_hunter" => (boss_done, 3),
                "tournament_champ" => (tourney_wins, 1),
                "guild_legend" => (guild_count, 1),
                "card_collector" => (card_count, 5),
                "veteran_player" => (player.games_played, 100),
                "prestige_1" => (player.prestige_level, 1),
                _ => (0, 1),
            };

            let unlocked_entry = unlocked_map.get(def.id).copied();
            list.push(AchievementStatus {
                id: def.id,
                name: def.name,
                badge: def.badge,
                description: def.description,
                reward_coins: def.reward_coins,
                reward_xp: def.reward_xp,
                unlocked: unlocked_entry.is_some(),
                claimed: unlocked_entry.unwrap_or(false),
                progress_current: cur.min(target),
                progress_target: target,
            });
        }
        Ok(list)
    }

    /// Atomically claims all unlocked, unclaimed achievement rewards!
    pub async fn claim_all_achievements(
        db: &Database,
        user_id: &str,
    ) -> VexoraResult<(usize, i64, i64, Option<i64>)> {
        let _ = Self::evaluate_achievements(db, user_id).await?;
        let now = now_unix();

        let mut tx = db.pool.begin().await?;
        let unclaimed = sqlx::query_as::<_, crate::models::PlayerAchievement>(
            "SELECT * FROM player_achievements WHERE user_id = ? AND claimed = 0",
        )
        .bind(user_id)
        .fetch_all(&mut *tx)
        .await?;

        if unclaimed.is_empty() {
            return Ok((0, 0, 0, None));
        }

        let mut total_coins = 0i64;
        let mut total_xp = 0i64;
        let mut claimed_count = 0usize;

        for row in &unclaimed {
            if let Some(def) = ACHIEVEMENTS.iter().find(|a| a.id == row.achievement_id) {
                let res = sqlx::query(
                    "UPDATE player_achievements SET claimed = 1 WHERE user_id = ? AND achievement_id = ? AND claimed = 0",
                )
                .bind(user_id)
                .bind(&row.achievement_id)
                .execute(&mut *tx)
                .await?;
                if res.rows_affected() > 0 {
                    total_coins += def.reward_coins;
                    total_xp += def.reward_xp;
                    claimed_count += 1;
                }
            }
        }

        if claimed_count == 0 {
            return Ok((0, 0, 0, None));
        }

        let player = sqlx::query_as::<_, Player>("SELECT * FROM players WHERE user_id = ?")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await?;

        let mut new_xp = player.xp + total_xp;
        let mut new_level = player.level;
        let mut leveled_up_to = None;
        let mut lvl_bonus = 0i64;
        while new_xp >= Self::xp_for_next_level(new_level) {
            new_xp -= Self::xp_for_next_level(new_level);
            new_level += 1;
            leveled_up_to = Some(new_level);
            lvl_bonus += Self::level_up_bonus(new_level);
        }

        let final_coins = total_coins + lvl_bonus;
        sqlx::query(
            r#"
            UPDATE players
            SET wallet = wallet + ?,
                xp = ?,
                level = ?,
                total_xp = total_xp + ?,
                total_earned = total_earned + ?,
                updated_at = ?
            WHERE user_id = ?
            "#,
        )
        .bind(final_coins)
        .bind(new_xp)
        .bind(new_level)
        .bind(total_xp)
        .bind(final_coins)
        .bind(now)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

        Database::log_tx(
            &mut *tx,
            user_id,
            "achievement",
            final_coins,
            Some(&format!("count={claimed_count}")),
        )
        .await?;
        tx.commit().await?;

        Ok((claimed_count, final_coins, total_xp, leveled_up_to))
    }
}
