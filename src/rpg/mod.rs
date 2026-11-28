use crate::database::Database;
use crate::economy::EconomyService;
use crate::models::{
    Rarity, RpgBattleLog, RpgCharacter, RpgClass, RpgEquipment, RpgInventoryItem, RpgZone,
    VexoraError, VexoraResult,
};
use crate::utils::{generate_room_code, now_unix};
use dashmap::DashMap;
use rand::RngExt;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::Mutex;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RpgComputedStats {
    pub max_hp: i64,
    pub max_mp: i64,
    pub strength: i64,
    pub defense: i64,
    pub agility: i64,
    pub intelligence: i64,
    pub weapon_power: i64,
}

#[derive(Clone, Debug)]
pub struct RpgBattleSession {
    pub battle_id: String,
    pub user_id: String,
    pub zone: RpgZone,
    pub is_boss: bool,
    pub is_daily: bool,
    pub enemy_name: String,
    pub enemy_hp: i64,
    pub enemy_max_hp: i64,
    pub enemy_atk: i64,
    pub enemy_def: i64,
    pub player_hp: i64,
    pub player_max_hp: i64,
    pub player_mp: i64,
    pub player_max_mp: i64,
    pub defending: bool,
    pub total_damage_dealt: i64,
    pub turn: i64,
    pub finished: bool,
    pub settled: bool,
    pub logs: Vec<String>,
    pub reward_summary: Option<String>,
}

#[derive(Debug, Default)]
pub struct RpgBattleManager {
    pub battles: DashMap<String, Arc<Mutex<RpgBattleSession>>>,
}

impl RpgBattleManager {
    pub fn new() -> Self {
        Self::default()
    }
}

pub struct RpgService;

impl RpgService {
    pub const fn exp_for_next_level(level: i64) -> i64 {
        120 * level + 60 * level * (level - 1)
    }

    pub async fn get_character(db: &Database, user_id: &str) -> VexoraResult<Option<RpgCharacter>> {
        let ch = sqlx::query_as::<_, RpgCharacter>("SELECT * FROM rpg_characters WHERE user_id = ?")
            .bind(user_id)
            .fetch_optional(&db.pool)
            .await?;
        Ok(ch)
    }

    pub async fn require_character(db: &Database, user_id: &str) -> VexoraResult<RpgCharacter> {
        Self::get_character(db, user_id)
            .await?
            .ok_or_else(|| VexoraError::NotFound("Kamu belum punya karakter RPG! Gunakan `/rpg create` terlebih dahulu.".into()))
    }

    pub async fn create_character(
        db: &Database,
        user_id: &str,
        name: &str,
        class: RpgClass,
    ) -> VexoraResult<RpgCharacter> {
        let clean_name = name.trim();
        if clean_name.len() < 2 || clean_name.len() > 24 {
            return Err(VexoraError::Validation(
                "Nama karakter RPG harus antara 2–24 karakter.".into(),
            ));
        }
        if Self::get_character(db, user_id).await?.is_some() {
            return Err(VexoraError::Validation(
                "Kamu sudah memiliki karakter RPG!".into(),
            ));
        }

        let (hp, mp, str_, def, agi, int_, _) = class.base_stats();
        let now = now_unix();
        let mut tx = db.pool.begin().await?;

        sqlx::query(
            r#"
            INSERT INTO rpg_characters (
                user_id, name, class_id, level, exp, hp, max_hp, mp, max_mp,
                strength, defense, agility, intelligence, skill_points, current_zone,
                created_at, updated_at
            ) VALUES (?, ?, ?, 1, 0, ?, ?, ?, ?, ?, ?, ?, ?, 2, 'world', ?, ?)
            "#,
        )
        .bind(user_id)
        .bind(clean_name)
        .bind(class.as_str())
        .bind(hp)
        .bind(hp)
        .bind(mp)
        .bind(mp)
        .bind(str_)
        .bind(def)
        .bind(agi)
        .bind(int_)
        .bind(now)
        .bind(now)
        .execute(&mut *tx)
        .await?;

        // Starter weapon + 3 HP potions
        sqlx::query(
            r#"
            INSERT INTO rpg_equipment (
                user_id, item_key, name, slot, rarity, power, bonus_str, equipped, acquired_at
            ) VALUES (?, 'starter_blade', 'Recruit Neon Blade', 'weapon', 'Common', 12, 3, 1, ?)
            "#,
        )
        .bind(user_id)
        .bind(now)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO rpg_inventory (user_id, item_key, quantity) VALUES (?, 'hp_potion', 3) ON CONFLICT DO NOTHING",
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT OR IGNORE INTO rpg_quests (user_id, quest_key, progress, target) VALUES (?, 'story_1', 0, 3)",
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Self::require_character(db, user_id).await
    }

