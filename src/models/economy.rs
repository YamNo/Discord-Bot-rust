use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum ItemKind {
    FishingRod,
    Pickaxe,
    XpBooster,
    LuckBooster,
    VaultUpgrade,
    MysteryCrate,
    Badge,
}

impl ItemKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::FishingRod => "Fishing Gear",
            Self::Pickaxe => "Mining Gear",
            Self::XpBooster => "XP Booster",
            Self::LuckBooster => "Luck Booster",
            Self::VaultUpgrade => "Bank Upgrade",
            Self::MysteryCrate => "Loot Crate",
            Self::Badge => "Profile Badge",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ShopItem {
    pub id: &'static str,
    pub name: &'static str,
    pub emoji: &'static str,
    pub price: i64,
    pub kind: ItemKind,
    pub description: &'static str,
    pub power_bonus: i64,
}

pub const SHOP_ITEMS: &[ShopItem] = &[
    ShopItem {
        id: "rod_carbon",
        name: "Carbon Fiber Rod",
        emoji: "🎣",
        price: 750,
        kind: ItemKind::FishingRod,
        description: "Meningkatkan peluang tangkapan langka & +35% profit Fishing.",
        power_bonus: 35,
    },
    ShopItem {
        id: "rod_vexora",
        name: "Vexora Quantum Rod",
        emoji: "🔱",
        price: 2800,
        kind: ItemKind::FishingRod,
        description: "Joran mythic: peluang Leviathan lebih tinggi & +85% profit Fishing.",
        power_bonus: 85,
    },
    ShopItem {
        id: "pick_titanium",
        name: "Titanium Pickaxe",
        emoji: "⛏️",
        price: 850,
        kind: ItemKind::Pickaxe,
        description: "Mengurangi risiko runtuh dan +40% hasil bijih Mining.",
        power_bonus: 40,
    },
    ShopItem {
        id: "pick_plasma",
        name: "Plasma Drill",
        emoji: "💠",
        price: 3200,
        kind: ItemKind::Pickaxe,
        description: "Bor laser berkecepatan tinggi: +95% hasil Mining & bonus Crystal.",
        power_bonus: 95,
    },
    ShopItem {
        id: "boost_xp_1h",
        name: "Overdrive XP Chip (1h)",
        emoji: "⚡",
        price: 600,
        kind: ItemKind::XpBooster,
        description: "Menggandakan (2x) seluruh perolehan XP selama 1 jam.",
        power_bonus: 3600,
    },
    ShopItem {
        id: "boost_luck_1h",
        name: "Neon Clover Charm (1h)",
        emoji: "🍀",
        price: 650,
        kind: ItemKind::LuckBooster,
        description: "Meningkatkan keberuntungan +20% pada Fishing, Mining, dan Crates selama 1 jam.",
        power_bonus: 3600,
    },
    ShopItem {
        id: "vault_expand",
        name: "Cyber Bank Vault (+10k Cap)",
        emoji: "🏦",
        price: 1200,
        kind: ItemKind::VaultUpgrade,
        description: "Langsung menambah kapasitas penyimpanan Bank sebesar +10,000 Coins.",
        power_bonus: 10_000,
    },
    ShopItem {
        id: "crate_vexora",
        name: "Vexora Mystery Crate",
        emoji: "🎁",
        price: 500,
        kind: ItemKind::MysteryCrate,
        description: "Buka di /inventory untuk hadiah acak hingga 2,500 Coins & Booster!",
        power_bonus: 1,
    },
    ShopItem {
        id: "badge_cyber",
        name: "Cyber Runner Badge",
        emoji: "🟣",
        price: 1500,
        kind: ItemKind::Badge,
        description: "Badge eksklusif neon ungu yang tampil di /profile milikmu.",
        power_bonus: 1,
    },
    ShopItem {
        id: "badge_apex",
        name: "Apex Strategist Crown",
        emoji: "👑",
        price: 5000,
        kind: ItemKind::Badge,
        description: "Mahkota prestisius untuk para penguasa arena Vexora.",
        power_bonus: 2,
    },
];

impl ShopItem {
    pub fn description_lang(self, lang: crate::utils::Lang) -> &'static str {
        match lang {
            crate::utils::Lang::Id => self.description,
            crate::utils::Lang::En => match self.id {
                "rod_carbon" => "Increases rare catch odds & +35% Fishing profit.",
                "rod_vexora" => "Mythic rod: higher Leviathan odds & +85% Fishing profit.",
                "pick_titanium" => "Reduces cave-in risk & +40% Mining ore yield.",
                "pick_plasma" => "High-speed laser drill: +95% Mining yield & Crystal bonus.",
                "boost_xp_1h" => "Doubles (2x) all XP gained for 1 hour.",
                "boost_luck_1h" => "Boosts luck by +20% in Fishing, Mining, and Crates for 1 hour.",
                "vault_expand" => "Instantly expands your Bank storage capacity by +10,000 Coins.",
                "crate_vexora" => "Open in /inventory for random rewards up to 2,500 Coins & Boosters!",
                "badge_cyber" => "Exclusive neon purple badge displayed on your /profile.",
                "badge_apex" => "Prestigious crown for masters of the Vexora arena.",
                _ => self.description,
            },
        }
    }
}

pub fn find_shop_item(id: &str) -> Option<&'static ShopItem> {
    SHOP_ITEMS.iter().find(|item| item.id == id)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EconomyReceipt {
    pub title: String,
    pub description: String,
    pub amount_delta: i64,
    pub new_wallet: i64,
    pub new_bank: i64,
}
