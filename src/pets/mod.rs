use crate::database::Database;
use crate::economy::EconomyService;
use crate::models::{PetBattleRecord, Rarity, UserPet, VexoraError, VexoraResult};
use crate::utils::now_unix;
use rand::RngExt;

#[derive(Clone, Copy, Debug)]
pub struct PetSpecies {
    pub id: &'static str,
    pub name: &'static str,
    pub emoji: &'static str,
    pub rarity: Rarity,
    pub base_hp: i64,
    pub base_atk: i64,
    pub base_def: i64,
    pub base_spd: i64,
    pub skill: &'static str,
}

pub const PET_SPECIES: &[PetSpecies] = &[
    PetSpecies { id: "pixel_pup", name: "Pixel Pup", emoji: "🐶", rarity: Rarity::Common, base_hp: 70, base_atk: 12, base_def: 8, base_spd: 14, skill: "Byte Bite" },
    PetSpecies { id: "cyber_cat", name: "Cyber Cat", emoji: "🐱", rarity: Rarity::Common, base_hp: 65, base_atk: 14, base_def: 7, base_spd: 17, skill: "Neon Claw" },
    PetSpecies { id: "neon_fox", name: "Neon Fox", emoji: "🦊", rarity: Rarity::Uncommon, base_hp: 85, base_atk: 17, base_def: 10, base_spd: 20, skill: "Holo Dash" },
    PetSpecies { id: "frost_owl", name: "Frost Owl", emoji: "🦉", rarity: Rarity::Uncommon, base_hp: 82, base_atk: 16, base_def: 12, base_spd: 18, skill: "Cryo Gust" },
    PetSpecies { id: "thunder_lynx", name: "Thunder Lynx", emoji: "🐆", rarity: Rarity::Rare, base_hp: 105, base_atk: 23, base_def: 14, base_spd: 25, skill: "Volt Surge" },
    PetSpecies { id: "iron_tortoise", name: "Aegis Tortoise", emoji: "🐢", rarity: Rarity::Rare, base_hp: 140, base_atk: 16, base_def: 26, base_spd: 10, skill: "Bastion Shell" },
    PetSpecies { id: "ember_drake", name: "Ember Drake", emoji: "🐲", rarity: Rarity::Epic, base_hp: 135, base_atk: 29, base_def: 19, base_spd: 22, skill: "Solar Breath" },
    PetSpecies { id: "void_kitsune", name: "Void Kitsune", emoji: "🔮", rarity: Rarity::Epic, base_hp: 125, base_atk: 31, base_def: 17, base_spd: 28, skill: "Phantom Nine-Tails" },
    PetSpecies { id: "astral_griffin", name: "Astral Griffin", emoji: "🦅", rarity: Rarity::Legendary, base_hp: 170, base_atk: 38, base_def: 24, base_spd: 32, skill: "Starlight Dive" },
    PetSpecies { id: "celestial_phoenix", name: "Celestial Phoenix", emoji: "🔥", rarity: Rarity::Legendary, base_hp: 180, base_atk: 40, base_def: 22, base_spd: 30, skill: "Rebirth Flare" },
    PetSpecies { id: "quantum_leviathan", name: "Quantum Leviathan", emoji: "🐉", rarity: Rarity::Mythic, base_hp: 230, base_atk: 50, base_def: 32, base_spd: 34, skill: "Singularity Roar" },
];

pub fn find_species(id: &str) -> Option<&'static PetSpecies> {
    PET_SPECIES.iter().find(|s| s.id == id)
}

pub struct PetService;

impl PetService {
    pub const CATCH_COST: i64 = 120;
    pub const FEED_COST: i64 = 40;

    pub const fn exp_for_next_level(level: i64) -> i64 {
        80 * level + 35 * level * (level - 1)
    }

    pub async fn list_pets(db: &Database, user_id: &str) -> VexoraResult<Vec<UserPet>> {
        let rows = sqlx::query_as::<_, UserPet>(
            "SELECT * FROM user_pets WHERE user_id = ? AND listed_market = 0 ORDER BY is_active DESC, level DESC, id DESC",
        )
        .bind(user_id)
        .fetch_all(&db.pool)
        .await?;
        Ok(rows)
    }

