use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Rarity {
    Common,
    Uncommon,
    Rare,
    Epic,
    Legendary,
    Mythic,
    Limited,
}

impl Rarity {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Common => "Common",
            Self::Uncommon => "Uncommon",
            Self::Rare => "Rare",
            Self::Epic => "Epic",
            Self::Legendary => "Legendary",
            Self::Mythic => "Mythic",
            Self::Limited => "Limited",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "uncommon" => Self::Uncommon,
            "rare" => Self::Rare,
            "epic" => Self::Epic,
            "legendary" => Self::Legendary,
            "mythic" => Self::Mythic,
            "limited" => Self::Limited,
            _ => Self::Common,
        }
    }

    pub const fn emoji(self) -> &'static str {
        match self {
            Self::Common => "⚪",
            Self::Uncommon => "🟢",
            Self::Rare => "🔵",
            Self::Epic => "🟣",
            Self::Legendary => "🟡",
            Self::Mythic => "🔴",
            Self::Limited => "💠",
        }
    }

    pub const fn multiplier(self) -> f64 {
        match self {
            Self::Common => 1.0,
            Self::Uncommon => 1.25,
            Self::Rare => 1.6,
            Self::Epic => 2.1,
            Self::Legendary => 2.8,
            Self::Mythic => 3.7,
            Self::Limited => 4.0,
        }
    }
}

// ============================================================================
// RPG MODELS
// ============================================================================

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum RpgClass {
    Warrior,
    Mage,
    Assassin,
    Archer,
    Paladin,
    Berserker,
}

