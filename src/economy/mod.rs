use crate::database::Database;
use crate::leveling::LevelingService;
use crate::models::{EconomyReceipt, ItemKind, VexoraError, VexoraResult, find_shop_item};
use crate::utils::{Lang, format_coins, now_unix, tr};
use rand::RngExt;

pub const DAILY_COOLDOWN_SECS: i64 = 86_400;
pub const WEEKLY_COOLDOWN_SECS: i64 = 604_800;
pub const WORK_COOLDOWN_SECS: i64 = 900;

pub struct EconomyService;

impl EconomyService {
    /// Claims daily reward with streak bonus (24h cooldown, streak keeps if claimed within 48h).
    pub async fn claim_daily(db: &Database, user_id: &str) -> VexoraResult<EconomyReceipt> {
        Self::claim_daily_lang(db, user_id, Lang::En).await
    }

    pub async fn claim_daily_lang(db: &Database, user_id: &str, lang: Lang) -> VexoraResult<EconomyReceipt> {
        Self::claim_daily_in_guild(db, user_id, None, lang).await
    }

    pub async fn claim_daily_in_guild(
        db: &Database,
        user_id: &str,
        guild_id: Option<&str>,
        lang: Lang,
    ) -> VexoraResult<EconomyReceipt> {
        let rem = db.remaining_cooldown(user_id, "daily").await?;
        if rem > 0 {
            return Err(VexoraError::CooldownActive {
                remaining_secs: rem,
            });
        }

        let now = now_unix();
        let prev = db.last_cooldown_usage(user_id, "daily").await?;
        let player = db.get_player(user_id).await?;

        let new_streak = match prev {
            Some((_, last_used)) if (now - last_used) <= DAILY_COOLDOWN_SECS * 2 => {
                player.daily_streak + 1
            }
            _ => 1,
        };

        let streak_bonus = ((new_streak - 1) * 60).min(600);
        let level_bonus = (player.level - 1) * 25;
        let premium_bonus = crate::premium::PremiumService::daily_bonus_for(db, guild_id, user_id).await;
        let reward = 350 + streak_bonus + level_bonus + premium_bonus;

        let mut tx = db.pool.begin().await?;
        sqlx::query(
            r#"
            UPDATE players
            SET wallet = wallet + ?,
                total_earned = total_earned + ?,
                daily_streak = ?,
                updated_at = ?
            WHERE user_id = ?
            "#,
        )
        .bind(reward)
        .bind(reward)
        .bind(new_streak)
        .bind(now)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

        Database::log_tx(
            &mut *tx,
            user_id,
            "daily",
            reward,
            Some(&format!("streak={new_streak}")),
        )
        .await?;
        tx.commit().await?;

        db.set_cooldown(user_id, "daily", DAILY_COOLDOWN_SECS)
            .await?;
        let _ = LevelingService::evaluate_achievements(db, user_id).await;
        let updated = db.get_player(user_id).await?;

        Ok(EconomyReceipt {
            title: tr(lang, "Daily Reward Claimed!", "Daily Reward Diklaim!").into(),
            description: match lang {
                Lang::En => format!(
                    "🪙 You received **+{} Coins**!\n🔥 Daily Streak: **{} days** (Streak bonus +{}, Level bonus +{}, Premium bonus +{})",
                    format_coins(reward),
                    new_streak,
                    format_coins(streak_bonus),
                    format_coins(level_bonus),
                    format_coins(premium_bonus)
                ),
                Lang::Id => format!(
                    "🪙 Kamu menerima **+{} Coins**!\n🔥 Daily Streak: **{} hari** (Bonus streak +{}, Bonus level +{}, Bonus premium +{})",
                    format_coins(reward),
                    new_streak,
                    format_coins(streak_bonus),
                    format_coins(level_bonus),
                    format_coins(premium_bonus)
                ),
            },
            amount_delta: reward,
            new_wallet: updated.wallet,
            new_bank: updated.bank,
        })
    }

    /// Claims weekly reward (7d cooldown).
    pub async fn claim_weekly(db: &Database, user_id: &str) -> VexoraResult<EconomyReceipt> {
        Self::claim_weekly_lang(db, user_id, Lang::En).await
    }

