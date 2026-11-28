-- VEXORA Gaming Ecosystem — PostgreSQL Production Schema (Nusa Studios)
-- Use with docker-compose.yml or managed PostgreSQL 15+/16+.

CREATE TABLE IF NOT EXISTS players (
    user_id TEXT PRIMARY KEY,
    username TEXT NOT NULL,
    display_name TEXT NOT NULL,
    avatar_url TEXT,
    wallet BIGINT NOT NULL DEFAULT 500,
    bank BIGINT NOT NULL DEFAULT 0,
    bank_capacity BIGINT NOT NULL DEFAULT 10000,
    xp BIGINT NOT NULL DEFAULT 0,
    level BIGINT NOT NULL DEFAULT 1,
    total_xp BIGINT NOT NULL DEFAULT 0,
    total_wins BIGINT NOT NULL DEFAULT 0,
    total_losses BIGINT NOT NULL DEFAULT 0,
    total_draws BIGINT NOT NULL DEFAULT 0,
    games_played BIGINT NOT NULL DEFAULT 0,
    win_streak BIGINT NOT NULL DEFAULT 0,
    best_win_streak BIGINT NOT NULL DEFAULT 0,
    daily_streak BIGINT NOT NULL DEFAULT 0,
    total_earned BIGINT NOT NULL DEFAULT 500,
    total_wagered BIGINT NOT NULL DEFAULT 0,
    equipped_rod TEXT,
    equipped_pickaxe TEXT,
    equipped_badge TEXT,
    xp_boost_until BIGINT NOT NULL DEFAULT 0,
    luck_boost_until BIGINT NOT NULL DEFAULT 0,
    prestige_level BIGINT NOT NULL DEFAULT 0,
    prestige_badge TEXT,
    prestige_bonus_pct BIGINT NOT NULL DEFAULT 0,
    active_title TEXT,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS game_stats (
    user_id TEXT NOT NULL REFERENCES players(user_id) ON DELETE CASCADE,
    game_id TEXT NOT NULL,
    played BIGINT NOT NULL DEFAULT 0,
    wins BIGINT NOT NULL DEFAULT 0,
    losses BIGINT NOT NULL DEFAULT 0,
    draws BIGINT NOT NULL DEFAULT 0,
    best_score BIGINT NOT NULL DEFAULT 0,
    coins_won BIGINT NOT NULL DEFAULT 0,
    xp_earned BIGINT NOT NULL DEFAULT 0,
    current_streak BIGINT NOT NULL DEFAULT 0,
    best_streak BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY (user_id, game_id)
);

CREATE TABLE IF NOT EXISTS inventory (
    user_id TEXT NOT NULL REFERENCES players(user_id) ON DELETE CASCADE,
    item_id TEXT NOT NULL,
    quantity BIGINT NOT NULL DEFAULT 0,
    acquired_at BIGINT NOT NULL,
    PRIMARY KEY (user_id, item_id)
);

CREATE TABLE IF NOT EXISTS player_achievements (
    user_id TEXT NOT NULL REFERENCES players(user_id) ON DELETE CASCADE,
    achievement_id TEXT NOT NULL,
    unlocked_at BIGINT NOT NULL,
    claimed BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY (user_id, achievement_id)
);

CREATE TABLE IF NOT EXISTS cooldowns (
    user_id TEXT NOT NULL REFERENCES players(user_id) ON DELETE CASCADE,
    action_key TEXT NOT NULL,
    expires_at BIGINT NOT NULL,
    last_used_at BIGINT NOT NULL,
    PRIMARY KEY (user_id, action_key)
);

CREATE TABLE IF NOT EXISTS economy_transactions (
    id BIGSERIAL PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES players(user_id) ON DELETE CASCADE,
    tx_type TEXT NOT NULL,
    amount BIGINT NOT NULL,
    metadata TEXT,
    created_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS match_history (
    id BIGSERIAL PRIMARY KEY,
    game_id TEXT NOT NULL,
    mode TEXT NOT NULL,
    winner_id TEXT,
    players_json TEXT NOT NULL,
    wager BIGINT NOT NULL DEFAULT 0,
    created_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS user_settings (
    user_id TEXT PRIMARY KEY REFERENCES players(user_id) ON DELETE CASCADE,
    bio TEXT NOT NULL DEFAULT 'Play • Earn • Level Up • Have Fun!',
    theme_accent TEXT NOT NULL DEFAULT 'purple',
    notifications_enabled BIGINT NOT NULL DEFAULT 1,
    trade_enabled BIGINT NOT NULL DEFAULT 1,
    showcase_card_id TEXT,
    updated_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS rpg_characters (
    user_id TEXT PRIMARY KEY REFERENCES players(user_id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    class_id TEXT NOT NULL,
    level BIGINT NOT NULL DEFAULT 1,
    exp BIGINT NOT NULL DEFAULT 0,
    hp BIGINT NOT NULL,
    max_hp BIGINT NOT NULL,
    mp BIGINT NOT NULL,
    max_mp BIGINT NOT NULL,
    strength BIGINT NOT NULL,
    defense BIGINT NOT NULL,
    agility BIGINT NOT NULL,
    intelligence BIGINT NOT NULL,
    skill_points BIGINT NOT NULL DEFAULT 0,
    current_zone TEXT NOT NULL DEFAULT 'world',
    adventures_done BIGINT NOT NULL DEFAULT 0,
    dungeons_cleared BIGINT NOT NULL DEFAULT 0,
    bosses_defeated BIGINT NOT NULL DEFAULT 0,
    last_daily_adv BIGINT NOT NULL DEFAULT 0,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS rpg_equipment (
    id BIGSERIAL PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES players(user_id) ON DELETE CASCADE,
    item_key TEXT NOT NULL,
    name TEXT NOT NULL,
    slot TEXT NOT NULL,
    rarity TEXT NOT NULL,
    power BIGINT NOT NULL DEFAULT 0,
    bonus_hp BIGINT NOT NULL DEFAULT 0,
    bonus_str BIGINT NOT NULL DEFAULT 0,
    bonus_def BIGINT NOT NULL DEFAULT 0,
    bonus_agi BIGINT NOT NULL DEFAULT 0,
    bonus_int BIGINT NOT NULL DEFAULT 0,
    upgrade_level BIGINT NOT NULL DEFAULT 0,
    equipped BIGINT NOT NULL DEFAULT 0,
    listed_market BIGINT NOT NULL DEFAULT 0,
    acquired_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS rpg_inventory (
    user_id TEXT NOT NULL REFERENCES players(user_id) ON DELETE CASCADE,
    item_key TEXT NOT NULL,
    quantity BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY (user_id, item_key)
);

CREATE TABLE IF NOT EXISTS rpg_battles (
    id BIGSERIAL PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES players(user_id) ON DELETE CASCADE,
    zone TEXT NOT NULL,
    enemy_name TEXT NOT NULL,
    is_boss BIGINT NOT NULL DEFAULT 0,
    outcome TEXT NOT NULL,
    damage_dealt BIGINT NOT NULL DEFAULT 0,
    exp_gained BIGINT NOT NULL DEFAULT 0,
    coins_gained BIGINT NOT NULL DEFAULT 0,
    loot_dropped TEXT,
    created_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS rpg_quests (
    user_id TEXT NOT NULL REFERENCES players(user_id) ON DELETE CASCADE,
    quest_key TEXT NOT NULL,
    progress BIGINT NOT NULL DEFAULT 0,
    target BIGINT NOT NULL DEFAULT 1,
    completed BIGINT NOT NULL DEFAULT 0,
    claimed BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY (user_id, quest_key)
);

CREATE TABLE IF NOT EXISTS user_pets (
    id BIGSERIAL PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES players(user_id) ON DELETE CASCADE,
    species_id TEXT NOT NULL,
    nickname TEXT NOT NULL,
    rarity TEXT NOT NULL,
    level BIGINT NOT NULL DEFAULT 1,
    exp BIGINT NOT NULL DEFAULT 0,
    hp BIGINT NOT NULL,
    max_hp BIGINT NOT NULL,
    attack BIGINT NOT NULL,
    defense BIGINT NOT NULL,
    speed BIGINT NOT NULL,
    skill_name TEXT NOT NULL,
    evolution_stage BIGINT NOT NULL DEFAULT 1,
    hunger BIGINT NOT NULL DEFAULT 100,
    happiness BIGINT NOT NULL DEFAULT 100,
    is_active BIGINT NOT NULL DEFAULT 0,
    listed_market BIGINT NOT NULL DEFAULT 0,
    acquired_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS pet_battles (
    id BIGSERIAL PRIMARY KEY,
    attacker_id TEXT NOT NULL REFERENCES players(user_id) ON DELETE CASCADE,
    defender_id TEXT,
    attacker_pet_id BIGINT NOT NULL,
    defender_pet_id BIGINT,
    mode TEXT NOT NULL,
    winner_user_id TEXT,
    exp_gained BIGINT NOT NULL DEFAULT 0,
    coins_gained BIGINT NOT NULL DEFAULT 0,
    created_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS user_cards (
    id BIGSERIAL PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES players(user_id) ON DELETE CASCADE,
    card_id TEXT NOT NULL,
    series TEXT NOT NULL,
    name TEXT NOT NULL,
    rarity TEXT NOT NULL,
    attack BIGINT NOT NULL,
    defense BIGINT NOT NULL,
    ability TEXT NOT NULL,
    level BIGINT NOT NULL DEFAULT 1,
    copies BIGINT NOT NULL DEFAULT 1,
    listed_market BIGINT NOT NULL DEFAULT 0,
    acquired_at BIGINT NOT NULL,
    UNIQUE(user_id, card_id)
);

CREATE TABLE IF NOT EXISTS gacha_pity (
    user_id TEXT NOT NULL REFERENCES players(user_id) ON DELETE CASCADE,
    banner_id TEXT NOT NULL,
    pity_count BIGINT NOT NULL DEFAULT 0,
    total_pulls BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY (user_id, banner_id)
);

CREATE TABLE IF NOT EXISTS gacha_history (
    id BIGSERIAL PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES players(user_id) ON DELETE CASCADE,
    banner_id TEXT NOT NULL,
    card_id TEXT NOT NULL,
    rarity TEXT NOT NULL,
    was_pity BIGINT NOT NULL DEFAULT 0,
    cost BIGINT NOT NULL DEFAULT 0,
    created_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS guilds (
    id BIGSERIAL PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    tag TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT 'Komunitas Gamer VEXORA',
    owner_id TEXT NOT NULL REFERENCES players(user_id),
    level BIGINT NOT NULL DEFAULT 1,
    exp BIGINT NOT NULL DEFAULT 0,
    treasury BIGINT NOT NULL DEFAULT 0,
    max_members BIGINT NOT NULL DEFAULT 25,
    war_wins BIGINT NOT NULL DEFAULT 0,
    war_losses BIGINT NOT NULL DEFAULT 0,
    war_score BIGINT NOT NULL DEFAULT 1000,
    announcement TEXT,
    created_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS guild_members (
    guild_id BIGINT NOT NULL REFERENCES guilds(id) ON DELETE CASCADE,
    user_id TEXT NOT NULL UNIQUE REFERENCES players(user_id) ON DELETE CASCADE,
    role TEXT NOT NULL DEFAULT 'member',
    contribution BIGINT NOT NULL DEFAULT 0,
    joined_at BIGINT NOT NULL,
    PRIMARY KEY (guild_id, user_id)
);

CREATE TABLE IF NOT EXISTS guild_wars (
    id BIGSERIAL PRIMARY KEY,
    challenger_guild_id BIGINT NOT NULL REFERENCES guilds(id) ON DELETE CASCADE,
    defender_guild_id BIGINT NOT NULL REFERENCES guilds(id) ON DELETE CASCADE,
    status TEXT NOT NULL DEFAULT 'pending',
    challenger_score BIGINT NOT NULL DEFAULT 0,
    defender_score BIGINT NOT NULL DEFAULT 0,
    wager BIGINT NOT NULL DEFAULT 0,
    winner_guild_id BIGINT,
    started_at BIGINT,
    ends_at BIGINT,
    created_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS guild_transactions (
    id BIGSERIAL PRIMARY KEY,
    guild_id BIGINT NOT NULL REFERENCES guilds(id) ON DELETE CASCADE,
    user_id TEXT NOT NULL,
    tx_type TEXT NOT NULL,
    amount BIGINT NOT NULL,
    note TEXT,
    created_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS tournaments (
    id BIGSERIAL PRIMARY KEY,
    name TEXT NOT NULL,
    game_id TEXT NOT NULL,
    format TEXT NOT NULL DEFAULT 'single_elim',
    max_players BIGINT NOT NULL DEFAULT 8,
    entry_fee BIGINT NOT NULL DEFAULT 0,
    reward_pool BIGINT NOT NULL DEFAULT 1000,
    rules TEXT NOT NULL DEFAULT 'Standard Fair Play Rules',
    status TEXT NOT NULL DEFAULT 'registration',
    creator_id TEXT NOT NULL,
    winner_id TEXT,
    starts_at BIGINT NOT NULL,
    created_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS tournament_players (
    tournament_id BIGINT NOT NULL REFERENCES tournaments(id) ON DELETE CASCADE,
    user_id TEXT NOT NULL REFERENCES players(user_id) ON DELETE CASCADE,
    seed BIGINT NOT NULL DEFAULT 0,
    eliminated BIGINT NOT NULL DEFAULT 0,
    wins BIGINT NOT NULL DEFAULT 0,
    losses BIGINT NOT NULL DEFAULT 0,
    points BIGINT NOT NULL DEFAULT 0,
    joined_at BIGINT NOT NULL,
    PRIMARY KEY (tournament_id, user_id)
);

CREATE TABLE IF NOT EXISTS tournament_matches (
    id BIGSERIAL PRIMARY KEY,
    tournament_id BIGINT NOT NULL REFERENCES tournaments(id) ON DELETE CASCADE,
    round_num BIGINT NOT NULL,
    match_num BIGINT NOT NULL,
    bracket_side TEXT NOT NULL DEFAULT 'winners',
    player1_id TEXT,
    player2_id TEXT,
    winner_id TEXT,
    score_text TEXT,
    status TEXT NOT NULL DEFAULT 'pending',
    scheduled_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS tournament_rewards (
    id BIGSERIAL PRIMARY KEY,
    tournament_id BIGINT NOT NULL REFERENCES tournaments(id) ON DELETE CASCADE,
    user_id TEXT NOT NULL,
    placement BIGINT NOT NULL,
    coins BIGINT NOT NULL,
    xp BIGINT NOT NULL,
    awarded_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS marketplace_listings (
    id BIGSERIAL PRIMARY KEY,
    seller_id TEXT NOT NULL REFERENCES players(user_id) ON DELETE CASCADE,
    item_category TEXT NOT NULL,
    ref_id BIGINT,
    item_key TEXT NOT NULL,
    title TEXT NOT NULL,
    rarity TEXT NOT NULL,
    quantity BIGINT NOT NULL DEFAULT 1,
    price BIGINT NOT NULL,
    tax_bps BIGINT NOT NULL DEFAULT 500,
    status TEXT NOT NULL DEFAULT 'active',
    buyer_id TEXT,
    expires_at BIGINT NOT NULL,
    created_at BIGINT NOT NULL,
    sold_at BIGINT
);

CREATE TABLE IF NOT EXISTS marketplace_transactions (
    id BIGSERIAL PRIMARY KEY,
    listing_id BIGINT NOT NULL REFERENCES marketplace_listings(id) ON DELETE CASCADE,
    seller_id TEXT NOT NULL,
    buyer_id TEXT NOT NULL,
    item_key TEXT NOT NULL,
    item_category TEXT NOT NULL,
    price BIGINT NOT NULL,
    tax_paid BIGINT NOT NULL,
    created_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS user_quests (
    id BIGSERIAL PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES players(user_id) ON DELETE CASCADE,
    quest_id TEXT NOT NULL,
    cadence TEXT NOT NULL,
    period_key TEXT NOT NULL,
    progress BIGINT NOT NULL DEFAULT 0,
    target BIGINT NOT NULL,
    completed BIGINT NOT NULL DEFAULT 0,
    claimed BIGINT NOT NULL DEFAULT 0,
    rerolled BIGINT NOT NULL DEFAULT 0,
    updated_at BIGINT NOT NULL,
    UNIQUE(user_id, quest_id, period_key)
);

CREATE TABLE IF NOT EXISTS battle_pass_seasons (
    season_id BIGINT PRIMARY KEY,
    name TEXT NOT NULL,
    starts_at BIGINT NOT NULL,
    ends_at BIGINT NOT NULL,
    active BIGINT NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS user_battle_pass (
    user_id TEXT NOT NULL REFERENCES players(user_id) ON DELETE CASCADE,
    season_id BIGINT NOT NULL,
    level BIGINT NOT NULL DEFAULT 1,
    exp BIGINT NOT NULL DEFAULT 0,
    is_premium BIGINT NOT NULL DEFAULT 0,
    claimed_free_tiers TEXT NOT NULL DEFAULT '[]',
    claimed_premium_tiers TEXT NOT NULL DEFAULT '[]',
    updated_at BIGINT NOT NULL,
    PRIMARY KEY (user_id, season_id)
);

CREATE TABLE IF NOT EXISTS seasonal_events (
    id BIGSERIAL PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    theme TEXT NOT NULL,
    description TEXT NOT NULL,
    currency_name TEXT NOT NULL,
    boss_name TEXT NOT NULL,
    boss_hp BIGINT NOT NULL,
    boss_max_hp BIGINT NOT NULL,
    starts_at BIGINT NOT NULL,
    ends_at BIGINT NOT NULL,
    active BIGINT NOT NULL DEFAULT 1,
    created_by TEXT NOT NULL DEFAULT 'SYSTEM'
);

CREATE TABLE IF NOT EXISTS event_participants (
    event_id BIGINT NOT NULL REFERENCES seasonal_events(id) ON DELETE CASCADE,
    user_id TEXT NOT NULL REFERENCES players(user_id) ON DELETE CASCADE,
    event_currency BIGINT NOT NULL DEFAULT 0,
    event_points BIGINT NOT NULL DEFAULT 0,
    boss_damage BIGINT NOT NULL DEFAULT 0,
    missions_done BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY (event_id, user_id)
);

CREATE TABLE IF NOT EXISTS event_shop_purchases (
    id BIGSERIAL PRIMARY KEY,
    event_id BIGINT NOT NULL REFERENCES seasonal_events(id) ON DELETE CASCADE,
    user_id TEXT NOT NULL,
    item_key TEXT NOT NULL,
    cost BIGINT NOT NULL,
    purchased_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS prestige_history (
    id BIGSERIAL PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES players(user_id) ON DELETE CASCADE,
    prestige_level BIGINT NOT NULL,
    from_level BIGINT NOT NULL,
    bonus_coins BIGINT NOT NULL,
    title_unlocked TEXT NOT NULL,
    created_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS oauth_accounts (
    user_id TEXT PRIMARY KEY,
    username TEXT NOT NULL,
    display_name TEXT NOT NULL,
    avatar_url TEXT,
    guilds_json TEXT NOT NULL DEFAULT '[]',
    expires_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS server_settings (
    guild_id TEXT PRIMARY KEY,
    guild_name TEXT NOT NULL,
    welcome_enabled BIGINT NOT NULL DEFAULT 1,
    welcome_channel_id TEXT,
    level_up_notify BIGINT NOT NULL DEFAULT 1,
    xp_multiplier DOUBLE PRECISION NOT NULL DEFAULT 1.0,
    economy_multiplier DOUBLE PRECISION NOT NULL DEFAULT 1.0,
    market_tax_bps BIGINT NOT NULL DEFAULT 500,
    disabled_commands_json TEXT NOT NULL DEFAULT '[]',
    admin_role_ids_json TEXT NOT NULL DEFAULT '[]',
    updated_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_logs (
    id BIGSERIAL PRIMARY KEY,
    actor_id TEXT NOT NULL,
    scope TEXT NOT NULL,
    action TEXT NOT NULL,
    details TEXT,
    created_at BIGINT NOT NULL
);