    pub async fn get_active_pet(db: &Database, user_id: &str) -> VexoraResult<UserPet> {
        let active = sqlx::query_as::<_, UserPet>(
            "SELECT * FROM user_pets WHERE user_id = ? AND listed_market = 0 ORDER BY is_active DESC, id ASC LIMIT 1",
        )
        .bind(user_id)
        .fetch_optional(&db.pool)
        .await?
        .ok_or_else(|| VexoraError::NotFound("Kamu belum punya Pet! Gunakan `/pet catch` untuk menangkap pet pertamamu.".into()))?;
        Ok(active)
    }

    pub async fn set_active_pet(db: &Database, user_id: &str, pet_id: i64) -> VexoraResult<UserPet> {
        let mut tx = db.pool.begin().await?;
        let pet = sqlx::query_as::<_, UserPet>(
            "SELECT * FROM user_pets WHERE id = ? AND user_id = ? AND listed_market = 0",
        )
        .bind(pet_id)
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| VexoraError::NotFound("Pet tidak ditemukan.".into()))?;

        sqlx::query("UPDATE user_pets SET is_active = 0 WHERE user_id = ?")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE user_pets SET is_active = 1 WHERE id = ?")
            .bind(pet.id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Self::get_active_pet(db, user_id).await
    }

    pub async fn catch_pet(db: &Database, user_id: &str) -> VexoraResult<UserPet> {
        let rem = db.remaining_cooldown(user_id, "pet_catch").await?;
        if rem > 0 {
            return Err(VexoraError::CooldownActive { remaining_secs: rem });
        }

        EconomyService::escrow_bet(db, user_id, Self::CATCH_COST, "pet_catch").await?;

        let species = {
            let mut rng = rand::rng();
            let roll = rng.random_range(1..=100);
            let target_rarity = match roll {
                1..=45 => Rarity::Common,
                46..=73 => Rarity::Uncommon,
                74..=88 => Rarity::Rare,
                89..=95 => Rarity::Epic,
                96..=99 => Rarity::Legendary,
                _ => Rarity::Mythic,
            };
            let pool: Vec<&PetSpecies> = PET_SPECIES
                .iter()
                .filter(|s| s.rarity == target_rarity)
                .collect();
            pool[rng.random_range(0..pool.len())]
        };

        let existing = Self::list_pets(db, user_id).await?;
        let is_active = i64::from(existing.is_empty());
        let now = now_unix();

        let res = sqlx::query(
            r#"
            INSERT INTO user_pets (
                user_id, species_id, nickname, rarity, level, exp, hp, max_hp,
                attack, defense, speed, skill_name, evolution_stage, hunger, happiness,
                is_active, acquired_at
            ) VALUES (?, ?, ?, ?, 1, 0, ?, ?, ?, ?, ?, ?, 1, 100, 100, ?, ?)
            "#,
        )
        .bind(user_id)
        .bind(species.id)
        .bind(species.name)
        .bind(species.rarity.as_str())
        .bind(species.base_hp)
        .bind(species.base_hp)
        .bind(species.base_atk)
        .bind(species.base_def)
        .bind(species.base_spd)
        .bind(species.skill)
        .bind(is_active)
        .bind(now)
        .execute(&db.pool)
        .await?;

        db.set_cooldown(user_id, "pet_catch", 60).await?;
        let pet_id = res.last_insert_rowid();
        let pet = sqlx::query_as::<_, UserPet>("SELECT * FROM user_pets WHERE id = ?")
            .bind(pet_id)
            .fetch_one(&db.pool)
            .await?;
        Ok(pet)
    }

