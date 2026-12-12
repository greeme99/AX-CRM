-- ERP Handoff 회신을 원래 PRM Quote까지 추적한다.
ALTER TABLE crm.partner_quotes ADD COLUMN IF NOT EXISTS order_status VARCHAR(20) NOT NULL DEFAULT 'NOT_REQUESTED';
ALTER TABLE crm.partner_quotes ADD COLUMN IF NOT EXISTS erp_order_id VARCHAR(100);
ALTER TABLE crm.partner_quotes ADD COLUMN IF NOT EXISTS order_updated_at TIMESTAMPTZ(3);
ALTER TABLE crm.partner_quotes DROP CONSTRAINT IF EXISTS partner_quotes_order_status_check;
ALTER TABLE crm.partner_quotes ADD CONSTRAINT partner_quotes_order_status_check CHECK (order_status IN ('NOT_REQUESTED','PENDING','ACCEPTED','REJECTED'));

ALTER TABLE crm.external_handoffs ADD COLUMN IF NOT EXISTS quote_id UUID REFERENCES crm.partner_quotes(id);
CREATE INDEX IF NOT EXISTS external_handoffs_quote_id_idx ON crm.external_handoffs (quote_id) WHERE quote_id IS NOT NULL;
