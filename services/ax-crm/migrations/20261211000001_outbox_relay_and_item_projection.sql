-- R-3 Outbox HTTP 릴레이 결과 기록 컬럼과 MDM 품목 Projection을 멱등 추가한다.
ALTER TABLE crm.outbox ADD COLUMN IF NOT EXISTS last_error VARCHAR(1000);
ALTER TABLE crm.outbox ADD COLUMN IF NOT EXISTS dead_lettered_at TIMESTAMPTZ(3);

CREATE TABLE IF NOT EXISTS crm.item_projections (
  id UUID NOT NULL, company_code VARCHAR(32) NOT NULL, item_id UUID NOT NULL, item_code VARCHAR(100) NOT NULL, item_name VARCHAR(200), item_type VARCHAR(30),
  base_uom VARCHAR(20), spec VARCHAR(500), status VARCHAR(30), last_event_at TIMESTAMPTZ(3) NOT NULL,
  CONSTRAINT item_projections_pkey PRIMARY KEY (id));
CREATE UNIQUE INDEX IF NOT EXISTS item_projections_company_code_item_id_key ON crm.item_projections (company_code, item_id);
CREATE INDEX IF NOT EXISTS item_projections_company_code_item_code_idx ON crm.item_projections (company_code, item_code);