    pub async fn feed_pet(db: &Database, user_id: &str, pet_id: Option<i64>) -> VexoraResult<UserPet> {
        let pet = match pet_id {
            Some(id) => sqlx::query_as::<_, UserPet>(
                "SELECT * FROM user_pets WHERE id = ? AND user_id = ? AND listed_market = 0",
            )
            .bind(id)
            .bind(user_id)
            .fetch_optional(&db.pool)
            .await?
            .ok_or_else(|| VexoraError::NotFound("Pet tidak ditemukan.".into()))?,
            None => Self::get_active_pet(db, user_id).await?,
        };

        EconomyService::escrow_bet(db, user_id, Self::FEED_COST, "pet_feed").await?;
        let mut new_exp = pet.exp + 30;
        let mut new_lvl = pet.level;
        let mut hp_add = 0i64;
        let mut atk_add = 0i64;
        let mut def_add = 0i64;
        while new_exp >= Self::exp_for_next_level(new_lvl) {
            new_exp -= Self::exp_for_next_level(new_lvl);
            new_lvl += 1;
            hp_add += 10;
            atk_add += 2;
            def_add += 2;
        }

        sqlx::query(
            r#"
            UPDATE user_pets
            SET hunger = 100,
                happiness = MIN(100, happiness + 25),
                level = ?,
                exp = ?,
                max_hp = max_hp + ?,
                hp = max_hp + ?,
                attack = attack + ?,
                defense = defense + ?
            WHERE id = ?
            "#,
        )
        .bind(new_lvl)
        .bind(new_exp)
        .bind(hp_add)
        .bind(hp_add)
        .bind(atk_add)
        .bind(def_add)
        .bind(pet.id)
        .execute(&db.pool)
        .await?;

        let updated = sqlx::query_as::<_, UserPet>("SELECT * FROM user_pets WHERE id = ?")
            .bind(pet.id)
            .fetch_one(&db.pool)
            .await?;
        Ok(updated)
    }

    pub async fn train_pet(db: &Database, user_id: &str, pet_id: Option<i64>) -> VexoraResult<(UserPet, bool)> {
        let rem = db.remaining_cooldown(user_id, "pet_train").await?;
        if rem > 0 {
            return Err(VexoraError::CooldownActive { remaining_secs: rem });
        }
        let pet = match pet_id {
            Some(id) => sqlx::query_as::<_, UserPet>(
                "SELECT * FROM user_pets WHERE id = ? AND user_id = ? AND listed_market = 0",
            )
            .bind(id)
            .bind(user_id)
            .fetch_optional(&db.pool)
            .await?
            .ok_or_else(|| VexoraError::NotFound("Pet tidak ditemukan.".into()))?,
            None => Self::get_active_pet(db, user_id).await?,
        };

        let mut new_exp = pet.exp + 75;
        let mut new_lvl = pet.level;
        let mut leveled = false;
        let mut stat_boost = 0i64;
        while new_exp >= Self::exp_for_next_level(new_lvl) {
            new_exp -= Self::exp_for_next_level(new_lvl);
            new_lvl += 1;
            leveled = true;
            stat_boost += 3;
        }

        sqlx::query(
            r#"
            UPDATE user_pets
            SET level = ?,
                exp = ?,
                max_hp = max_hp + ?,
                hp = max_hp + ?,
                attack = attack + ?,
                defense = defense + ?,
                speed = speed + ?,
                hunger = MAX(10, hunger - 15)
            WHERE id = ?
            "#,
        )
        .bind(new_lvl)
        .bind(new_exp)
        .bind(stat_boost * 4)
        .bind(stat_boost * 4)
        .bind(1 + stat_boost)
        .bind(1 + stat_boost)
        .bind(1)
        .bind(pet.id)
        .execute(&db.pool)
        .await?;

        db.set_cooldown(user_id, "pet_train", 180).await?;
        let updated = sqlx::query_as::<_, UserPet>("SELECT * FROM user_pets WHERE id = ?")
            .bind(pet.id)
            .fetch_one(&db.pool)
            .await?;
        Ok((updated, leveled))
    }