    pub async fn claim_weekly_lang(db: &Database, user_id: &str, lang: Lang) -> VexoraResult<EconomyReceipt> {
        let rem = db.remaining_cooldown(user_id, "weekly").await?;
        if rem > 0 {
            return Err(VexoraError::CooldownActive {
                remaining_secs: rem,
            });
        }

        let player = db.get_player(user_id).await?;
        let reward = 1_500 + (player.level - 1) * 150;
        let now = now_unix();

        let mut tx = db.pool.begin().await?;
        sqlx::query(
            "UPDATE players SET wallet = wallet + ?, total_earned = total_earned + ?, updated_at = ? WHERE user_id = ?",
        )
        .bind(reward)
        .bind(reward)
        .bind(now)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        Database::log_tx(&mut *tx, user_id, "weekly", reward, None).await?;
        tx.commit().await?;

        db.set_cooldown(user_id, "weekly", WEEKLY_COOLDOWN_SECS)
            .await?;
        let _ = LevelingService::evaluate_achievements(db, user_id).await;
        let updated = db.get_player(user_id).await?;

        Ok(EconomyReceipt {
            title: tr(lang, "Weekly Reward Claimed!", "Weekly Reward Diklaim!").into(),
            description: match lang {
                Lang::En => format!(
                    "🎁 Weekly bonus of **+{} Coins** added straight to your Wallet!",
                    format_coins(reward)
                ),
                Lang::Id => format!(
                    "🎁 Bonus mingguan sebesar **+{} Coins** langsung masuk ke Wallet-mu!",
                    format_coins(reward)
                ),
            },
            amount_delta: reward,
            new_wallet: updated.wallet,
            new_bank: updated.bank,
        })
    }

    /// Performs a cyber job for coins (15m cooldown).
    pub async fn work(db: &Database, user_id: &str) -> VexoraResult<EconomyReceipt> {
        Self::work_lang(db, user_id, Lang::En).await
    }

    pub async fn work_lang(db: &Database, user_id: &str, lang: Lang) -> VexoraResult<EconomyReceipt> {
        let rem = db.remaining_cooldown(user_id, "work").await?;
        if rem > 0 {
            return Err(VexoraError::CooldownActive {
                remaining_secs: rem,
            });
        }

        const JOBS: &[(&str, &str, &str)] = &[
            ("Cyber Security Audit", "patched Guild network vulnerabilities", "menambal celah jaringan Guild"),
            ("Esports Tournament Caster", "hosted the grand finals broadcast", "memandu siaran grand final"),
            ("Rust Systems Engineer", "optimized the async bot shard", "mengoptimalkan shard async bot"),
            ("Arena Referee", "officiated leaderboard matches", "memimpin pertandingan leaderboard"),
            ("Data Vault Courier", "escorted Vexora crystal transfers", "mengawal transaksi kristal Vexora"),
        ];

        let (job_title, job_desc_en, job_desc_id, base_pay) = {
            let mut rng = rand::rng();
            let idx = rng.random_range(0..JOBS.len());
            let pay = rng.random_range(140..=280);
            (JOBS[idx].0, JOBS[idx].1, JOBS[idx].2, pay)
        };

        let player = db.get_player(user_id).await?;
        let level_bonus = (player.level - 1) * 18;
        let reward = base_pay + level_bonus;
        let now = now_unix();

        let mut tx = db.pool.begin().await?;
        sqlx::query(
            "UPDATE players SET wallet = wallet + ?, total_earned = total_earned + ?, updated_at = ? WHERE user_id = ?",
        )
        .bind(reward)
        .bind(reward)
        .bind(now)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        Database::log_tx(&mut *tx, user_id, "work", reward, Some(job_title)).await?;
        tx.commit().await?;

        db.set_cooldown(user_id, "work", WORK_COOLDOWN_SECS).await?;
        let _ = LevelingService::evaluate_achievements(db, user_id).await;
        let updated = db.get_player(user_id).await?;

        Ok(EconomyReceipt {
            title: match lang {
                Lang::En => format!("Shift Complete: {job_title}"),
                Lang::Id => format!("Shift Selesai: {job_title}"),
            },
            description: match lang {
                Lang::En => format!(
                    "💼 You **{job_desc_en}** and earned **+{} Coins**!",
                    format_coins(reward)
                ),
                Lang::Id => format!(
                    "💼 Kamu berhasil **{job_desc_id}** dan memperoleh **+{} Coins**!",
                    format_coins(reward)
                ),
            },
            amount_delta: reward,
            new_wallet: updated.wallet,
            new_bank: updated.bank,
        })
    }

