-- Add per-user bot language preference (default: English 'en'; supported: 'en', 'id')
ALTER TABLE user_settings ADD COLUMN language TEXT NOT NULL DEFAULT 'en';