    pub async fn get_equipment(db: &Database, user_id: &str) -> VexoraResult<Vec<RpgEquipment>> {
        let rows = sqlx::query_as::<_, RpgEquipment>(
            "SELECT * FROM rpg_equipment WHERE user_id = ? AND listed_market = 0 ORDER BY equipped DESC, power DESC, id DESC",
        )
        .bind(user_id)
        .fetch_all(&db.pool)
        .await?;
        Ok(rows)
    }

    pub async fn get_inventory(db: &Database, user_id: &str) -> VexoraResult<Vec<RpgInventoryItem>> {
        let rows = sqlx::query_as::<_, RpgInventoryItem>(
            "SELECT * FROM rpg_inventory WHERE user_id = ? AND quantity > 0",
        )
        .bind(user_id)
        .fetch_all(&db.pool)
        .await?;
        Ok(rows)
    }

    pub async fn get_battles(
        db: &Database,
        user_id: &str,
        limit: i64,
    ) -> VexoraResult<Vec<RpgBattleLog>> {
        let rows = sqlx::query_as::<_, RpgBattleLog>(
            "SELECT * FROM rpg_battles WHERE user_id = ? ORDER BY created_at DESC LIMIT ?",
        )
        .bind(user_id)
        .bind(limit)
        .fetch_all(&db.pool)
        .await?;
        Ok(rows)
    }

    pub async fn computed_stats(
        db: &Database,
        ch: &RpgCharacter,
    ) -> VexoraResult<RpgComputedStats> {
        let equips = Self::get_equipment(db, &ch.user_id).await?;
        let mut s = RpgComputedStats {
            max_hp: ch.max_hp,
            max_mp: ch.max_mp,
            strength: ch.strength,
            defense: ch.defense,
            agility: ch.agility,
            intelligence: ch.intelligence,
            weapon_power: 0,
        };
        for eq in equips.into_iter().filter(|e| e.equipped != 0) {
            s.max_hp += eq.bonus_hp;
            s.strength += eq.bonus_str;
            s.defense += eq.bonus_def;
            s.agility += eq.bonus_agi;
            s.intelligence += eq.bonus_int;
            s.weapon_power += eq.power + (eq.upgrade_level * 4);
        }
        Ok(s)
    }

    pub async fn equip_item(db: &Database, user_id: &str, equip_id: i64) -> VexoraResult<RpgEquipment> {
        let mut tx = db.pool.begin().await?;
        let item = sqlx::query_as::<_, RpgEquipment>(
            "SELECT * FROM rpg_equipment WHERE id = ? AND user_id = ? AND listed_market = 0",
        )
        .bind(equip_id)
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| VexoraError::NotFound("Equipment tidak ditemukan.".into()))?;

        sqlx::query("UPDATE rpg_equipment SET equipped = 0 WHERE user_id = ? AND slot = ?")
            .bind(user_id)
            .bind(&item.slot)
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE rpg_equipment SET equipped = 1 WHERE id = ? AND user_id = ?")
            .bind(equip_id)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;

