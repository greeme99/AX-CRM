-- PRM Quote 초안과 라인 항목을 CRM에 보관한다. 가격 계산·재고·여신 검증은 ERP 소유 영역이다.
CREATE TABLE IF NOT EXISTS crm.partner_quotes (
  id UUID NOT NULL,
  company_code VARCHAR(32) NOT NULL,
  opportunity_id UUID NOT NULL REFERENCES crm.opportunities(id),
  created_by VARCHAR(100) NOT NULL,
  status VARCHAR(20) NOT NULL DEFAULT 'DRAFT',
  currency VARCHAR(3) NOT NULL DEFAULT 'KRW',
  notes VARCHAR(2000),
  version INTEGER NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT partner_quotes_pkey PRIMARY KEY (id),
  CONSTRAINT partner_quotes_status_check CHECK (status IN ('DRAFT','SUBMITTED'))
);
CREATE INDEX IF NOT EXISTS partner_quotes_company_opportunity_idx ON crm.partner_quotes (company_code, opportunity_id, created_at DESC);

CREATE TABLE IF NOT EXISTS crm.partner_quote_lines (
  id UUID NOT NULL,
  quote_id UUID NOT NULL REFERENCES crm.partner_quotes(id) ON DELETE CASCADE,
  line_no INTEGER NOT NULL,
  item_id UUID NOT NULL,
  quantity DECIMAL(18,4) NOT NULL,
  unit_price DECIMAL(18,4) NOT NULL,
  created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT partner_quote_lines_pkey PRIMARY KEY (id),
  CONSTRAINT partner_quote_lines_quantity_check CHECK (quantity > 0),
  CONSTRAINT partner_quote_lines_unit_price_check CHECK (unit_price >= 0),
  CONSTRAINT partner_quote_lines_quote_line_key UNIQUE (quote_id, line_no)
);
CREATE INDEX IF NOT EXISTS partner_quote_lines_quote_id_idx ON crm.partner_quote_lines (quote_id, line_no);
