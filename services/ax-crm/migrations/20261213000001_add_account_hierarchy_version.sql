-- Account hierarchy optimistic locking for administrator edits.
ALTER TABLE crm.account_hierarchy ADD COLUMN IF NOT EXISTS version INTEGER NOT NULL DEFAULT 1;
