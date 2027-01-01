-- Salesforce Manufacturing Cloud 벤치마킹: 장기 공급 계약(Sales Agreement) 테이블을 생성한다.
CREATE TABLE IF NOT EXISTS crm.sales_agreements (
  id UUID NOT NULL,
  company_code VARCHAR(32) NOT NULL,
  agreement_no VARCHAR(64) NOT NULL,
  erp_customer_id UUID NOT NULL,
  item_id UUID,
  sales_org_code VARCHAR(32),
  business_unit_code VARCHAR(32),
  title VARCHAR(200) NOT NULL,
  start_date DATE NOT NULL,
  end_date DATE NOT NULL,
  target_quantity DECIMAL(18,4) NOT NULL,
  uom VARCHAR(16) NOT NULL DEFAULT 'EA',
  currency VARCHAR(3) NOT NULL DEFAULT 'KRW',
  target_amount DECIMAL(18,4),
  fx_rate DECIMAL(18,6),
  fx_rate_date DATE,
  target_amount_krw DECIMAL(18,4),
  status VARCHAR(16) NOT NULL DEFAULT 'DRAFT',
  owner_id VARCHAR(100) NOT NULL,
  notes VARCHAR(2000),
  version INTEGER NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT sales_agreements_pkey PRIMARY KEY (id),
  CONSTRAINT sales_agreements_no_unique UNIQUE (company_code, agreement_no),
  CONSTRAINT sales_agreements_dates_check CHECK (end_date >= start_date),
  CONSTRAINT sales_agreements_qty_check CHECK (target_quantity > 0),
  CONSTRAINT sales_agreements_status_check CHECK (status IN ('DRAFT', 'ACTIVE', 'CLOSED'))
);

CREATE INDEX IF NOT EXISTS sales_agreements_company_status_idx
  ON crm.sales_agreements (company_code, status, start_date DESC);
