-- VEXORA Phase 4 — Premium Tiers, Manual QRIS Purchases & top.gg Vote Bonus

PRAGMA foreign_keys = ON;

-- ============================================================================
-- MANUAL PREMIUM PURCHASES (QRIS + ADMIN APPROVAL)
-- ============================================================================

CREATE TABLE IF NOT EXISTS premium_purchases (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id TEXT NOT NULL,
    tier TEXT NOT NULL,
    amount_usd_cents INTEGER NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending_payment',
    payment_method TEXT NOT NULL DEFAULT 'qris',
    proof TEXT,
    reviewer_id TEXT,
    note TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    FOREIGN KEY (user_id) REFERENCES players(user_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_premium_purchases_user ON premium_purchases(user_id, status);
CREATE INDEX IF NOT EXISTS idx_premium_purchases_status ON premium_purchases(status, created_at);

-- ============================================================================
-- ACTIVE PREMIUM ENTITLEMENTS (purchase / vote / admin grant)
-- ============================================================================

CREATE TABLE IF NOT EXISTS premium_entitlements (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id TEXT NOT NULL,
    tier TEXT NOT NULL,
    source TEXT NOT NULL,
    purchase_id INTEGER,
    starts_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    FOREIGN KEY (user_id) REFERENCES players(user_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_premium_entitlements_user ON premium_entitlements(user_id, expires_at);

-- ============================================================================
-- TOP.GG VOTE DEDUPE
-- ============================================================================

CREATE TABLE IF NOT EXISTS topgg_votes (
    user_id TEXT PRIMARY KEY,
    last_voted_at INTEGER NOT NULL,
    total_votes INTEGER NOT NULL DEFAULT 1
);
