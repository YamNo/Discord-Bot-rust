-- VEXORA Gaming Ecosystem — Phase 2 Unified Schema Migration (Nusa Studios)
-- Extends existing vexora_bot.db cleanly without breaking existing player/game tables.

PRAGMA foreign_keys = ON;

-- Add Prestige & Title columns to existing players table
ALTER TABLE players ADD COLUMN prestige_level INTEGER NOT NULL DEFAULT 0;
ALTER TABLE players ADD COLUMN prestige_badge TEXT;
ALTER TABLE players ADD COLUMN prestige_bonus_pct INTEGER NOT NULL DEFAULT 0;
ALTER TABLE players ADD COLUMN active_title TEXT;

-- User Preferences / Settings
CREATE TABLE IF NOT EXISTS user_settings (
    user_id TEXT PRIMARY KEY,
    bio TEXT NOT NULL DEFAULT 'Play • Earn • Level Up • Have Fun!',
    theme_accent TEXT NOT NULL DEFAULT 'purple',
    notifications_enabled INTEGER NOT NULL DEFAULT 1,
    trade_enabled INTEGER NOT NULL DEFAULT 1,
    showcase_card_id TEXT,
    updated_at INTEGER NOT NULL,
    FOREIGN KEY (user_id) REFERENCES players(user_id) ON DELETE CASCADE
);

-- ============================================================================
-- RPG ADVENTURE SYSTEM
-- ============================================================================