impl RpgClass {
    pub const ALL: [Self; 6] = [
        Self::Warrior,
        Self::Mage,
        Self::Assassin,
        Self::Archer,
        Self::Paladin,
        Self::Berserker,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Warrior => "warrior",
            Self::Mage => "mage",
            Self::Assassin => "assassin",
            Self::Archer => "archer",
            Self::Paladin => "paladin",
            Self::Berserker => "berserker",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "warrior" => Some(Self::Warrior),
            "mage" => Some(Self::Mage),
            "assassin" => Some(Self::Assassin),
            "archer" => Some(Self::Archer),
            "paladin" => Some(Self::Paladin),
            "berserker" => Some(Self::Berserker),
            _ => None,
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::Warrior => "Warrior",
            Self::Mage => "Mage",
            Self::Assassin => "Assassin",
            Self::Archer => "Archer",
            Self::Paladin => "Paladin",
            Self::Berserker => "Berserker",
        }
    }

    pub const fn emoji(self) -> &'static str {
        match self {
            Self::Warrior => "🛡️",
            Self::Mage => "🔮",
            Self::Assassin => "🗡️",
            Self::Archer => "🏹",
            Self::Paladin => "⚔️",
            Self::Berserker => "🪓",
        }
    }

    /// Returns (hp, mp, str, def, agi, int, signature_skill)
    pub const fn base_stats(self) -> (i64, i64, i64, i64, i64, i64, &'static str) {
        match self {
            Self::Warrior => (150, 50, 16, 14, 10, 8, "Titan Cleave"),
            Self::Mage => (105, 130, 8, 9, 11, 20, "Arcane Nova"),
            Self::Assassin => (115, 70, 15, 9, 20, 11, "Shadow Ambush"),
            Self::Archer => (120, 75, 14, 10, 18, 12, "Piercing Volley"),
            Self::Paladin => (165, 90, 13, 17, 9, 13, "Holy Aegis Strike"),
            Self::Berserker => (145, 45, 21, 10, 13, 6, "Bloodlust Rampage"),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum RpgZone {
    World,
    Forest,
    Dungeon,
    Cave,
    Castle,
}

impl RpgZone {
    pub const ALL: [Self; 5] = [
        Self::World,
        Self::Forest,
        Self::Cave,
        Self::Dungeon,
        Self::Castle,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::World => "world",
            Self::Forest => "forest",
            Self::Dungeon => "dungeon",
            Self::Cave => "cave",
            Self::Castle => "castle",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "forest" => Self::Forest,
            "dungeon" => Self::Dungeon,
            "cave" => Self::Cave,
            "castle" => Self::Castle,
            _ => Self::World,
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::World => "Astral Plains (World)",
            Self::Forest => "Whispering Forest",
            Self::Cave => "Obsidian Cave",
            Self::Dungeon => "Abyssal Dungeon",
            Self::Castle => "Eclipse Citadel (Castle)",
        }
    }

    pub const fn min_level(self) -> i64 {
        match self {
            Self::World => 1,
            Self::Forest => 2,
            Self::Cave => 4,
            Self::Dungeon => 6,
            Self::Castle => 9,
        }
    }

    pub const fn difficulty_mult(self) -> f64 {
        match self {
            Self::World => 1.0,
            Self::Forest => 1.35,
            Self::Cave => 1.75,
            Self::Dungeon => 2.25,
            Self::Castle => 3.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct RpgCharacter {
    pub user_id: String,
    pub name: String,
    pub class_id: String,
    pub level: i64,
    pub exp: i64,
    pub hp: i64,
    pub max_hp: i64,
    pub mp: i64,
    pub max_mp: i64,
    pub strength: i64,
    pub defense: i64,
    pub agility: i64,
    pub intelligence: i64,
    pub skill_points: i64,
    pub current_zone: String,
    pub adventures_done: i64,
    pub dungeons_cleared: i64,
    pub bosses_defeated: i64,
    pub last_daily_adv: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct RpgEquipment {
    pub id: i64,
    pub user_id: String,
    pub item_key: String,
    pub name: String,
    pub slot: String,
    pub rarity: String,
    pub power: i64,
    pub bonus_hp: i64,
    pub bonus_str: i64,
    pub bonus_def: i64,
    pub bonus_agi: i64,
    pub bonus_int: i64,
    pub upgrade_level: i64,
    pub equipped: i64,
    pub listed_market: i64,
    pub acquired_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct RpgInventoryItem {
    pub user_id: String,
    pub item_key: String,
    pub quantity: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct RpgBattleLog {
    pub id: i64,
    pub user_id: String,
    pub zone: String,
    pub enemy_name: String,
    pub is_boss: i64,
    pub outcome: String,
    pub damage_dealt: i64,
    pub exp_gained: i64,
    pub coins_gained: i64,
    pub loot_dropped: Option<String>,
    pub created_at: i64,
}

// ============================================================================
// PET MODELS
// ============================================================================

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct UserPet {
    pub id: i64,
    pub user_id: String,
    pub species_id: String,
    pub nickname: String,
    pub rarity: String,
    pub level: i64,
    pub exp: i64,
    pub hp: i64,
    pub max_hp: i64,
    pub attack: i64,
    pub defense: i64,
    pub speed: i64,
    pub skill_name: String,
    pub evolution_stage: i64,
    pub hunger: i64,
    pub happiness: i64,
    pub is_active: i64,
    pub listed_market: i64,
    pub acquired_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct PetBattleRecord {
    pub id: i64,
    pub attacker_id: String,
    pub defender_id: Option<String>,
    pub attacker_pet_id: i64,
    pub defender_pet_id: Option<i64>,
    pub mode: String,
    pub winner_user_id: Option<String>,
    pub exp_gained: i64,
    pub coins_gained: i64,
    pub created_at: i64,
}

// ============================================================================
// CARDS & GACHA MODELS
// ============================================================================

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct UserCard {
    pub id: i64,
    pub user_id: String,
    pub card_id: String,
    pub series: String,
    pub name: String,
    pub rarity: String,
    pub attack: i64,
    pub defense: i64,
    pub ability: String,
    pub level: i64,
    pub copies: i64,
    pub listed_market: i64,
    pub acquired_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct CardDuel {
    pub id: i64,
    pub challenger_id: String,
    pub opponent_id: String,
    pub challenger_card_id: String,
    pub opponent_card_id: Option<String>,
    pub status: String,
    pub winner_id: Option<String>,
    pub challenger_power: Option<i64>,
    pub opponent_power: Option<i64>,
    pub created_at: i64,
    pub expires_at: i64,
    pub resolved_at: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct GachaHistoryRow {
    pub id: i64,
    pub user_id: String,
    pub banner_id: String,
    pub card_id: String,
    pub rarity: String,
    pub was_pity: i64,
    pub cost: i64,
    pub created_at: i64,
}

// ============================================================================
// GUILD & GUILD WAR MODELS
// ============================================================================

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct Guild {
    pub id: i64,
    pub name: String,
    pub tag: String,
    pub description: String,
    pub owner_id: String,
    pub level: i64,
    pub exp: i64,
    pub treasury: i64,
    pub max_members: i64,
    pub war_wins: i64,
    pub war_losses: i64,
    pub war_score: i64,
    pub announcement: Option<String>,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct GuildMember {
    pub guild_id: i64,
    pub user_id: String,
    pub role: String,
    pub contribution: i64,
    pub joined_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct GuildWar {
    pub id: i64,
    pub challenger_guild_id: i64,
    pub defender_guild_id: i64,
    pub status: String,
    pub challenger_score: i64,
    pub defender_score: i64,
    pub wager: i64,
    pub winner_guild_id: Option<i64>,
    pub started_at: Option<i64>,
    pub ends_at: Option<i64>,
    pub created_at: i64,
}

// ============================================================================
// TOURNAMENT MODELS
// ============================================================================

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct Tournament {
    pub id: i64,
    pub name: String,
    pub game_id: String,
    pub format: String,
    pub max_players: i64,
    pub entry_fee: i64,
    pub reward_pool: i64,
    pub rules: String,
    pub status: String,
    pub creator_id: String,
    pub winner_id: Option<String>,
    pub starts_at: i64,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct TournamentPlayer {
    pub tournament_id: i64,
    pub user_id: String,
    pub seed: i64,
    pub eliminated: i64,
    pub wins: i64,
    pub losses: i64,
    pub points: i64,
    pub joined_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct TournamentMatch {
    pub id: i64,
    pub tournament_id: i64,
    pub round_num: i64,
    pub match_num: i64,
    pub bracket_side: String,
    pub player1_id: Option<String>,
    pub player2_id: Option<String>,
    pub winner_id: Option<String>,
    pub score_text: Option<String>,
    pub status: String,
    pub scheduled_at: i64,
    pub report_status: String,
    pub reported_by: Option<String>,
    pub reported_winner_id: Option<String>,
    pub reported_score: Option<String>,
    pub reported_at: Option<i64>,
}

// ============================================================================
// MARKETPLACE MODELS
// ============================================================================

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct MarketListing {
    pub id: i64,
    pub seller_id: String,
    pub item_category: String,
    pub ref_id: Option<i64>,
    pub item_key: String,
    pub title: String,
    pub rarity: String,
    pub quantity: i64,
    pub price: i64,
    pub tax_bps: i64,
    pub status: String,
    pub buyer_id: Option<String>,
    pub expires_at: i64,
    pub created_at: i64,
    pub sold_at: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct MarketTransaction {
    pub id: i64,
    pub listing_id: i64,
    pub seller_id: String,
    pub buyer_id: String,
    pub item_key: String,
    pub item_category: String,
    pub price: i64,
    pub tax_paid: i64,
    pub created_at: i64,
}

// ============================================================================
// QUESTS, BATTLE PASS, SEASONAL EVENTS & PRESTIGE MODELS
// ============================================================================

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct UserQuest {
    pub id: i64,
    pub user_id: String,
    pub quest_id: String,
    pub cadence: String,
    pub period_key: String,
    pub progress: i64,
    pub target: i64,
    pub completed: i64,
    pub claimed: i64,
    pub rerolled: i64,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct UserBattlePass {
    pub user_id: String,
    pub season_id: i64,
    pub level: i64,
    pub exp: i64,
    pub is_premium: i64,
    pub claimed_free_tiers: String,
    pub claimed_premium_tiers: String,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct SeasonalEvent {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub theme: String,
    pub description: String,
    pub currency_name: String,
    pub boss_name: String,
    pub boss_hp: i64,
    pub boss_max_hp: i64,
    pub starts_at: i64,
    pub ends_at: i64,
    pub active: i64,
    pub created_by: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct EventParticipant {
    pub event_id: i64,
    pub user_id: String,
    pub event_currency: i64,
    pub event_points: i64,
    pub boss_damage: i64,
    pub missions_done: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct PrestigeHistory {
    pub id: i64,
    pub user_id: String,
    pub prestige_level: i64,
    pub from_level: i64,
    pub bonus_coins: i64,
    pub title_unlocked: String,
    pub created_at: i64,
}

// ============================================================================
// WEBSITE, SERVER SETTINGS & AUDIT LOGS
// ============================================================================

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct UserSettings {
    pub user_id: String,
    pub bio: String,
    pub theme_accent: String,
    pub notifications_enabled: i64,
    pub trade_enabled: i64,
    pub showcase_card_id: Option<String>,
    pub language: String,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct ServerSettings {
    pub guild_id: String,
    pub guild_name: String,
    pub welcome_enabled: i64,
    pub welcome_channel_id: Option<String>,
    pub level_up_notify: i64,
    pub xp_multiplier: f64,
    pub economy_multiplier: f64,
    pub market_tax_bps: i64,
    pub disabled_commands_json: String,
    pub admin_role_ids_json: String,
    pub reminder_enabled: i64,
    pub reminder_channel_id: Option<String>,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct ReminderPref {
    pub user_id: String,
    pub dm_enabled: i64,
    pub notify_daily: i64,
    pub notify_quests: i64,
    pub notify_events: i64,
    pub last_dm_at: i64,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct OutboxEntry {
    pub id: i64,
    pub user_id: String,
    pub guild_id: Option<String>,
    pub kind: String,
    pub destination: String,
    pub dedupe_key: String,
    pub payload: String,
    pub status: String,
    pub attempts: i64,
    pub next_attempt_at: i64,
    pub created_at: i64,
    pub sent_at: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct EconomyTxRow {
    pub id: i64,
    pub user_id: String,
    pub tx_type: String,
    pub amount: i64,
    pub metadata: Option<String>,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct AuditLog {
    pub id: i64,
    pub actor_id: String,
    pub scope: String,
    pub action: String,
    pub details: Option<String>,
    pub created_at: i64,
}