        let updated = sqlx::query_as::<_, RpgEquipment>("SELECT * FROM rpg_equipment WHERE id = ?")
            .bind(equip_id)
            .fetch_one(&db.pool)
            .await?;
        Ok(updated)
    }

    pub async fn upgrade_equipment(
        db: &Database,
        user_id: &str,
        equip_id: i64,
    ) -> VexoraResult<(RpgEquipment, i64)> {
        let mut tx = db.pool.begin().await?;
        let item = sqlx::query_as::<_, RpgEquipment>(
            "SELECT * FROM rpg_equipment WHERE id = ? AND user_id = ? AND listed_market = 0",
        )
        .bind(equip_id)
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| VexoraError::NotFound("Equipment tidak ditemukan.".into()))?;

        if item.upgrade_level >= 15 {
            return Err(VexoraError::Validation("Equipment sudah mencapai level upgrade maksimal (+15)!".into()));
        }
        let cost = 150 + (item.upgrade_level * 120);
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
            return Err(VexoraError::InsufficientFunds {
                needed: cost,
                available: p.wallet,
            });
        }

        sqlx::query(
            "UPDATE rpg_equipment SET upgrade_level = upgrade_level + 1, power = power + 4, bonus_str = bonus_str + 1, bonus_def = bonus_def + 1 WHERE id = ?",
        )
        .bind(equip_id)
        .execute(&mut *tx)
        .await?;
        Database::log_tx(&mut *tx, user_id, "rpg_upgrade", -cost, Some(&item.name)).await?;
        tx.commit().await?;

        let updated = sqlx::query_as::<_, RpgEquipment>("SELECT * FROM rpg_equipment WHERE id = ?")
            .bind(equip_id)
            .fetch_one(&db.pool)
            .await?;
        Ok((updated, cost))
    }

    pub async fn allocate_skill_point(
        db: &Database,
        user_id: &str,
        stat: &str,
    ) -> VexoraResult<RpgCharacter> {
        let mut tx = db.pool.begin().await?;
        let ch = sqlx::query_as::<_, RpgCharacter>("SELECT * FROM rpg_characters WHERE user_id = ?")
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| VexoraError::NotFound("Karakter RPG tidak ditemukan.".into()))?;

        if ch.skill_points <= 0 {
            return Err(VexoraError::Validation(
                "Skill Points habis! Naikkan level karakter lewat Adventure atau Dungeon.".into(),
            ));
        }

        let sql = match stat {
            "hp" => "UPDATE rpg_characters SET max_hp = max_hp + 20, hp = hp + 20, skill_points = skill_points - 1, updated_at = ? WHERE user_id = ? AND skill_points > 0",
            "mp" => "UPDATE rpg_characters SET max_mp = max_mp + 15, mp = mp + 15, skill_points = skill_points - 1, updated_at = ? WHERE user_id = ? AND skill_points > 0",
            "str" => "UPDATE rpg_characters SET strength = strength + 3, skill_points = skill_points - 1, updated_at = ? WHERE user_id = ? AND skill_points > 0",
            "def" => "UPDATE rpg_characters SET defense = defense + 3, skill_points = skill_points - 1, updated_at = ? WHERE user_id = ? AND skill_points > 0",
            "agi" => "UPDATE rpg_characters SET agility = agility + 3, skill_points = skill_points - 1, updated_at = ? WHERE user_id = ? AND skill_points > 0",
            "int" => "UPDATE rpg_characters SET intelligence = intelligence + 3, skill_points = skill_points - 1, updated_at = ? WHERE user_id = ? AND skill_points > 0",
            _ => return Err(VexoraError::Validation("Stat tidak valid (hp/mp/str/def/agi/int).".into())),
        };
        sqlx::query(sql)
            .bind(now_unix())
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Self::require_character(db, user_id).await
    }

    pub async fn start_battle(
        db: &Database,
        mgr: &RpgBattleManager,
        user_id: &str,
        zone: RpgZone,
        force_boss: bool,
        is_daily: bool,
    ) -> VexoraResult<RpgBattleSession> {
        let ch = Self::require_character(db, user_id).await?;
        if ch.level < zone.min_level() {
            return Err(VexoraError::Validation(format!(
                "Zona **{}** membutuhkan minimal Karakter **Level {}**!",
                zone.title(),
                zone.min_level()
            )));
        }
        if is_daily && (now_unix() - ch.last_daily_adv) < 86_400 {
            let rem = 86_400 - (now_unix() - ch.last_daily_adv);
            return Err(VexoraError::CooldownActive { remaining_secs: rem });
        }

        let stats = Self::computed_stats(db, &ch).await?;
        let (enemy_name, is_boss) = {
            let mut rng = rand::rng();
            let boss = force_boss || rng.random_range(0..100) < 25;
            let name = match (zone, boss) {
                (RpgZone::World, false) => ["Cyber Slime", "Rogue Drone", "Plains Wolf"][rng.random_range(0..3)],
                (RpgZone::World, true) => "Alpha Mecha Stalker [BOSS]",
                (RpgZone::Forest, false) => ["Venom Treant", "Shadow Stag", "Corrupted Sprite"][rng.random_range(0..3)],
                (RpgZone::Forest, true) => "Elder Sylvan Hydra [BOSS]",
                (RpgZone::Cave, false) => ["Crystal Golem", "Obsidian Bat", "Magma Crawler"][rng.random_range(0..3)],
                (RpgZone::Cave, true) => "Abyssal Wyrm [BOSS]",
                (RpgZone::Dungeon, false) => ["Skeletal Knight", "Void Cultist", "Iron Gargoyle"][rng.random_range(0..3)],
                (RpgZone::Dungeon, true) => "Dread Warden Vexor [BOSS]",
                (RpgZone::Castle, false) => ["Crimson Vanguard", "Astral Sentinel", "Phantom Blade"][rng.random_range(0..3)],
                (RpgZone::Castle, true) => "Eclipse Emperor Malakor [BOSS]",
            };
            (name.to_string(), boss)
        };

        let mult = zone.difficulty_mult() * if is_boss { 1.6 } else { 1.0 };
        let scale = 1.0 + (ch.level as f64 - 1.0) * 0.22;
        let enemy_hp = (85.0 * mult * scale).round() as i64;
        let enemy_atk = (14.0 * mult * scale).round() as i64;
        let enemy_def = (6.0 * mult * scale).round() as i64;

        let battle_id = generate_room_code();
        let session = RpgBattleSession {
            battle_id: battle_id.clone(),
            user_id: user_id.to_string(),
            zone,
            is_boss,
            is_daily,
            enemy_name: enemy_name.clone(),
            enemy_hp,
            enemy_max_hp: enemy_hp,
            enemy_atk,
            enemy_def,
            player_hp: stats.max_hp,
            player_max_hp: stats.max_hp,
            player_mp: stats.max_mp,
            player_max_mp: stats.max_mp,
            defending: false,
            total_damage_dealt: 0,
            turn: 1,
            finished: false,
            settled: false,
            logs: vec![format!(
                "⚔️ Pertempuran dimulai di **{}** melawan **{enemy_name}**!",
                zone.title()
            )],
            reward_summary: None,
        };

        mgr.battles
            .insert(battle_id, Arc::new(Mutex::new(session.clone())));
        Ok(session)
    }

    pub async fn take_battle_turn(
        db: &Database,
        battle: &mut RpgBattleSession,
        user_id: &str,
        action: &str,
    ) -> VexoraResult<()> {
        if battle.user_id != user_id {
            return Err(VexoraError::UnauthorizedAction);
        }
        if battle.finished {
            return Err(VexoraError::SessionEnded);
        }

        let ch = Self::require_character(db, user_id).await?;
        let stats = Self::computed_stats(db, &ch).await?;
        let class = RpgClass::from_str(&ch.class_id).unwrap_or(RpgClass::Warrior);
        let (_, _, _, _, _, _, skill_name) = class.base_stats();

        battle.defending = false;
        let rng_roll = || {
            let mut r = rand::rng();
            (r.random_range(0..100), r.random_range(85..=115))
        };

        match action {
            "attack" => {
                let (crit_roll, var) = rng_roll();
                let is_crit = crit_roll < (10 + stats.agility / 2).min(45);
                let base = ((stats.strength + stats.weapon_power) * var / 100 - battle.enemy_def / 2).max(8);
                let dmg = if is_crit { (base * 17) / 10 } else { base };
                battle.enemy_hp = (battle.enemy_hp - dmg).max(0);
                battle.total_damage_dealt += dmg;
                battle.logs.push(if is_crit {
                    format!("💥 **CRITICAL!** Seranganmu menghasilkan **{dmg}** damage!")
                } else {
                    format!("⚔️ Kamu menyerang sebesar **{dmg}** damage!")
                });
            }
            "skill" => {
                if battle.player_mp < 20 {
                    return Err(VexoraError::Validation("Mana (MP) tidak cukup (butuh 20 MP)!".into()));
                }
                battle.player_mp -= 20;
                let (crit_roll, var) = rng_roll();
                let power_stat = if matches!(class, RpgClass::Mage | RpgClass::Paladin) {
                    stats.intelligence + stats.weapon_power
                } else {
                    stats.strength + stats.weapon_power
                };
                let is_crit = crit_roll < (18 + stats.intelligence / 2).min(55);
                let base = ((power_stat * 18 / 10) * var / 100 - battle.enemy_def / 3).max(16);
                let dmg = if is_crit { (base * 18) / 10 } else { base };
                battle.enemy_hp = (battle.enemy_hp - dmg).max(0);
                battle.total_damage_dealt += dmg;
                battle.logs.push(format!(
                    "✨ Kamu melepaskan **{skill_name}** → **{dmg}** damage!{}",
                    if is_crit { " (CRITICAL!)" } else { "" }
                ));
            }
            "defend" => {
                battle.defending = true;
                battle.player_mp = (battle.player_mp + 15).min(battle.player_max_mp);
                battle.logs.push("🛡️ Kamu bersiap bertahan (-55% damage masuk & +15 MP).".into());
            }
            "potion" => {
                let res = sqlx::query(
                    "UPDATE rpg_inventory SET quantity = quantity - 1 WHERE user_id = ? AND item_key = 'hp_potion' AND quantity >= 1",
                )
                .bind(user_id)
                .execute(&db.pool)
                .await?;
                if res.rows_affected() == 0 {
                    return Err(VexoraError::Validation(
                        "HP Potion habis! Dapatkan dari drop monster atau beli di Shop RPG.".into(),
                    ));
                }
                let heal = (battle.player_max_hp * 45) / 100;
                battle.player_hp = (battle.player_hp + heal).min(battle.player_max_hp);
                battle.logs.push(format!("🧪 Minum HP Potion! Pulih **+{heal} HP**."));
            }
            _ => return Err(VexoraError::Validation("Aksi pertempuran tidak valid.".into())),
        }

        // Check enemy defeat
        if battle.enemy_hp <= 0 {
            battle.finished = true;
            if !battle.settled {
                battle.settled = true;
                Self::settle_victory(db, battle, &ch).await?;
            }
            return Ok(());
        }

        // Enemy AI turn
        let (dodge_roll, var) = rng_roll();
        let dodge_chance = (stats.agility / 2).min(35);
        if dodge_roll < dodge_chance {
            battle.logs.push("💨 **DODGE!** Kamu berhasil menghindar dari serangan musuh!".into());
        } else {
            let mut dmg = ((battle.enemy_atk * var / 100) - stats.defense / 2).max(4);
            if battle.defending {
                dmg = (dmg * 45 / 100).max(2);
            }
            battle.player_hp = (battle.player_hp - dmg).max(0);
            battle.logs.push(format!(
                "💢 **{}** menyerang balik → **-{dmg} HP**!",
                battle.enemy_name
            ));
        }

        if battle.player_hp <= 0 {
            battle.finished = true;
            battle.settled = true;
            sqlx::query(
                "INSERT INTO rpg_battles (user_id, zone, enemy_name, is_boss, outcome, damage_dealt, exp_gained, coins_gained, created_at) VALUES (?, ?, ?, ?, 'loss', ?, 15, 0, ?)",
            )
            .bind(user_id)
            .bind(battle.zone.as_str())
            .bind(&battle.enemy_name)
            .bind(i64::from(battle.is_boss))
            .bind(battle.total_damage_dealt)
            .bind(now_unix())
            .execute(&db.pool)
            .await?;
            battle.reward_summary = Some("💀 Kamu tumbang di pertempuran... Pulihkan dirimu dan coba lagi!".into());
        } else {
            battle.turn += 1;
        }
        Ok(())
    }

    async fn settle_victory(
        db: &Database,
        battle: &mut RpgBattleSession,
        ch: &RpgCharacter,
    ) -> VexoraResult<()> {
        let now = now_unix();
        let mult = battle.zone.difficulty_mult()
            * if battle.is_boss { 2.0 } else { 1.0 }
            * if battle.is_daily { 1.5 } else { 1.0 };

        let exp_gain = (55.0 * mult).round() as i64;
        let coin_gain = (95.0 * mult).round() as i64;

        let mut new_exp = ch.exp + exp_gain;
        let mut new_lvl = ch.level;
        let mut sp_gain = 0i64;
        let mut hp_gain = 0i64;
        let mut mp_gain = 0i64;
        while new_exp >= Self::exp_for_next_level(new_lvl) {
            new_exp -= Self::exp_for_next_level(new_lvl);
            new_lvl += 1;
            sp_gain += 2;
            hp_gain += 18;
            mp_gain += 8;
        }

        // Roll equipment drop with 6 rarities
        let drop_roll = {
            let mut rng = rand::rng();
            (
                rng.random_range(1..=100),
                rng.random_range(0..5),
                rng.random_range(0..100),
            )
        };

        let loot_note: Option<String>;
        if drop_roll.0 <= if battle.is_boss { 85 } else { 42 } {
            let rarity = match drop_roll.2 {
                0..=44 => Rarity::Common,
                45..=70 => Rarity::Uncommon,
                71..=85 => Rarity::Rare,
                86..=94 => Rarity::Epic,
                95..=98 => Rarity::Legendary,
                _ => Rarity::Mythic,
            };
            let slots = ["weapon", "armor", "helmet", "boots", "accessory"];
            let slot = slots[drop_roll.1];
            let slot_title = match slot {
                "weapon" => "Blade",
                "armor" => "Plate",
                "helmet" => "Helm",
                "boots" => "Greaves",
                _ => "Relic",
            };
            let item_name = format!("{} {} {}", rarity.as_str(), battle.zone.as_str().to_ascii_uppercase(), slot_title);
            let power = ((10.0 + ch.level as f64 * 2.5) * rarity.multiplier()).round() as i64;
            let bonus_hp = if matches!(slot, "armor" | "helmet") { power * 2 } else { 0 };
            let bonus_str = if slot == "weapon" { power / 2 } else { 0 };
            let bonus_def = if matches!(slot, "armor" | "helmet" | "boots") { power / 3 } else { 0 };
            let bonus_agi = if slot == "boots" { power / 2 } else { 0 };
            let bonus_int = if slot == "accessory" { power / 2 } else { 0 };

            sqlx::query(
                r#"
                INSERT INTO rpg_equipment (
                    user_id, item_key, name, slot, rarity, power, bonus_hp, bonus_str, bonus_def, bonus_agi, bonus_int, acquired_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
            )
            .bind(&battle.user_id)
            .bind(format!("rpg_{slot}_{}", rarity.as_str().to_ascii_lowercase()))
            .bind(&item_name)
            .bind(slot)
            .bind(rarity.as_str())
            .bind(power)
            .bind(bonus_hp)
            .bind(bonus_str)
            .bind(bonus_def)
            .bind(bonus_agi)
            .bind(bonus_int)
            .bind(now)
            .execute(&db.pool)
            .await?;

            loot_note = Some(format!("{} **{item_name}** (`{}` • +{power} PWR)", rarity.emoji(), rarity.as_str()));
        } else {
            // Grant 1 HP potion instead
            sqlx::query(
                "INSERT INTO rpg_inventory (user_id, item_key, quantity) VALUES (?, 'hp_potion', 1) ON CONFLICT(user_id, item_key) DO UPDATE SET quantity = quantity + 1",
            )
            .bind(&battle.user_id)
            .execute(&db.pool)
            .await?;
            loot_note = Some("🧪 **1x HP Potion**".into());
        }

        let dung_inc = i64::from(matches!(battle.zone, RpgZone::Dungeon | RpgZone::Castle));
        let boss_inc = i64::from(battle.is_boss);
        let daily_ts = if battle.is_daily { now } else { ch.last_daily_adv };

        sqlx::query(
            r#"
            UPDATE rpg_characters
            SET level = ?,
                exp = ?,
                max_hp = max_hp + ?,
                hp = max_hp + ?,
                max_mp = max_mp + ?,
                mp = max_mp + ?,
                skill_points = skill_points + ?,
                current_zone = ?,
                adventures_done = adventures_done + 1,
                dungeons_cleared = dungeons_cleared + ?,
                bosses_defeated = bosses_defeated + ?,
                last_daily_adv = ?,
                updated_at = ?
            WHERE user_id = ?
            "#,
        )
        .bind(new_lvl)
        .bind(new_exp)
        .bind(hp_gain)
        .bind(hp_gain)
        .bind(mp_gain)
        .bind(mp_gain)
        .bind(sp_gain)
        .bind(battle.zone.as_str())
        .bind(dung_inc)
        .bind(boss_inc)
        .bind(daily_ts)
        .bind(now)
        .bind(&battle.user_id)
        .execute(&db.pool)
        .await?;

        EconomyService::credit_coins(
            db,
            &battle.user_id,
            coin_gain,
            "rpg_battle",
            Some(&battle.enemy_name),
        )
        .await?;

        sqlx::query(
            "INSERT INTO rpg_battles (user_id, zone, enemy_name, is_boss, outcome, damage_dealt, exp_gained, coins_gained, loot_dropped, created_at) VALUES (?, ?, ?, ?, 'win', ?, ?, ?, ?, ?)",
        )
        .bind(&battle.user_id)
        .bind(battle.zone.as_str())
        .bind(&battle.enemy_name)
        .bind(boss_inc)
        .bind(battle.total_damage_dealt)
        .bind(exp_gain)
        .bind(coin_gain)
        .bind(loot_note.as_deref())
        .bind(now)
        .execute(&db.pool)
        .await?;

        // Advance RPG storyline quest
        sqlx::query(
            "UPDATE rpg_quests SET progress = MIN(target, progress + 1), completed = CASE WHEN progress + 1 >= target THEN 1 ELSE completed END WHERE user_id = ? AND quest_key = 'story_1'",
        )
        .bind(&battle.user_id)
        .execute(&db.pool)
        .await?;

        let lvl_msg = if new_lvl > ch.level {
            format!("\n🎊 **RPG LEVEL UP ke Level {new_lvl}!** (+{sp_gain} Skill Points)")
        } else {
            String::new()
        };
        battle.reward_summary = Some(format!(
            "🏆 **KEMENANGAN!**\n• +{coin_gain} Coins 🪙  •  +{exp_gain} RPG EXP ✨\n• Drop: {}{lvl_msg}",
            loot_note.unwrap_or_else(|| "-".into())
        ));
        Ok(())
    }
}
