use crate::database::Database;
use crate::economy::EconomyService;
use crate::models::{CardDuel, GachaHistoryRow, Rarity, UserCard, VexoraError, VexoraResult};
use crate::utils::now_unix;
use rand::RngExt;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize)]
pub struct CardDef {
    pub id: &'static str,
    pub name: &'static str,
    pub series: &'static str,
    pub rarity: Rarity,
    pub attack: i64,
    pub defense: i64,
    pub ability: &'static str,
    pub artwork: &'static str,
}

pub const CARD_CATALOG: &[CardDef] = &[
    CardDef { id: "c_recruit", name: "Nusa Cadet", series: "Nusa Legends", rarity: Rarity::Common, attack: 24, defense: 20, ability: "Quick Strike", artwork: "/Logo_transpa.png" },
    CardDef { id: "c_drone", name: "Scout Drone X1", series: "Cyber Valkyries", rarity: Rarity::Common, attack: 26, defense: 18, ability: "Laser Ping", artwork: "/Logo_transpa.png" },
    CardDef { id: "c_acolyte", name: "Astral Novice", series: "Astral Guardians", rarity: Rarity::Common, attack: 22, defense: 24, ability: "Starlight Ward", artwork: "/Logo_transpa.png" },
    CardDef { id: "c_bot_v", name: "Vexora Apprentice", series: "Nusa Legends", rarity: Rarity::Common, attack: 25, defense: 22, ability: "Pulse Slash", artwork: "/Logo_transpa.png" },

    CardDef { id: "u_blade", name: "Neon Ronin", series: "Cyber Valkyries", rarity: Rarity::Uncommon, attack: 38, defense: 28, ability: "Plasma Iaido", artwork: "/Logo_transpa.png" },
    CardDef { id: "u_mage", name: "Prism Arcanist", series: "Astral Guardians", rarity: Rarity::Uncommon, attack: 41, defense: 26, ability: "Refract Bolt", artwork: "/Logo_transpa.png" },
    CardDef { id: "u_warden", name: "Garuda Sentinel", series: "Nusa Legends", rarity: Rarity::Uncommon, attack: 34, defense: 36, ability: "Sky Shield", artwork: "/Logo_transpa.png" },

    CardDef { id: "r_sniper", name: "Valkyrie Zero", series: "Cyber Valkyries", rarity: Rarity::Rare, attack: 58, defense: 40, ability: "Railgun Lock-On", artwork: "/VEXORA_Profile_Fit.png" },
    CardDef { id: "r_oracle", name: "Luna Seer", series: "Astral Guardians", rarity: Rarity::Rare, attack: 54, defense: 46, ability: "Chrono Foresight", artwork: "/VEXORA_Profile_Fit.png" },
    CardDef { id: "r_brawler", name: "Bima Ironfist", series: "Nusa Legends", rarity: Rarity::Rare, attack: 60, defense: 42, ability: "Thunder Smash", artwork: "/VEXORA_Profile_Fit.png" },

    CardDef { id: "e_seraph", name: "Cyber Seraphim", series: "Cyber Valkyries", rarity: Rarity::Epic, attack: 84, defense: 65, ability: "Aegis Overdrive", artwork: "/VEXORA_Profile_Fit.png" },
    CardDef { id: "e_knight", name: "Nebula Paladin", series: "Astral Guardians", rarity: Rarity::Epic, attack: 78, defense: 74, ability: "Cosmic Bastion", artwork: "/VEXORA_Profile_Fit.png" },
    CardDef { id: "e_kris", name: "Keris Sovereign", series: "Nusa Legends", rarity: Rarity::Epic, attack: 88, defense: 60, ability: "Phantom Edge", artwork: "/VEXORA_Profile_Fit.png" },

    CardDef { id: "l_nyx", name: "Nyx, Void Empress", series: "Cyber Valkyries", rarity: Rarity::Legendary, attack: 120, defense: 92, ability: "Singularity Eclipse", artwork: "/VEXORA_Banner_Fit.png" },
    CardDef { id: "l_solaris", name: "Solaris Prime", series: "Astral Guardians", rarity: Rarity::Legendary, attack: 116, defense: 98, ability: "Supernova Judgement", artwork: "/VEXORA_Banner_Fit.png" },
    CardDef { id: "l_jayabaya", name: "Archon Nusantara", series: "Nusa Legends", rarity: Rarity::Legendary, attack: 124, defense: 94, ability: "Royal Decree", artwork: "/VEXORA_Banner_Fit.png" },

    CardDef { id: "m_vexora", name: "VEXORA Overlord", series: "Cyber Valkyries", rarity: Rarity::Mythic, attack: 165, defense: 130, ability: "Hyperion Protocol", artwork: "/VEXORA_Banner_Fit.png" },
    CardDef { id: "m_chronos", name: "Chronos Eternal", series: "Astral Guardians", rarity: Rarity::Mythic, attack: 160, defense: 138, ability: "Time Reversal", artwork: "/VEXORA_Banner_Fit.png" },

    CardDef { id: "lim_nusa", name: "Nusa Anniversary Goddess", series: "Nusa Legends", rarity: Rarity::Limited, attack: 180, defense: 145, ability: "Nusa Zenith Blessing", artwork: "/VEXORA_Banner_Fit.png" },
    CardDef { id: "lim_neon", name: "Neon Valkyrie EX [LIMITED]", series: "Cyber Valkyries", rarity: Rarity::Limited, attack: 185, defense: 140, ability: "Infinity Neon Burst", artwork: "/VEXORA_Banner_Fit.png" },
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GachaBannerInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub single_cost: i64,
    pub multi_cost: i64,
    pub rates_summary: String,
    pub pity_max: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GachaPullItem {
    pub card_id: String,
    pub name: String,
    pub series: String,
    pub rarity: String,
    pub attack: i64,
    pub defense: i64,
    pub is_new: bool,
    pub was_pity: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CardAlbumStats {
    pub unique_owned: usize,
    pub total_catalog: usize,
    pub completion_pct: f64,
    pub passive_power_bonus_pct: i64,
}

pub struct CardService;

impl CardService {
    pub fn banners() -> Vec<GachaBannerInfo> {
        vec![
            GachaBannerInfo {
                id: "standard".into(),
                name: "Astral Standard Banner".into(),
                description: "Banner permanen untuk semua seri kartu VEXORA.".into(),
                single_cost: 150,
                multi_cost: 1350,
                rates_summary: "Common 45% | Uncommon 28% | Rare 15% | Epic 8% | Legendary 3% | Mythic 1%".into(),
                pity_max: 50,
            },
            GachaBannerInfo {
                id: "limited".into(),
                name: "Neon Anniversary Limited Banner".into(),
                description: "Rate-Up kartu Limited & Mythic eksklusif Nusa Studios!".into(),
                single_cost: 220,
                multi_cost: 1980,
                rates_summary: "Common 35% | Uncommon 28% | Rare 18% | Epic 11% | Legendary 5% | Mythic 2% | Limited 1%".into(),
                pity_max: 50,
            },
        ]
    }

    pub async fn list_cards(db: &Database, user_id: &str) -> VexoraResult<Vec<UserCard>> {
        let rows = sqlx::query_as::<_, UserCard>(
            "SELECT * FROM user_cards WHERE user_id = ? AND copies > 0 ORDER BY attack DESC, level DESC",
        )
        .bind(user_id)
        .fetch_all(&db.pool)
        .await?;
        Ok(rows)
    }

    pub async fn gacha_history(db: &Database, user_id: &str) -> VexoraResult<Vec<GachaHistoryRow>> {
        let rows = sqlx::query_as::<_, GachaHistoryRow>(
            "SELECT * FROM gacha_history WHERE user_id = ? ORDER BY created_at DESC LIMIT 20",
        )
        .bind(user_id)
        .fetch_all(&db.pool)
        .await?;
        Ok(rows)
    }

    pub async fn album_stats(db: &Database, user_id: &str) -> VexoraResult<CardAlbumStats> {
        let owned = Self::list_cards(db, user_id).await?;
        let unique = owned.len();
        let total = CARD_CATALOG.len();
        let pct = if total == 0 {
            0.0
        } else {
            (unique as f64 / total as f64) * 100.0
        };
        let bonus = ((unique as i64) * 2).min(50);
        Ok(CardAlbumStats {
            unique_owned: unique,
            total_catalog: total,
            completion_pct: pct,
            passive_power_bonus_pct: bonus,
        })
    }

    pub async fn pull_gacha(
        db: &Database,
        user_id: &str,
        banner_id: &str,
        count: usize,
    ) -> VexoraResult<(Vec<GachaPullItem>, i64, i64)> {
        if count != 1 && count != 10 {
            return Err(VexoraError::Validation("Gacha hanya mendukung 1x atau 10x pull.".into()));
        }
        let banners = Self::banners();
        let banner = banners
            .iter()
            .find(|b| b.id == banner_id)
            .ok_or_else(|| VexoraError::NotFound("Banner gacha tidak ditemukan.".into()))?;

        let cost = if count == 10 {
            banner.multi_cost
        } else {
            banner.single_cost
        };
        EconomyService::escrow_bet(db, user_id, cost, &format!("gacha:{banner_id}:{count}")).await?;

        let now = now_unix();
        let mut tx = db.pool.begin().await?;

        let pity_row: Option<(i64, i64)> = sqlx::query_as(
            "SELECT pity_count, total_pulls FROM gacha_pity WHERE user_id = ? AND banner_id = ?",
        )
        .bind(user_id)
        .bind(banner_id)
        .fetch_optional(&mut *tx)
        .await?;
        let (mut pity, mut total_pulls) = pity_row.unwrap_or((0, 0));

        let mut results = Vec::with_capacity(count);
        for pull_idx in 0..count {
            pity += 1;
            total_pulls += 1;
            let force_pity = pity >= banner.pity_max;
            let force_rare_guarantee = count == 10 && pull_idx == 9;

            let card = {
                let mut rng = rand::rng();
                let target_rarity = if force_pity {
                    pity = 0;
                    if banner_id == "limited" && rng.random_range(0..100) < 40 {
                        Rarity::Limited
                    } else if rng.random_range(0..100) < 35 {
                        Rarity::Mythic
                    } else {
                        Rarity::Legendary
                    }
                } else {
                    let roll = rng.random_range(1..=100);
                    let r = if banner_id == "limited" {
                        match roll {
                            1..=35 => Rarity::Common,
                            36..=63 => Rarity::Uncommon,
                            64..=81 => Rarity::Rare,
                            82..=92 => Rarity::Epic,
                            93..=97 => Rarity::Legendary,
                            98..=99 => Rarity::Mythic,
                            _ => Rarity::Limited,
                        }
                    } else {
                        match roll {
                            1..=45 => Rarity::Common,
                            46..=73 => Rarity::Uncommon,
                            74..=88 => Rarity::Rare,
                            89..=96 => Rarity::Epic,
                            97..=99 => Rarity::Legendary,
                            _ => Rarity::Mythic,
                        }
                    };
                    if force_rare_guarantee && matches!(r, Rarity::Common | Rarity::Uncommon) {
                        Rarity::Rare
                    } else {
                        r
                    }
                };
                if matches!(target_rarity, Rarity::Legendary | Rarity::Mythic | Rarity::Limited) {
                    pity = 0;
                }
                let pool: Vec<&CardDef> = CARD_CATALOG
                    .iter()
                    .filter(|c| c.rarity == target_rarity)
                    .collect();
                pool[rng.random_range(0..pool.len())]
            };

            let existing: Option<(i64,)> = sqlx::query_as(
                "SELECT copies FROM user_cards WHERE user_id = ? AND card_id = ?",
            )
            .bind(user_id)
            .bind(card.id)
            .fetch_optional(&mut *tx)
            .await?;
            let is_new = existing.is_none();

            sqlx::query(
                r#"
                INSERT INTO user_cards (
                    user_id, card_id, series, name, rarity, attack, defense, ability, level, copies, acquired_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 1, 1, ?)
                ON CONFLICT(user_id, card_id) DO UPDATE SET copies = user_cards.copies + 1
                "#,
            )
            .bind(user_id)
            .bind(card.id)
            .bind(card.series)
            .bind(card.name)
            .bind(card.rarity.as_str())
            .bind(card.attack)
            .bind(card.defense)
            .bind(card.ability)
            .bind(now)
            .execute(&mut *tx)
            .await?;

            sqlx::query(
                "INSERT INTO gacha_history (user_id, banner_id, card_id, rarity, was_pity, cost, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(user_id)
            .bind(banner_id)
            .bind(card.id)
            .bind(card.rarity.as_str())
            .bind(i64::from(force_pity))
            .bind(cost / count as i64)
            .bind(now)
            .execute(&mut *tx)
            .await?;

            results.push(GachaPullItem {
                card_id: card.id.to_string(),
                name: card.name.to_string(),
                series: card.series.to_string(),
                rarity: card.rarity.as_str().to_string(),
                attack: card.attack,
                defense: card.defense,
                is_new,
                was_pity: force_pity,
            });
        }

        sqlx::query(
            r#"
            INSERT INTO gacha_pity (user_id, banner_id, pity_count, total_pulls)
            VALUES (?, ?, ?, ?)
            ON CONFLICT(user_id, banner_id) DO UPDATE SET
                pity_count = excluded.pity_count,
                total_pulls = excluded.total_pulls
            "#,
        )
        .bind(user_id)
        .bind(banner_id)
        .bind(pity)
        .bind(total_pulls)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok((results, cost, pity))
    }

    pub async fn open_card_pack(db: &Database, user_id: &str) -> VexoraResult<Vec<GachaPullItem>> {
        let pack_cost = 400;
        EconomyService::escrow_bet(db, user_id, pack_cost, "card_pack").await?;
        let now = now_unix();
        let mut out = Vec::with_capacity(3);
        let mut tx = db.pool.begin().await?;
        for idx in 0..3 {
            let card = {
                let mut rng = rand::rng();
                let roll = rng.random_range(1..=100);
                let rarity = if idx == 2 && roll < 50 {
                    Rarity::Rare
                } else {
                    match roll {
                        1..=45 => Rarity::Common,
                        46..=75 => Rarity::Uncommon,
                        76..=90 => Rarity::Rare,
                        91..=97 => Rarity::Epic,
                        _ => Rarity::Legendary,
                    }
                };
                let pool: Vec<&CardDef> = CARD_CATALOG.iter().filter(|c| c.rarity == rarity).collect();
                pool[rng.random_range(0..pool.len())]
            };
            let existing: Option<(i64,)> =
                sqlx::query_as("SELECT copies FROM user_cards WHERE user_id = ? AND card_id = ?")
                    .bind(user_id)
                    .bind(card.id)
                    .fetch_optional(&mut *tx)
                    .await?;
            sqlx::query(
                r#"
                INSERT INTO user_cards (
                    user_id, card_id, series, name, rarity, attack, defense, ability, level, copies, acquired_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 1, 1, ?)
                ON CONFLICT(user_id, card_id) DO UPDATE SET copies = user_cards.copies + 1
                "#,
            )
            .bind(user_id)
            .bind(card.id)
            .bind(card.series)
            .bind(card.name)
            .bind(card.rarity.as_str())
            .bind(card.attack)
            .bind(card.defense)
            .bind(card.ability)
            .bind(now)
            .execute(&mut *tx)
            .await?;

            out.push(GachaPullItem {
                card_id: card.id.to_string(),
                name: card.name.to_string(),
                series: card.series.to_string(),
                rarity: card.rarity.as_str().to_string(),
                attack: card.attack,
                defense: card.defense,
                is_new: existing.is_none(),
                was_pity: false,
            });
        }
        tx.commit().await?;
        Ok(out)
    }

    pub async fn upgrade_card(db: &Database, user_id: &str, card_id: &str) -> VexoraResult<UserCard> {
        let mut tx = db.pool.begin().await?;
        let card = sqlx::query_as::<_, UserCard>(
            "SELECT * FROM user_cards WHERE user_id = ? AND card_id = ?",
        )
        .bind(user_id)
        .bind(card_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| VexoraError::NotFound("Kartu tidak ditemukan di koleksimu.".into()))?;

        if card.copies < 2 {
            return Err(VexoraError::Validation(
                "Butuh minimal **2 salinan (copies)** kartu yang sama untuk upgrade!".into(),
            ));
        }
        let cost = 120 * card.level;
        let res = sqlx::query(
            "UPDATE players SET wallet = wallet - ?, updated_at = ? WHERE user_id = ? AND wallet >= ?",
        )
        .bind(cost)
        .bind(now_unix())
        .bind(user_id)
        .bind(cost)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            let p = db.get_player(user_id).await?;
            return Err(VexoraError::InsufficientFunds { needed: cost, available: p.wallet });
        }

        sqlx::query(
            "UPDATE user_cards SET copies = copies - 1, level = level + 1, attack = attack + 8, defense = defense + 6 WHERE id = ?",
        )
        .bind(card.id)
        .execute(&mut *tx)
        .await?;
        Database::log_tx(&mut *tx, user_id, "card_upgrade", -cost, Some(card_id)).await?;
        tx.commit().await?;

        let updated = sqlx::query_as::<_, UserCard>("SELECT * FROM user_cards WHERE id = ?")
            .bind(card.id)
            .fetch_one(&db.pool)
            .await?;
        Ok(updated)
    }

    pub async fn trade_card(
        db: &Database,
        from_user: &str,
        to_user: &str,
        card_id: &str,
    ) -> VexoraResult<String> {
        if from_user == to_user {
            return Err(VexoraError::Validation("Tidak bisa trade kartu ke diri sendiri.".into()));
        }
        let def = CARD_CATALOG
            .iter()
            .find(|c| c.id == card_id)
            .ok_or_else(|| VexoraError::NotFound("ID kartu tidak valid.".into()))?;

        let mut tx = db.pool.begin().await?;
        let res = sqlx::query(
            "UPDATE user_cards SET copies = copies - 1 WHERE user_id = ? AND card_id = ? AND copies >= 1",
        )
        .bind(from_user)
        .bind(card_id)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(VexoraError::Validation("Kamu tidak memiliki salinan kartu ini.".into()));
        }

        sqlx::query(
            r#"
            INSERT INTO user_cards (
                user_id, card_id, series, name, rarity, attack, defense, ability, level, copies, acquired_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 1, 1, ?)
            ON CONFLICT(user_id, card_id) DO UPDATE SET copies = user_cards.copies + 1
            "#,
        )
        .bind(to_user)
        .bind(def.id)
        .bind(def.series)
        .bind(def.name)
        .bind(def.rarity.as_str())
        .bind(def.attack)
        .bind(def.defense)
        .bind(def.ability)
        .bind(now_unix())
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(def.name.to_string())
    }

    /// Creates a pending PvP card duel; expires automatically after `DUEL_TTL_SECS`.
    pub async fn create_duel(
        db: &Database,
        challenger_id: &str,
        opponent_id: &str,
        card_id: &str,
    ) -> VexoraResult<CardDuel> {
        if challenger_id == opponent_id {
            return Err(VexoraError::Validation(
                "Tidak bisa menantang dirimu sendiri.".into(),
            ));
        }
        if !CARD_CATALOG.iter().any(|c| c.id == card_id) {
            return Err(VexoraError::NotFound("ID kartu tidak valid.".into()));
        }
        sqlx::query_as::<_, UserCard>(
            "SELECT * FROM user_cards WHERE user_id = ? AND card_id = ? AND copies > 0",
        )
        .bind(challenger_id)
        .bind(card_id)
        .fetch_optional(&db.pool)
        .await?
        .ok_or_else(|| VexoraError::Validation("Kamu tidak memiliki kartu ini.".into()))?;

        let pending: Option<(i64,)> = sqlx::query_as(
            "SELECT id FROM card_duels WHERE status = 'pending' AND ((challenger_id = ? AND opponent_id = ?) OR (challenger_id = ? AND opponent_id = ?)) LIMIT 1",
        )
        .bind(challenger_id)
        .bind(opponent_id)
        .bind(opponent_id)
        .bind(challenger_id)
        .fetch_optional(&db.pool)
        .await?;
        if pending.is_some() {
            return Err(VexoraError::Validation(
                "Sudah ada duel pending dengan pemain ini.".into(),
            ));
        }

        let now = now_unix();
        let res = sqlx::query(
            "INSERT INTO card_duels (challenger_id, opponent_id, challenger_card_id, status, created_at, expires_at) VALUES (?, ?, ?, 'pending', ?, ?)",
        )
        .bind(challenger_id)
        .bind(opponent_id)
        .bind(card_id)
        .bind(now)
        .bind(now + Self::DUEL_TTL_SECS)
        .execute(&db.pool)
        .await?;

        Self::get_duel(db, res.last_insert_rowid()).await
    }

    pub const DUEL_TTL_SECS: i64 = 600;

    pub async fn get_duel(db: &Database, duel_id: i64) -> VexoraResult<CardDuel> {
        sqlx::query_as::<_, CardDuel>("SELECT * FROM card_duels WHERE id = ?")
            .bind(duel_id)
            .fetch_optional(&db.pool)
            .await?
            .ok_or_else(|| VexoraError::NotFound("Duel kartu tidak ditemukan.".into()))
    }

    pub async fn list_duels_for(
        db: &Database,
        user_id: &str,
    ) -> VexoraResult<Vec<CardDuel>> {
        let rows = sqlx::query_as::<_, CardDuel>(
            "SELECT * FROM card_duels WHERE (challenger_id = ? OR opponent_id = ?) ORDER BY created_at DESC LIMIT 20",
        )
        .bind(user_id)
        .bind(user_id)
        .fetch_all(&db.pool)
        .await?;
        Ok(rows)
    }

    fn card_power(card: &UserCard) -> i64 {
        card.attack + card.defense + card.level * 5
    }

    /// Accepts a pending duel with the opponent's chosen card and settles the result once.
    pub async fn accept_duel(
        db: &Database,
        opponent_id: &str,
        duel_id: i64,
        card_id: &str,
    ) -> VexoraResult<CardDuel> {
        let now = now_unix();
        let mut tx = db.pool.begin().await?;
        let duel = sqlx::query_as::<_, CardDuel>("SELECT * FROM card_duels WHERE id = ?")
            .bind(duel_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| VexoraError::NotFound("Duel kartu tidak ditemukan.".into()))?;

        if duel.opponent_id != opponent_id {
            return Err(VexoraError::UnauthorizedAction);
        }
        if duel.status != "pending" {
            return Err(VexoraError::Validation(format!(
                "Duel ini sudah berstatus `{}`.",
                duel.status
            )));
        }
        if duel.expires_at <= now {
            sqlx::query("UPDATE card_duels SET status = 'expired', resolved_at = ? WHERE id = ? AND status = 'pending'")
                .bind(now)
                .bind(duel_id)
                .execute(&mut *tx)
                .await?;
            return Err(VexoraError::Validation(
                "Tantangan duel sudah kedaluwarsa.".into(),
            ));
        }

        let challenger_card = sqlx::query_as::<_, UserCard>(
            "SELECT * FROM user_cards WHERE user_id = ? AND card_id = ? AND copies > 0",
        )
        .bind(&duel.challenger_id)
        .bind(&duel.challenger_card_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| VexoraError::NotFound("Kartu penantang sudah tidak tersedia.".into()))?;
        let opponent_card = sqlx::query_as::<_, UserCard>(
            "SELECT * FROM user_cards WHERE user_id = ? AND card_id = ? AND copies > 0",
        )
        .bind(opponent_id)
        .bind(card_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| VexoraError::NotFound("Kamu tidak memiliki kartu ini.".into()))?;

        let (challenger_power, opponent_power) = {
            let mut rng = rand::rng();
            let challenger_roll: i64 = rng.random_range(90..=110);
            let opponent_roll: i64 = rng.random_range(90..=110);
            (
                Self::card_power(&challenger_card) * challenger_roll / 100,
                Self::card_power(&opponent_card) * opponent_roll / 100,
            )
        };
        let winner_id = if challenger_power >= opponent_power {
            duel.challenger_id.clone()
        } else {
            opponent_id.to_string()
        };

        let res = sqlx::query(
            r#"
            UPDATE card_duels
            SET opponent_card_id = ?, challenger_power = ?, opponent_power = ?,
                winner_id = ?, status = 'completed', resolved_at = ?
            WHERE id = ? AND status = 'pending'
            "#,
        )
        .bind(card_id)
        .bind(challenger_power)
        .bind(opponent_power)
        .bind(&winner_id)
        .bind(now)
        .bind(duel_id)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(VexoraError::Validation(
                "Duel ini sudah diselesaikan pemain lain.".into(),
            ));
        }
        tx.commit().await?;

        // Rewards stay outside `record_game_result` (not a GameId) and outside server multipliers.
        let reward = if winner_id == duel.challenger_id { 120 } else { 100 };
        EconomyService::credit_coins(db, &winner_id, reward, "card_duel", Some(&format!("duel:{duel_id}")))
            .await?;
        let _ = crate::progression::QuestService::advance(db, &winner_id, "w_card_5", 1).await;

        Self::get_duel(db, duel_id).await
    }

    pub async fn decline_duel(
        db: &Database,
        opponent_id: &str,
        duel_id: i64,
    ) -> VexoraResult<CardDuel> {
        let duel = Self::get_duel(db, duel_id).await?;
        if duel.opponent_id != opponent_id {
            return Err(VexoraError::UnauthorizedAction);
        }
        let res = sqlx::query(
            "UPDATE card_duels SET status = 'declined', resolved_at = ? WHERE id = ? AND status = 'pending'",
        )
        .bind(now_unix())
        .bind(duel_id)
        .execute(&db.pool)
        .await?;
        if res.rows_affected() == 0 {
            return Err(VexoraError::Validation("Duel ini sudah tidak pending.".into()));
        }
        Self::get_duel(db, duel_id).await
    }

    pub async fn card_battle(db: &Database, user_id: &str) -> VexoraResult<(bool, String, i64)> {
        let cards = Self::list_cards(db, user_id).await?;
        if cards.is_empty() {
            return Err(VexoraError::Validation("Kamu butuh minimal 1 kartu untuk Card Battle! Buka pack lewat `/card gacha`.".into()));
        }
        let top_deck: Vec<&UserCard> = cards.iter().take(3).collect();
        let my_power: i64 = top_deck.iter().map(|c| c.attack + c.defense).sum();
        let opp_power = {
            let mut rng = rand::rng();
            ((my_power as f64) * (rng.random_range(75..=120) as f64 / 100.0)).round() as i64
        };
        let won = my_power >= opp_power;
        let reward = if won { 140 } else { 25 };
        EconomyService::credit_coins(db, user_id, reward, "card_battle", None).await?;
        let names = top_deck.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", ");
        Ok((
            won,
            format!("Deck: **{names}** (`{my_power}` PWR vs `{opp_power}` PWR)"),
            reward,
        ))
    }
}