    /// Deposits coins from wallet into bank atomically.
    pub async fn deposit(db: &Database, user_id: &str, amount: i64) -> VexoraResult<EconomyReceipt> {
        Self::deposit_lang(db, user_id, amount, Lang::En).await
    }

    pub async fn deposit_lang(db: &Database, user_id: &str, amount: i64, lang: Lang) -> VexoraResult<EconomyReceipt> {
        if amount <= 0 {
            return Err(VexoraError::Validation(
                tr(lang, "Deposit amount must be positive.", "Jumlah deposit harus positif.").into(),
            ));
        }

        let mut tx = db.pool.begin().await?;
        let player = sqlx::query_as::<_, crate::models::Player>("SELECT * FROM players WHERE user_id = ?")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await?;

        if player.wallet < amount {
            return Err(VexoraError::InsufficientFunds {
                needed: amount,
                available: player.wallet,
            });
        }
        let free_space = (player.bank_capacity - player.bank).max(0);
        if free_space <= 0 {
            return Err(VexoraError::Validation(
                tr(
                    lang,
                    "Your Bank Vault is full! Buy **Cyber Bank Vault** in `/shop` to expand capacity.",
                    "Brankas Bank penuh! Beli **Cyber Bank Vault** di `/shop` untuk memperbesar kapasitas.",
                )
                .into(),
            ));
        }
        let actual = amount.min(free_space);
        let now = now_unix();

        let res = sqlx::query(
            "UPDATE players SET wallet = wallet - ?, bank = bank + ?, updated_at = ? WHERE user_id = ? AND wallet >= ?",
        )
        .bind(actual)
        .bind(actual)
        .bind(now)
        .bind(user_id)
        .bind(actual)
        .execute(&mut *tx)
        .await?;

        if res.rows_affected() == 0 {
            return Err(VexoraError::InsufficientFunds {
                needed: actual,
                available: player.wallet,
            });
        }

        Database::log_tx(&mut *tx, user_id, "deposit", actual, None).await?;
        tx.commit().await?;

        let updated = db.get_player(user_id).await?;
        Ok(EconomyReceipt {
            title: tr(lang, "Deposit Successful", "Deposit Berhasil").into(),
            description: match lang {
                Lang::En => format!(
                    "🏦 **{} Coins** deposited to your Bank.\nBank Capacity: **{} / {}**",
                    format_coins(actual),
                    format_coins(updated.bank),
                    format_coins(updated.bank_capacity)
                ),
                Lang::Id => format!(
                    "🏦 **{} Coins** berhasil disimpan ke Bank.\nKapasitas Bank: **{} / {}**",
                    format_coins(actual),
                    format_coins(updated.bank),
                    format_coins(updated.bank_capacity)
                ),
            },
            amount_delta: actual,
            new_wallet: updated.wallet,
            new_bank: updated.bank,
        })
    }

    /// Withdraws coins from bank to wallet atomically.
    pub async fn withdraw(db: &Database, user_id: &str, amount: i64) -> VexoraResult<EconomyReceipt> {
        Self::withdraw_lang(db, user_id, amount, Lang::En).await
    }

