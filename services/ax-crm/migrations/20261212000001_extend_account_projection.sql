-- Phase 1-B: MDM 거래처 Projection 필드.
ALTER TABLE crm.account_projections ADD COLUMN IF NOT EXISTS country_code VARCHAR(2);
ALTER TABLE crm.account_projections ADD COLUMN IF NOT EXISTS currency VARCHAR(3);
ALTER TABLE crm.account_projections ADD COLUMN IF NOT EXISTS roles JSONB NOT NULL DEFAULT '[]'::jsonb;
