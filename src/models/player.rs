use serde::{Deserialize, Serialize};

/// Persistent player profile, economy, and leveling data.
#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct Player {
    pub user_id: String,
    pub username: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub wallet: i64,
    pub bank: i64,
    pub bank_capacity: i64,
    pub xp: i64,
    pub level: i64,
    pub total_xp: i64,
    pub total_wins: i64,
    pub total_losses: i64,
    pub total_draws: i64,
    pub games_played: i64,
    pub win_streak: i64,
    pub best_win_streak: i64,
    pub daily_streak: i64,
    pub total_earned: i64,
    pub total_wagered: i64,
    pub equipped_rod: Option<String>,
    pub equipped_pickaxe: Option<String>,
    pub equipped_badge: Option<String>,
    pub xp_boost_until: i64,
    pub luck_boost_until: i64,
    #[serde(default)]
    pub prestige_level: i64,
    #[serde(default)]
    pub prestige_badge: Option<String>,
    #[serde(default)]
    pub prestige_bonus_pct: i64,
    #[serde(default)]
    pub active_title: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Player {
    /// Total net worth across wallet and bank.
    pub const fn net_worth(&self) -> i64 {
        self.wallet.saturating_add(self.bank)
    }

    /// Overall win rate percentage (0.0 - 100.0).
    pub fn win_rate(&self) -> f64 {
        if self.games_played <= 0 {
            0.0
        } else {
            (self.total_wins as f64 / self.games_played as f64) * 100.0
        }
    }
}

/// Per-game player statistics stored permanently in SQLite.
#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct GameStat {
    pub user_id: String,
    pub game_id: String,
    pub played: i64,
    pub wins: i64,
    pub losses: i64,
    pub draws: i64,
    pub best_score: i64,
    pub coins_won: i64,
    pub xp_earned: i64,
    pub current_streak: i64,
    pub best_streak: i64,
}

impl GameStat {
    pub fn win_rate(&self) -> f64 {
        if self.played <= 0 {
            0.0
        } else {
            (self.wins as f64 / self.played as f64) * 100.0
        }
    }
}

/// Owned inventory item row.
#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct InventoryEntry {
    pub user_id: String,
    pub item_id: String,
    pub quantity: i64,
    pub acquired_at: i64,
}

/// Unlocked achievement row.
#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct PlayerAchievement {
    pub user_id: String,
    pub achievement_id: String,
    pub unlocked_at: i64,
    pub claimed: i64,
}

/// Supported leaderboard rankings.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum LeaderboardCategory {
    Richest,
    HighestLevel,
    MostWins,
    MostXp,
    MostGamesPlayed,
}

impl LeaderboardCategory {
    pub const ALL: [Self; 5] = [
        Self::Richest,
        Self::HighestLevel,
        Self::MostWins,
        Self::MostXp,
        Self::MostGamesPlayed,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Richest => "richest",
            Self::HighestLevel => "level",
            Self::MostWins => "wins",
            Self::MostXp => "xp",
            Self::MostGamesPlayed => "games",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "level" => Self::HighestLevel,
            "wins" => Self::MostWins,
            "xp" => Self::MostXp,
            "games" => Self::MostGamesPlayed,
            _ => Self::Richest,
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::Richest => "Richest Players",
            Self::HighestLevel => "Highest Level",
            Self::MostWins => "Most Wins",
            Self::MostXp => "Most Total XP",
            Self::MostGamesPlayed => "Most Games Played",
        }
    }

    pub const fn emoji(self) -> &'static str {
        match self {
            Self::Richest => "💰",
            Self::HighestLevel => "⚡",
            Self::MostWins => "🏆",
            Self::MostXp => "✨",
            Self::MostGamesPlayed => "🎮",
        }
    }
}

/// Single row in a leaderboard page.
#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct LeaderboardEntry {
    pub user_id: String,
    pub display_name: String,
    pub level: i64,
    pub total_xp: i64,
    pub net_worth: i64,
    pub total_wins: i64,
    pub games_played: i64,
}