    pub async fn withdraw_lang(db: &Database, user_id: &str, amount: i64, lang: Lang) -> VexoraResult<EconomyReceipt> {
        if amount <= 0 {
            return Err(VexoraError::Validation(
                tr(lang, "Withdrawal amount must be positive.", "Jumlah penarikan harus positif.").into(),
            ));
        }

        let mut tx = db.pool.begin().await?;
        let player = sqlx::query_as::<_, crate::models::Player>("SELECT * FROM players WHERE user_id = ?")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await?;

        if player.bank < amount {
            return Err(VexoraError::InsufficientFunds {
                needed: amount,
                available: player.bank,
            });
        }
        let now = now_unix();

        let res = sqlx::query(
            "UPDATE players SET bank = bank - ?, wallet = wallet + ?, updated_at = ? WHERE user_id = ? AND bank >= ?",
        )
        .bind(amount)
        .bind(amount)
        .bind(now)
        .bind(user_id)
        .bind(amount)
        .execute(&mut *tx)
        .await?;

        if res.rows_affected() == 0 {
            return Err(VexoraError::InsufficientFunds {
                needed: amount,
                available: player.bank,
            });
        }

        Database::log_tx(&mut *tx, user_id, "withdraw", amount, None).await?;
        tx.commit().await?;

        let updated = db.get_player(user_id).await?;
        Ok(EconomyReceipt {
            title: tr(lang, "Withdrawal Successful", "Penarikan Berhasil").into(),
            description: match lang {
                Lang::En => format!(
                    "💸 **{} Coins** withdrawn from Bank to Wallet.",
                    format_coins(amount)
                ),
                Lang::Id => format!(
                    "💸 **{} Coins** berhasil ditarik dari Bank ke Wallet.",
                    format_coins(amount)
                ),
            },
            amount_delta: amount,
            new_wallet: updated.wallet,
            new_bank: updated.bank,
        })
    }

    /// Atomically transfers coins between two players.
    pub async fn transfer(
        db: &Database,
        from_id: &str,
        to_id: &str,
        to_username: &str,
        to_display_name: &str,
        amount: i64,
    ) -> VexoraResult<EconomyReceipt> {
        Self::transfer_lang(db, from_id, to_id, to_username, to_display_name, amount, Lang::En).await
    }

    pub async fn transfer_lang(
        db: &Database,
        from_id: &str,
        to_id: &str,
        to_username: &str,
        to_display_name: &str,
        amount: i64,
        lang: Lang,
    ) -> VexoraResult<EconomyReceipt> {
        if from_id == to_id {
            return Err(VexoraError::Validation(
                tr(lang, "You cannot transfer coins to yourself.", "Tidak bisa mentransfer coin ke dirimu sendiri.").into(),
            ));
        }
        if amount <= 0 {
            return Err(VexoraError::Validation(
                tr(lang, "Transfer amount must be greater than 0.", "Jumlah transfer harus lebih dari 0.").into(),
            ));
        }

        db.ensure_player(to_id, to_username, to_display_name, None)
            .await?;

        let mut tx = db.pool.begin().await?;
        let sender = sqlx::query_as::<_, crate::models::Player>("SELECT * FROM players WHERE user_id = ?")
            .bind(from_id)
            .fetch_one(&mut *tx)
            .await?;

        if sender.wallet < amount {
            return Err(VexoraError::InsufficientFunds {
                needed: amount,
                available: sender.wallet,
            });
        }

        let now = now_unix();
        let res = sqlx::query(
            "UPDATE players SET wallet = wallet - ?, updated_at = ? WHERE user_id = ? AND wallet >= ?",
        )
        .bind(amount)
        .bind(now)
        .bind(from_id)
        .bind(amount)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(VexoraError::InsufficientFunds {
                needed: amount,
                available: sender.wallet,
            });
        }

        sqlx::query(
            "UPDATE players SET wallet = wallet + ?, total_earned = total_earned + ?, updated_at = ? WHERE user_id = ?",
        )
        .bind(amount)
        .bind(amount)
        .bind(now)
        .bind(to_id)
        .execute(&mut *tx)
        .await?;

        Database::log_tx(&mut *tx, from_id, "transfer_out", -amount, Some(to_id)).await?;
        Database::log_tx(&mut *tx, to_id, "transfer_in", amount, Some(from_id)).await?;
        tx.commit().await?;

