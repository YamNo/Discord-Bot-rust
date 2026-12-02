-- VEXORA Phase 5 — Server-Based Premium Ranks (per Discord guild_id)

PRAGMA foreign_keys = ON;

ALTER TABLE premium_purchases ADD COLUMN guild_id TEXT;
ALTER TABLE premium_entitlements ADD COLUMN guild_id TEXT;

CREATE INDEX IF NOT EXISTS idx_premium_purchases_guild ON premium_purchases(guild_id, status);
CREATE INDEX IF NOT EXISTS idx_premium_entitlements_guild ON premium_entitlements(guild_id, expires_at);