    pub async fn evolve_pet(db: &Database, user_id: &str, pet_id: Option<i64>) -> VexoraResult<UserPet> {
        let pet = match pet_id {
            Some(id) => sqlx::query_as::<_, UserPet>(
                "SELECT * FROM user_pets WHERE id = ? AND user_id = ? AND listed_market = 0",
            )
            .bind(id)
            .bind(user_id)
            .fetch_optional(&db.pool)
            .await?
            .ok_or_else(|| VexoraError::NotFound("Pet tidak ditemukan.".into()))?,
            None => Self::get_active_pet(db, user_id).await?,
        };

        if pet.evolution_stage >= 3 {
            return Err(VexoraError::Validation(
                "Pet sudah mencapai Evolution Stage tertinggi (Stage 3)!".into(),
            ));
        }
        let req_lvl = if pet.evolution_stage == 1 { 5 } else { 10 };
        let cost = if pet.evolution_stage == 1 { 400 } else { 1_000 };
        if pet.level < req_lvl {
            return Err(VexoraError::Validation(format!(
                "Pet membutuhkan minimal **Level {req_lvl}** untuk berevolusi ke Stage {}!",
                pet.evolution_stage + 1
            )));
        }

        EconomyService::escrow_bet(db, user_id, cost, "pet_evolve").await?;
        let new_stage = pet.evolution_stage + 1;
        let new_nick = match new_stage {
            2 => format!("Neo {}", pet.nickname.trim_start_matches("Neo ")),
            _ => format!("Apex {}", pet.nickname.trim_start_matches("Neo ").trim_start_matches("Apex ")),
        };

        sqlx::query(
            r#"
            UPDATE user_pets
            SET evolution_stage = ?,
                nickname = ?,
                max_hp = (max_hp * 13) / 10,
                hp = (max_hp * 13) / 10,
                attack = (attack * 13) / 10,
                defense = (defense * 13) / 10,
                speed = speed + 5
            WHERE id = ?
            "#,
        )
        .bind(new_stage)
        .bind(new_nick)
        .bind(pet.id)
        .execute(&db.pool)
        .await?;

        let updated = sqlx::query_as::<_, UserPet>("SELECT * FROM user_pets WHERE id = ?")
            .bind(pet.id)
            .fetch_one(&db.pool)
            .await?;
        Ok(updated)
    }