CREATE TABLE IF NOT EXISTS rpg_characters (
    user_id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    class_id TEXT NOT NULL,
    level INTEGER NOT NULL DEFAULT 1,
    exp INTEGER NOT NULL DEFAULT 0,
    hp INTEGER NOT NULL,
    max_hp INTEGER NOT NULL,
    mp INTEGER NOT NULL,
    max_mp INTEGER NOT NULL,
    strength INTEGER NOT NULL,
    defense INTEGER NOT NULL,
    agility INTEGER NOT NULL,
    intelligence INTEGER NOT NULL,
    skill_points INTEGER NOT NULL DEFAULT 0,
    current_zone TEXT NOT NULL DEFAULT 'world',
    adventures_done INTEGER NOT NULL DEFAULT 0,
    dungeons_cleared INTEGER NOT NULL DEFAULT 0,
    bosses_defeated INTEGER NOT NULL DEFAULT 0,
    last_daily_adv INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    FOREIGN KEY (user_id) REFERENCES players(user_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS rpg_equipment (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id TEXT NOT NULL,
    item_key TEXT NOT NULL,
    name TEXT NOT NULL,
    slot TEXT NOT NULL,
    rarity TEXT NOT NULL,
    power INTEGER NOT NULL DEFAULT 0,
    bonus_hp INTEGER NOT NULL DEFAULT 0,
    bonus_str INTEGER NOT NULL DEFAULT 0,
    bonus_def INTEGER NOT NULL DEFAULT 0,
    bonus_agi INTEGER NOT NULL DEFAULT 0,
    bonus_int INTEGER NOT NULL DEFAULT 0,
    upgrade_level INTEGER NOT NULL DEFAULT 0,
    equipped INTEGER NOT NULL DEFAULT 0,
    listed_market INTEGER NOT NULL DEFAULT 0,
    acquired_at INTEGER NOT NULL,
    FOREIGN KEY (user_id) REFERENCES players(user_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_rpg_equip_user ON rpg_equipment(user_id, equipped);

CREATE TABLE IF NOT EXISTS rpg_inventory (
    user_id TEXT NOT NULL,
    item_key TEXT NOT NULL,
    quantity INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (user_id, item_key),
    FOREIGN KEY (user_id) REFERENCES players(user_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS rpg_battles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id TEXT NOT NULL,
    zone TEXT NOT NULL,
    enemy_name TEXT NOT NULL,
    is_boss INTEGER NOT NULL DEFAULT 0,
    outcome TEXT NOT NULL,
    damage_dealt INTEGER NOT NULL DEFAULT 0,
    exp_gained INTEGER NOT NULL DEFAULT 0,
    coins_gained INTEGER NOT NULL DEFAULT 0,
    loot_dropped TEXT,
    created_at INTEGER NOT NULL,
    FOREIGN KEY (user_id) REFERENCES players(user_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS rpg_quests (
    user_id TEXT NOT NULL,
    quest_key TEXT NOT NULL,
    progress INTEGER NOT NULL DEFAULT 0,
    target INTEGER NOT NULL DEFAULT 1,
    completed INTEGER NOT NULL DEFAULT 0,
    claimed INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (user_id, quest_key),
    FOREIGN KEY (user_id) REFERENCES players(user_id) ON DELETE CASCADE
);

-- ============================================================================
-- VIRTUAL PET SYSTEM
-- ============================================================================

CREATE TABLE IF NOT EXISTS user_pets (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id TEXT NOT NULL,
    species_id TEXT NOT NULL,
    nickname TEXT NOT NULL,
    rarity TEXT NOT NULL,
    level INTEGER NOT NULL DEFAULT 1,
    exp INTEGER NOT NULL DEFAULT 0,
    hp INTEGER NOT NULL,
    max_hp INTEGER NOT NULL,
    attack INTEGER NOT NULL,
    defense INTEGER NOT NULL,
    speed INTEGER NOT NULL,
    skill_name TEXT NOT NULL,
    evolution_stage INTEGER NOT NULL DEFAULT 1,
    hunger INTEGER NOT NULL DEFAULT 100,
    happiness INTEGER NOT NULL DEFAULT 100,
    is_active INTEGER NOT NULL DEFAULT 0,
    listed_market INTEGER NOT NULL DEFAULT 0,
    acquired_at INTEGER NOT NULL,
    FOREIGN KEY (user_id) REFERENCES players(user_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_user_pets_owner ON user_pets(user_id, is_active);

CREATE TABLE IF NOT EXISTS pet_battles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    attacker_id TEXT NOT NULL,
    defender_id TEXT,
    attacker_pet_id INTEGER NOT NULL,
    defender_pet_id INTEGER,
    mode TEXT NOT NULL,
    winner_user_id TEXT,
    exp_gained INTEGER NOT NULL DEFAULT 0,
    coins_gained INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    FOREIGN KEY (attacker_id) REFERENCES players(user_id) ON DELETE CASCADE
);

-- ============================================================================
-- CHARACTER CARDS & GACHA SYSTEM
-- ============================================================================

CREATE TABLE IF NOT EXISTS user_cards (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id TEXT NOT NULL,
    card_id TEXT NOT NULL,
    series TEXT NOT NULL,
    name TEXT NOT NULL,
    rarity TEXT NOT NULL,
    attack INTEGER NOT NULL,
    defense INTEGER NOT NULL,
    ability TEXT NOT NULL,
    level INTEGER NOT NULL DEFAULT 1,
    copies INTEGER NOT NULL DEFAULT 1,
    listed_market INTEGER NOT NULL DEFAULT 0,
    acquired_at INTEGER NOT NULL,
    UNIQUE(user_id, card_id),
    FOREIGN KEY (user_id) REFERENCES players(user_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_user_cards_owner ON user_cards(user_id, rarity);

CREATE TABLE IF NOT EXISTS gacha_pity (
    user_id TEXT NOT NULL,
    banner_id TEXT NOT NULL,
    pity_count INTEGER NOT NULL DEFAULT 0,
    total_pulls INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (user_id, banner_id),
    FOREIGN KEY (user_id) REFERENCES players(user_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS gacha_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id TEXT NOT NULL,
    banner_id TEXT NOT NULL,
    card_id TEXT NOT NULL,
    rarity TEXT NOT NULL,
    was_pity INTEGER NOT NULL DEFAULT 0,
    cost INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    FOREIGN KEY (user_id) REFERENCES players(user_id) ON DELETE CASCADE
);

-- ============================================================================
-- GUILDS & GUILD WAR SYSTEM
-- ============================================================================

CREATE TABLE IF NOT EXISTS guilds (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    tag TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT 'Komunitas Gamer VEXORA',
    owner_id TEXT NOT NULL,
    level INTEGER NOT NULL DEFAULT 1,
    exp INTEGER NOT NULL DEFAULT 0,
    treasury INTEGER NOT NULL DEFAULT 0,
    max_members INTEGER NOT NULL DEFAULT 25,
    war_wins INTEGER NOT NULL DEFAULT 0,
    war_losses INTEGER NOT NULL DEFAULT 0,
    war_score INTEGER NOT NULL DEFAULT 1000,
    announcement TEXT,
    created_at INTEGER NOT NULL,
    FOREIGN KEY (owner_id) REFERENCES players(user_id)
);

CREATE TABLE IF NOT EXISTS guild_members (
    guild_id INTEGER NOT NULL,
    user_id TEXT NOT NULL UNIQUE,
    role TEXT NOT NULL DEFAULT 'member',
    contribution INTEGER NOT NULL DEFAULT 0,
    joined_at INTEGER NOT NULL,
    PRIMARY KEY (guild_id, user_id),
    FOREIGN KEY (guild_id) REFERENCES guilds(id) ON DELETE CASCADE,
    FOREIGN KEY (user_id) REFERENCES players(user_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS guild_wars (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    challenger_guild_id INTEGER NOT NULL,
    defender_guild_id INTEGER NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending',
    challenger_score INTEGER NOT NULL DEFAULT 0,
    defender_score INTEGER NOT NULL DEFAULT 0,
    wager INTEGER NOT NULL DEFAULT 0,
    winner_guild_id INTEGER,
    started_at INTEGER,
    ends_at INTEGER,
    created_at INTEGER NOT NULL,
    FOREIGN KEY (challenger_guild_id) REFERENCES guilds(id) ON DELETE CASCADE,
    FOREIGN KEY (defender_guild_id) REFERENCES guilds(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS guild_transactions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    guild_id INTEGER NOT NULL,
    user_id TEXT NOT NULL,
    tx_type TEXT NOT NULL,
    amount INTEGER NOT NULL,
    note TEXT,
    created_at INTEGER NOT NULL,
    FOREIGN KEY (guild_id) REFERENCES guilds(id) ON DELETE CASCADE
);

-- ============================================================================
-- COMPETITIVE TOURNAMENTS
-- ============================================================================

CREATE TABLE IF NOT EXISTS tournaments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    game_id TEXT NOT NULL,
    format TEXT NOT NULL DEFAULT 'single_elim',
    max_players INTEGER NOT NULL DEFAULT 8,
    entry_fee INTEGER NOT NULL DEFAULT 0,
    reward_pool INTEGER NOT NULL DEFAULT 1000,
    rules TEXT NOT NULL DEFAULT 'Standard Fair Play Rules',
    status TEXT NOT NULL DEFAULT 'registration',
    creator_id TEXT NOT NULL,
    winner_id TEXT,
    starts_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS tournament_players (
    tournament_id INTEGER NOT NULL,
    user_id TEXT NOT NULL,
    seed INTEGER NOT NULL DEFAULT 0,
    eliminated INTEGER NOT NULL DEFAULT 0,
    wins INTEGER NOT NULL DEFAULT 0,
    losses INTEGER NOT NULL DEFAULT 0,
    points INTEGER NOT NULL DEFAULT 0,
    joined_at INTEGER NOT NULL,
    PRIMARY KEY (tournament_id, user_id),
    FOREIGN KEY (tournament_id) REFERENCES tournaments(id) ON DELETE CASCADE,
    FOREIGN KEY (user_id) REFERENCES players(user_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS tournament_matches (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tournament_id INTEGER NOT NULL,
    round_num INTEGER NOT NULL,
    match_num INTEGER NOT NULL,
    bracket_side TEXT NOT NULL DEFAULT 'winners',
    player1_id TEXT,
    player2_id TEXT,
    winner_id TEXT,
    score_text TEXT,
    status TEXT NOT NULL DEFAULT 'pending',
    scheduled_at INTEGER NOT NULL,
    FOREIGN KEY (tournament_id) REFERENCES tournaments(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS tournament_rewards (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tournament_id INTEGER NOT NULL,
    user_id TEXT NOT NULL,
    placement INTEGER NOT NULL,
    coins INTEGER NOT NULL,
    xp INTEGER NOT NULL,
    awarded_at INTEGER NOT NULL,
    FOREIGN KEY (tournament_id) REFERENCES tournaments(id) ON DELETE CASCADE
);

-- ============================================================================
-- MARKETPLACE
-- ============================================================================

CREATE TABLE IF NOT EXISTS marketplace_listings (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    seller_id TEXT NOT NULL,
    item_category TEXT NOT NULL,
    ref_id INTEGER,
    item_key TEXT NOT NULL,
    title TEXT NOT NULL,
    rarity TEXT NOT NULL,
    quantity INTEGER NOT NULL DEFAULT 1,
    price INTEGER NOT NULL,
    tax_bps INTEGER NOT NULL DEFAULT 500,
    status TEXT NOT NULL DEFAULT 'active',
    buyer_id TEXT,
    expires_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    sold_at INTEGER,
    FOREIGN KEY (seller_id) REFERENCES players(user_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_market_active ON marketplace_listings(status, item_category, price);

CREATE TABLE IF NOT EXISTS marketplace_transactions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    listing_id INTEGER NOT NULL,
    seller_id TEXT NOT NULL,
    buyer_id TEXT NOT NULL,
    item_key TEXT NOT NULL,
    item_category TEXT NOT NULL,
    price INTEGER NOT NULL,
    tax_paid INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    FOREIGN KEY (listing_id) REFERENCES marketplace_listings(id) ON DELETE CASCADE
);

-- ============================================================================
-- QUESTS, BATTLE PASS, SEASONAL EVENTS & PRESTIGE
-- ============================================================================

CREATE TABLE IF NOT EXISTS user_quests (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id TEXT NOT NULL,
    quest_id TEXT NOT NULL,
    cadence TEXT NOT NULL,
    period_key TEXT NOT NULL,
    progress INTEGER NOT NULL DEFAULT 0,
    target INTEGER NOT NULL,
    completed INTEGER NOT NULL DEFAULT 0,
    claimed INTEGER NOT NULL DEFAULT 0,
    rerolled INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL,
    UNIQUE(user_id, quest_id, period_key),
    FOREIGN KEY (user_id) REFERENCES players(user_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS battle_pass_seasons (
    season_id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    starts_at INTEGER NOT NULL,
    ends_at INTEGER NOT NULL,
    active INTEGER NOT NULL DEFAULT 1
);

INSERT OR IGNORE INTO battle_pass_seasons (season_id, name, starts_at, ends_at, active)
VALUES (1, 'Season 1: Neon Awakening', strftime('%s','now'), strftime('%s','now') + 5184000, 1);

CREATE TABLE IF NOT EXISTS user_battle_pass (
    user_id TEXT NOT NULL,
    season_id INTEGER NOT NULL,
    level INTEGER NOT NULL DEFAULT 1,
    exp INTEGER NOT NULL DEFAULT 0,
    is_premium INTEGER NOT NULL DEFAULT 0,
    claimed_free_tiers TEXT NOT NULL DEFAULT '[]',
    claimed_premium_tiers TEXT NOT NULL DEFAULT '[]',
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (user_id, season_id),
    FOREIGN KEY (user_id) REFERENCES players(user_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS seasonal_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    slug TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    theme TEXT NOT NULL,
    description TEXT NOT NULL,
    currency_name TEXT NOT NULL,
    boss_name TEXT NOT NULL,
    boss_hp INTEGER NOT NULL,
    boss_max_hp INTEGER NOT NULL,
    starts_at INTEGER NOT NULL,
    ends_at INTEGER NOT NULL,
    active INTEGER NOT NULL DEFAULT 1,
    created_by TEXT NOT NULL DEFAULT 'SYSTEM'
);

INSERT OR IGNORE INTO seasonal_events (
    slug, name, theme, description, currency_name, boss_name, boss_hp, boss_max_hp, starts_at, ends_at, active, created_by
) VALUES (
    'neon_anniversary',
    'VEXORA Neon Anniversary Gala',
    'Anniversary Event',
    'Rayakan peluncuran VEXORA Gaming Ecosystem bersama Nusa Studios! Kumpulkan Neon Tokens dari mini-games, RPG, dan raid Event Boss.',
    'Neon Tokens',
    'Chronos Overlord',
    50000,
    50000,
    strftime('%s','now') - 3600,
    strftime('%s','now') + 2592000,
    1,
    'SYSTEM'
);

CREATE TABLE IF NOT EXISTS event_participants (
    event_id INTEGER NOT NULL,
    user_id TEXT NOT NULL,
    event_currency INTEGER NOT NULL DEFAULT 0,
    event_points INTEGER NOT NULL DEFAULT 0,
    boss_damage INTEGER NOT NULL DEFAULT 0,
    missions_done INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (event_id, user_id),
    FOREIGN KEY (event_id) REFERENCES seasonal_events(id) ON DELETE CASCADE,
    FOREIGN KEY (user_id) REFERENCES players(user_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS event_shop_purchases (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    event_id INTEGER NOT NULL,
    user_id TEXT NOT NULL,
    item_key TEXT NOT NULL,
    cost INTEGER NOT NULL,
    purchased_at INTEGER NOT NULL,
    FOREIGN KEY (event_id) REFERENCES seasonal_events(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS prestige_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id TEXT NOT NULL,
    prestige_level INTEGER NOT NULL,
    from_level INTEGER NOT NULL,
    bonus_coins INTEGER NOT NULL,
    title_unlocked TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    FOREIGN KEY (user_id) REFERENCES players(user_id) ON DELETE CASCADE
);

-- ============================================================================
-- WEBSITE DASHBOARD, DISCORD OAUTH2, SERVER MANAGEMENT & AUDIT LOGS
-- ============================================================================

CREATE TABLE IF NOT EXISTS oauth_accounts (
    user_id TEXT PRIMARY KEY,
    username TEXT NOT NULL,
    display_name TEXT NOT NULL,
    avatar_url TEXT,
    guilds_json TEXT NOT NULL DEFAULT '[]',
    expires_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS server_settings (
    guild_id TEXT PRIMARY KEY,
    guild_name TEXT NOT NULL,
    welcome_enabled INTEGER NOT NULL DEFAULT 1,
    welcome_channel_id TEXT,
    level_up_notify INTEGER NOT NULL DEFAULT 1,
    xp_multiplier REAL NOT NULL DEFAULT 1.0,
    economy_multiplier REAL NOT NULL DEFAULT 1.0,
    market_tax_bps INTEGER NOT NULL DEFAULT 500,
    disabled_commands_json TEXT NOT NULL DEFAULT '[]',
    admin_role_ids_json TEXT NOT NULL DEFAULT '[]',
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    actor_id TEXT NOT NULL,
    scope TEXT NOT NULL,
    action TEXT NOT NULL,
    details TEXT,
    created_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_audit_logs_created ON audit_logs(created_at DESC);