        let updated = db.get_player(from_id).await?;
        Ok(EconomyReceipt {
            title: tr(lang, "Coin Transfer Successful", "Transfer Coin Berhasil").into(),
            description: match lang {
                Lang::En => format!(
                    "💸 Sent **{} Coins** to **{to_display_name}** (<@{to_id}>).",
                    format_coins(amount)
                ),
                Lang::Id => format!(
                    "💸 Mengirim **{} Coins** ke **{to_display_name}** (<@{to_id}>).",
                    format_coins(amount)
                ),
            },
            amount_delta: -amount,
            new_wallet: updated.wallet,
            new_bank: updated.bank,
        })
    }

    /// Atomically escrows a wager from the player's wallet when starting a bet game.
    pub async fn escrow_bet(
        db: &Database,
        user_id: &str,
        amount: i64,
        game_label: &str,
    ) -> VexoraResult<()> {
        if amount <= 0 {
            return Ok(());
        }
        let mut tx = db.pool.begin().await?;
        let now = now_unix();
        let res = sqlx::query(
            "UPDATE players SET wallet = wallet - ?, total_wagered = total_wagered + ?, updated_at = ? WHERE user_id = ? AND wallet >= ?",
        )
        .bind(amount)
        .bind(amount)
        .bind(now)
        .bind(user_id)
        .bind(amount)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            let p = sqlx::query_as::<_, crate::models::Player>("SELECT * FROM players WHERE user_id = ?")
                .bind(user_id)
                .fetch_one(&mut *tx)
                .await?;
            return Err(VexoraError::InsufficientFunds {
                needed: amount,
                available: p.wallet,
            });
        }
        Database::log_tx(&mut *tx, user_id, "game_bet", -amount, Some(game_label)).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Atomically credits coins to a player's wallet.
    pub async fn credit_coins(
        db: &Database,
        user_id: &str,
        amount: i64,
        tx_type: &str,
        meta: Option<&str>,
    ) -> VexoraResult<()> {
        if amount <= 0 {
            return Ok(());
        }
        let mut tx = db.pool.begin().await?;
        let now = now_unix();
        sqlx::query(
            "UPDATE players SET wallet = wallet + ?, total_earned = total_earned + ?, updated_at = ? WHERE user_id = ?",
        )
        .bind(amount)
        .bind(amount)
        .bind(now)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        Database::log_tx(&mut *tx, user_id, tx_type, amount, meta).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Purchases an item from the Shop catalog atomically.
    pub async fn buy_item(
        db: &Database,
        user_id: &str,
        item_id: &str,
        quantity: i64,
    ) -> VexoraResult<EconomyReceipt> {
        Self::buy_item_lang(db, user_id, item_id, quantity, Lang::En).await
    }

    pub async fn buy_item_lang(
        db: &Database,
        user_id: &str,
        item_id: &str,
        quantity: i64,
        lang: Lang,
    ) -> VexoraResult<EconomyReceipt> {
        let item = find_shop_item(item_id).ok_or_else(|| {
            VexoraError::NotFound(match lang {
                Lang::En => format!("Item `{item_id}` does not exist in the Shop."),
                Lang::Id => format!("Item `{item_id}` tidak ada di Shop."),
            })
        })?;
        if quantity <= 0 || quantity > 50 {
            return Err(VexoraError::Validation(
                tr(lang, "Purchase quantity must be between 1 and 50.", "Kuantitas pembelian harus antara 1 dan 50.").into(),
            ));
        }

        let total_cost = item.price.saturating_mul(quantity);
        let now = now_unix();

        let mut tx = db.pool.begin().await?;
        let player = sqlx::query_as::<_, crate::models::Player>("SELECT * FROM players WHERE user_id = ?")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await?;

        if player.wallet < total_cost {
            return Err(VexoraError::InsufficientFunds {
                needed: total_cost,
                available: player.wallet,
            });
        }

        let res = sqlx::query(
            "UPDATE players SET wallet = wallet - ?, updated_at = ? WHERE user_id = ? AND wallet >= ?",
        )
        .bind(total_cost)
        .bind(now)
        .bind(user_id)
        .bind(total_cost)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(VexoraError::InsufficientFunds {
                needed: total_cost,
                available: player.wallet,
            });
        }

        let extra_msg = match item.kind {
            ItemKind::VaultUpgrade => {
                let extra_cap = item.power_bonus.saturating_mul(quantity);
                sqlx::query("UPDATE players SET bank_capacity = bank_capacity + ? WHERE user_id = ?")
                    .bind(extra_cap)
                    .bind(user_id)
                    .execute(&mut *tx)
                    .await?;
                match lang {
                    Lang::En => format!(
                        "Bank capacity permanently increased by **+{} Coins**!",
                        format_coins(extra_cap)
                    ),
                    Lang::Id => format!(
                        "Kapasitas Bank bertambah **+{} Coins** secara permanen!",
                        format_coins(extra_cap)
                    ),
                }
            }
            _ => {
                sqlx::query(
                    r#"
                    INSERT INTO inventory (user_id, item_id, quantity, acquired_at)
                    VALUES (?, ?, ?, ?)
                    ON CONFLICT(user_id, item_id) DO UPDATE SET
                        quantity = inventory.quantity + excluded.quantity,
                        acquired_at = excluded.acquired_at
                    "#,
                )
                .bind(user_id)
                .bind(item.id)
                .bind(quantity)
                .bind(now)
                .execute(&mut *tx)
                .await?;

                // Auto-equip gear/badge if slot is empty
                match item.kind {
                    ItemKind::FishingRod if player.equipped_rod.is_none() => {
                        sqlx::query("UPDATE players SET equipped_rod = ? WHERE user_id = ?")
                            .bind(item.id)
                            .bind(user_id)
                            .execute(&mut *tx)
                            .await?;
                    }
                    ItemKind::Pickaxe if player.equipped_pickaxe.is_none() => {
                        sqlx::query("UPDATE players SET equipped_pickaxe = ? WHERE user_id = ?")
                            .bind(item.id)
                            .bind(user_id)
                            .execute(&mut *tx)
                            .await?;
                    }
                    ItemKind::Badge if player.equipped_badge.is_none() => {
                        sqlx::query("UPDATE players SET equipped_badge = ? WHERE user_id = ?")
                            .bind(item.id)
                            .bind(user_id)
                            .execute(&mut *tx)
                            .await?;
                    }
                    _ => {}
                }

                tr(
                    lang,
                    "Item has been added to your `/inventory`!",
                    "Item telah ditambahkan ke `/inventory` milikmu!",
                )
                .to_string()
            }
        };

        Database::log_tx(
            &mut *tx,
            user_id,
            "shop_buy",
            -total_cost,
            Some(&format!("{}x{}", item.id, quantity)),
        )
        .await?;
        tx.commit().await?;

        let updated = db.get_player(user_id).await?;
        Ok(EconomyReceipt {
            title: match lang {
                Lang::En => format!("Purchase Successful: {} {}", item.emoji, item.name),
                Lang::Id => format!("Pembelian Berhasil: {} {}", item.emoji, item.name),
            },
            description: match lang {
                Lang::En => format!(
                    "🛒 Bought **{}x {} {}** for **{} Coins**.\n{extra_msg}",
                    quantity,
                    item.emoji,
                    item.name,
                    format_coins(total_cost)
                ),
                Lang::Id => format!(
                    "🛒 Membeli **{}x {} {}** seharga **{} Coins**.\n{extra_msg}",
                    quantity,
                    item.emoji,
                    item.name,
                    format_coins(total_cost)
                ),
            },
            amount_delta: -total_cost,
            new_wallet: updated.wallet,
            new_bank: updated.bank,
        })
    }

    /// Equips or consumes an owned item from Inventory.
    pub async fn use_or_equip_item(
        db: &Database,
        user_id: &str,
        item_id: &str,
    ) -> VexoraResult<EconomyReceipt> {
        Self::use_or_equip_item_lang(db, user_id, item_id, Lang::En).await
    }

    pub async fn use_or_equip_item_lang(
        db: &Database,
        user_id: &str,
        item_id: &str,
        lang: Lang,
    ) -> VexoraResult<EconomyReceipt> {
        let item = find_shop_item(item_id).ok_or_else(|| {
            VexoraError::NotFound(match lang {
                Lang::En => format!("Unknown item `{item_id}`."),
                Lang::Id => format!("Item `{item_id}` tidak dikenali."),
            })
        })?;

        let mut tx = db.pool.begin().await?;
        let row: Option<(i64,)> =
            sqlx::query_as("SELECT quantity FROM inventory WHERE user_id = ? AND item_id = ?")
                .bind(user_id)
                .bind(item_id)
                .fetch_optional(&mut *tx)
                .await?;
        let qty = row.map(|(q,)| q).unwrap_or(0);
        if qty <= 0 {
            return Err(VexoraError::Validation(match lang {
                Lang::En => format!("You do not own **{} {}** in your inventory.", item.emoji, item.name),
                Lang::Id => format!("Kamu tidak memiliki **{} {}** di inventory.", item.emoji, item.name),
            }));
        }

        let now = now_unix();
        let mut amount_delta = 0;
        let desc = match item.kind {
            ItemKind::FishingRod => {
                sqlx::query("UPDATE players SET equipped_rod = ?, updated_at = ? WHERE user_id = ?")
                    .bind(item.id)
                    .bind(now)
                    .bind(user_id)
                    .execute(&mut *tx)
                    .await?;
                match lang {
                    Lang::En => format!("🎣 **{}** is now equipped as your active rod!", item.name),
                    Lang::Id => format!("🎣 **{}** sekarang terpasang sebagai joran aktif!", item.name),
                }
            }
            ItemKind::Pickaxe => {
                sqlx::query(
                    "UPDATE players SET equipped_pickaxe = ?, updated_at = ? WHERE user_id = ?",
                )
                .bind(item.id)
                .bind(now)
                .bind(user_id)
                .execute(&mut *tx)
                .await?;
                match lang {
                    Lang::En => format!("⛏️ **{}** is now equipped as your active pickaxe!", item.name),
                    Lang::Id => format!("⛏️ **{}** sekarang terpasang sebagai alat tambang aktif!", item.name),
                }
            }
            ItemKind::Badge => {
                sqlx::query(
                    "UPDATE players SET equipped_badge = ?, updated_at = ? WHERE user_id = ?",
                )
                .bind(item.id)
                .bind(now)
                .bind(user_id)
                .execute(&mut *tx)
                .await?;
                match lang {
                    Lang::En => format!("{} **{}** is now displayed on your Profile Card!", item.emoji, item.name),
                    Lang::Id => format!("{} **{}** sekarang dipasang di Profile Card milikmu!", item.emoji, item.name),
                }
            }
            ItemKind::XpBooster => {
                let res = sqlx::query(
                    "UPDATE inventory SET quantity = quantity - 1 WHERE user_id = ? AND item_id = ? AND quantity >= 1",
                )
                .bind(user_id)
                .bind(item.id)
                .execute(&mut *tx)
                .await?;
                if res.rows_affected() == 0 {
                    return Err(VexoraError::Validation(tr(lang, "Out of item!", "Item habis!").into()));
                }
                let p = sqlx::query_as::<_, crate::models::Player>(
                    "SELECT * FROM players WHERE user_id = ?",
                )
                .bind(user_id)
                .fetch_one(&mut *tx)
                .await?;
                let new_until = p.xp_boost_until.max(now) + item.power_bonus;
                sqlx::query("UPDATE players SET xp_boost_until = ?, updated_at = ? WHERE user_id = ?")
                    .bind(new_until)
                    .bind(now)
                    .bind(user_id)
                    .execute(&mut *tx)
                    .await?;
                tr(
                    lang,
                    "⚡ **2x XP Booster activated for +1 hour!** Play games now for double XP!",
                    "⚡ **2x XP Booster aktif selama +1 jam!** Mainkan game sekarang untuk XP ganda!",
                )
                .to_string()
            }
            ItemKind::LuckBooster => {
                let res = sqlx::query(
                    "UPDATE inventory SET quantity = quantity - 1 WHERE user_id = ? AND item_id = ? AND quantity >= 1",
                )
                .bind(user_id)
                .bind(item.id)
                .execute(&mut *tx)
                .await?;
                if res.rows_affected() == 0 {
                    return Err(VexoraError::Validation(tr(lang, "Out of item!", "Item habis!").into()));
                }
                let p = sqlx::query_as::<_, crate::models::Player>(
                    "SELECT * FROM players WHERE user_id = ?",
                )
                .bind(user_id)
                .fetch_one(&mut *tx)
                .await?;
                let new_until = p.luck_boost_until.max(now) + item.power_bonus;
                sqlx::query(
                    "UPDATE players SET luck_boost_until = ?, updated_at = ? WHERE user_id = ?",
                )
                .bind(new_until)
                .bind(now)
                .bind(user_id)
                .execute(&mut *tx)
                .await?;
                tr(
                    lang,
                    "🍀 **Neon Clover Luck (+20%) activated for +1 hour!**",
                    "🍀 **Neon Clover Luck (+20%) aktif selama +1 jam!**",
                )
                .to_string()
            }
            ItemKind::MysteryCrate => {
                let res = sqlx::query(
                    "UPDATE inventory SET quantity = quantity - 1 WHERE user_id = ? AND item_id = ? AND quantity >= 1",
                )
                .bind(user_id)
                .bind(item.id)
                .execute(&mut *tx)
                .await?;
                if res.rows_affected() == 0 {
                    return Err(VexoraError::Validation(tr(lang, "Out of crates!", "Crate habis!").into()));
                }
                let roll = {
                    let mut rng = rand::rng();
                    rng.random_range(1..=100)
                };
                if roll <= 15 {
                    let jackpot = 2200;
                    amount_delta = jackpot;
                    sqlx::query(
                        "UPDATE players SET wallet = wallet + ?, total_earned = total_earned + ?, updated_at = ? WHERE user_id = ?",
                    )
                    .bind(jackpot)
                    .bind(jackpot)
                    .bind(now)
                    .bind(user_id)
                    .execute(&mut *tx)
                    .await?;
                    Database::log_tx(&mut *tx, user_id, "crate", jackpot, Some("jackpot")).await?;
                    match lang {
                        Lang::En => format!(
                            "🌟 **MYTHIC DROP!** You opened a Vexora Mystery Crate and won **+{} Coins**!",
                            format_coins(jackpot)
                        ),
                        Lang::Id => format!(
                            "🌟 **MYTHIC DROP!** Kamu membuka Vexora Mystery Crate dan memenangkan **+{} Coins**!",
                            format_coins(jackpot)
                        ),
                    }
                } else if roll <= 40 {
                    let bonus = 350;
                    amount_delta = bonus;
                    sqlx::query(
                        "UPDATE players SET wallet = wallet + ?, total_earned = total_earned + ?, updated_at = ? WHERE user_id = ?",
                    )
                    .bind(bonus)
                    .bind(bonus)
                    .bind(now)
                    .bind(user_id)
                    .execute(&mut *tx)
                    .await?;
                    sqlx::query(
                        r#"
                        INSERT INTO inventory (user_id, item_id, quantity, acquired_at)
                        VALUES (?, 'boost_xp_1h', 1, ?)
                        ON CONFLICT(user_id, item_id) DO UPDATE SET quantity = inventory.quantity + 1
                        "#,
                    )
                    .bind(user_id)
                    .bind(now)
                    .execute(&mut *tx)
                    .await?;
                    Database::log_tx(&mut *tx, user_id, "crate", bonus, Some("xp_chip")).await?;
                    tr(
                        lang,
                        "⚡ **RARE DROP!** Received **1x Overdrive XP Chip** + **350 Coins**!",
                        "⚡ **RARE DROP!** Mendapat **1x Overdrive XP Chip** + **350 Coins**!",
                    )
                    .into()
                } else {
                    let coins = {
                        let mut rng = rand::rng();
                        rng.random_range(300..=1100)
                    };
                    amount_delta = coins;
                    sqlx::query(
                        "UPDATE players SET wallet = wallet + ?, total_earned = total_earned + ?, updated_at = ? WHERE user_id = ?",
                    )
                    .bind(coins)
                    .bind(coins)
                    .bind(now)
                    .bind(user_id)
                    .execute(&mut *tx)
                    .await?;
                    Database::log_tx(&mut *tx, user_id, "crate", coins, Some("coins")).await?;
                    match lang {
                        Lang::En => format!(
                            "🎁 Crate opened! You found **+{} Coins**!",
                            format_coins(coins)
                        ),
                        Lang::Id => format!(
                            "🎁 Crate terbuka! Kamu menemukan **+{} Coins**!",
                            format_coins(coins)
                        ),
                    }
                }
            }
            ItemKind::VaultUpgrade => tr(
                lang,
                "🏦 Vault Upgrade is already applied automatically upon purchase.",
                "🏦 Vault Upgrade sudah diterapkan secara otomatis saat pembelian.",
            )
            .to_string(),
        };

        tx.commit().await?;
        let updated = db.get_player(user_id).await?;
        Ok(EconomyReceipt {
            title: format!("{} {}", item.emoji, item.name),
            description: desc,
            amount_delta,
            new_wallet: updated.wallet,
            new_bank: updated.bank,
        })
    }
}