    pub async fn trade_pet(
        db: &Database,
        from_user: &str,
        to_user: &str,
        pet_id: i64,
    ) -> VexoraResult<UserPet> {
        if from_user == to_user {
            return Err(VexoraError::Validation("Tidak bisa trade pet ke diri sendiri.".into()));
        }
        let mut tx = db.pool.begin().await?;
        let res = sqlx::query(
            "UPDATE user_pets SET user_id = ?, is_active = 0 WHERE id = ? AND user_id = ? AND listed_market = 0",
        )
        .bind(to_user)
        .bind(pet_id)
        .bind(from_user)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(VexoraError::NotFound(
                "Pet tidak ditemukan atau sedang dijual di Marketplace.".into(),
            ));
        }
        tx.commit().await?;
        let pet = sqlx::query_as::<_, UserPet>("SELECT * FROM user_pets WHERE id = ?")
            .bind(pet_id)
            .fetch_one(&db.pool)
            .await?;
        Ok(pet)
    }

    /// Runs a full turn-based Pet Battle (PvE / PvP / Dungeon / Boss Raid).
    pub async fn battle(
        db: &Database,
        user_id: &str,
        mode: &str,
        opponent_id: Option<&str>,
    ) -> VexoraResult<(bool, String, i64, i64)> {
        let my_pet = Self::get_active_pet(db, user_id).await?;
        let (opp_name, mut opp_hp, opp_atk, opp_def, opp_spd, opp_pet_id) = if let Some(opp_uid) = opponent_id {
            let opp_pet = Self::get_active_pet(db, opp_uid).await?;
            (
                format!("{} (Lv.{})", opp_pet.nickname, opp_pet.level),
                opp_pet.max_hp,
                opp_pet.attack,
                opp_pet.defense,
                opp_pet.speed,
                Some(opp_pet.id),
            )
        } else {
            let scale = match mode {
                "boss_raid" => 1.45,
                "dungeon" => 1.25,
                _ => 0.95,
            };
            let hp = ((my_pet.max_hp as f64) * scale).round() as i64;
            let atk = ((my_pet.attack as f64) * scale).round() as i64;
            let def = ((my_pet.defense as f64) * scale).round() as i64;
            let name = match mode {
                "boss_raid" => "Titan Shadow Beast [RAID BOSS]".to_string(),
                "dungeon" => "Dungeon Chimera".to_string(),
                _ => "Wild Cyber Phantom".to_string(),
            };
            (name, hp, atk, def, my_pet.speed, None)
        };

        let mut my_hp = my_pet.max_hp;
        let mut logs = Vec::new();
        let my_first = my_pet.speed >= opp_spd;

        let mut round = 1;
        while my_hp > 0 && opp_hp > 0 && round <= 12 {
            let (v1, v2, skill_roll) = {
                let mut rng = rand::rng();
                (rng.random_range(85..=115), rng.random_range(85..=115), rng.random_range(0..100))
            };
            let use_skill = skill_roll < 30;
            let my_dmg = ((my_pet.attack * if use_skill { 15 } else { 10 } / 10) * v1 / 100 - opp_def / 3).max(5);
            let opp_dmg = (opp_atk * v2 / 100 - my_pet.defense / 3).max(4);

            if my_first {
                opp_hp = (opp_hp - my_dmg).max(0);
                logs.push(format!(
                    "Ronde {round}: **{}** {} → **-{my_dmg} HP** ke lawan",
                    my_pet.nickname,
                    if use_skill { my_pet.skill_name.as_str() } else { "menyerang" }
                ));
                if opp_hp > 0 {
                    my_hp = (my_hp - opp_dmg).max(0);
                    logs.push(format!("↳ **{opp_name}** membalas → **-{opp_dmg} HP**"));
                }
            } else {
                my_hp = (my_hp - opp_dmg).max(0);
                logs.push(format!("Ronde {round}: **{opp_name}** menyerang → **-{opp_dmg} HP**"));
                if my_hp > 0 {
                    opp_hp = (opp_hp - my_dmg).max(0);
                    logs.push(format!("↳ **{}** membalas → **-{my_dmg} HP**", my_pet.nickname));
                }
            }
            round += 1;
        }

        let won = my_hp > 0 && opp_hp <= 0 || my_hp >= opp_hp;
        let (coins, exp) = if won {
            match mode {
                "boss_raid" => (260, 110),
                "dungeon" => (170, 75),
                "pvp" => (180, 80),
                _ => (110, 50),
            }
        } else {
            (20, 20)
        };

        let mut new_exp = my_pet.exp + exp;
        let mut new_lvl = my_pet.level;
        let mut stat_up = 0i64;
        while new_exp >= Self::exp_for_next_level(new_lvl) {
            new_exp -= Self::exp_for_next_level(new_lvl);
            new_lvl += 1;
            stat_up += 3;
        }

        sqlx::query(
            "UPDATE user_pets SET level = ?, exp = ?, max_hp = max_hp + ?, hp = max_hp + ?, attack = attack + ?, defense = defense + ? WHERE id = ?",
        )
        .bind(new_lvl)
        .bind(new_exp)
        .bind(stat_up * 4)
        .bind(stat_up * 4)
        .bind(stat_up)
        .bind(stat_up)
        .bind(my_pet.id)
        .execute(&db.pool)
        .await?;

        EconomyService::credit_coins(db, user_id, coins, "pet_battle", Some(mode)).await?;
        let winner_uid = if won { Some(user_id) } else { opponent_id };
        sqlx::query(
            "INSERT INTO pet_battles (attacker_id, defender_id, attacker_pet_id, defender_pet_id, mode, winner_user_id, exp_gained, coins_gained, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(user_id)
        .bind(opponent_id)
        .bind(my_pet.id)
        .bind(opp_pet_id)
        .bind(mode)
        .bind(winner_uid)
        .bind(exp)
        .bind(coins)
        .bind(now_unix())
        .execute(&db.pool)
        .await?;

        let summary = logs.into_iter().rev().take(4).rev().collect::<Vec<_>>().join("\n");
        Ok((won, format!("Lawan: **{opp_name}**\n{summary}"), coins, exp))
    }

    pub async fn recent_battles(db: &Database, user_id: &str) -> VexoraResult<Vec<PetBattleRecord>> {
        let rows = sqlx::query_as::<_, PetBattleRecord>(
            "SELECT * FROM pet_battles WHERE attacker_id = ? OR defender_id = ? ORDER BY created_at DESC LIMIT 10",
        )
        .bind(user_id)
        .bind(user_id)
        .fetch_all(&db.pool)
        .await?;
        Ok(rows)
    }
}
