-- VEXORA Phase 3 — Card PvP Duels, Tournament Result Confirmation & Opt-in Reminders

PRAGMA foreign_keys = ON;

-- ============================================================================
-- CARD PVP DUELS
-- ============================================================================

CREATE TABLE IF NOT EXISTS card_duels (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    challenger_id TEXT NOT NULL,
    opponent_id TEXT NOT NULL,
    challenger_card_id TEXT NOT NULL,
    opponent_card_id TEXT,
    status TEXT NOT NULL DEFAULT 'pending',
    winner_id TEXT,
    challenger_power INTEGER,
    opponent_power INTEGER,
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    resolved_at INTEGER,
    FOREIGN KEY (challenger_id) REFERENCES players(user_id) ON DELETE CASCADE,
    FOREIGN KEY (opponent_id) REFERENCES players(user_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_card_duels_target ON card_duels(opponent_id, status);
CREATE INDEX IF NOT EXISTS idx_card_duels_challenger ON card_duels(challenger_id, status);

-- ============================================================================
-- TOURNAMENT MATCH RESULT CONFIRMATION
-- ============================================================================

ALTER TABLE tournament_matches ADD COLUMN report_status TEXT NOT NULL DEFAULT 'none';
ALTER TABLE tournament_matches ADD COLUMN reported_by TEXT;
ALTER TABLE tournament_matches ADD COLUMN reported_winner_id TEXT;
ALTER TABLE tournament_matches ADD COLUMN reported_score TEXT;
ALTER TABLE tournament_matches ADD COLUMN reported_at INTEGER;

-- ============================================================================
-- OPT-IN REMINDERS
-- ============================================================================

ALTER TABLE server_settings ADD COLUMN reminder_enabled INTEGER NOT NULL DEFAULT 0;
ALTER TABLE server_settings ADD COLUMN reminder_channel_id TEXT;

CREATE TABLE IF NOT EXISTS reminder_prefs (
    user_id TEXT PRIMARY KEY,
    dm_enabled INTEGER NOT NULL DEFAULT 0,
    notify_daily INTEGER NOT NULL DEFAULT 1,
    notify_quests INTEGER NOT NULL DEFAULT 1,
    notify_events INTEGER NOT NULL DEFAULT 1,
    last_dm_at INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL,
    FOREIGN KEY (user_id) REFERENCES players(user_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS notification_outbox (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id TEXT NOT NULL,
    guild_id TEXT,
    kind TEXT NOT NULL,
    destination TEXT NOT NULL,
    dedupe_key TEXT NOT NULL UNIQUE,
    payload TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending',
    attempts INTEGER NOT NULL DEFAULT 0,
    next_attempt_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    sent_at INTEGER
);

CREATE INDEX IF NOT EXISTS idx_outbox_due ON notification_outbox(status, next_attempt_at);
