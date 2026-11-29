pub mod achievement;
pub mod economy;
pub mod ecosystem;
pub mod error;
pub mod game;
pub mod multiplayer;
pub mod player;

pub use achievement::{ACHIEVEMENTS, AchievementDef, AchievementStatus, achievement_description_lang};
pub use economy::{EconomyReceipt, ItemKind, SHOP_ITEMS, ShopItem, find_shop_item};
pub use ecosystem::*;
pub use error::{VexoraError, VexoraResult};
pub use game::{GameCategory, GameId, GameMode, GameOutcome, GameRewardSummary};
pub use multiplayer::{ChallengeInvite, LobbyRoom, LobbyStatus, LobbyVisibility, MatchmakingTicket};
pub use player::{GameStat, InventoryEntry, LeaderboardCategory, LeaderboardEntry, Player, PlayerAchievement};
