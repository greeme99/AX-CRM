-- 제조·장기 공급 영업 물량 전망. 확정 수요예측 원장은 SCM이 소유한다.
CREATE TABLE IF NOT EXISTS crm.sales_forecasts (
  id UUID NOT NULL,
  company_code VARCHAR(32) NOT NULL,
  pipeline_type VARCHAR(32) NOT NULL CHECK (pipeline_type IN ('STANDARD','OEM_PART','CHANNEL','PROCUREMENT')),
  erp_customer_id UUID NOT NULL,
  item_id UUID NOT NULL REFERENCES crm.item_projections(id),
  opportunity_id UUID REFERENCES crm.opportunities(id),
  forecast_month DATE NOT NULL CHECK (extract(day from forecast_month) = 1),
  quantity DECIMAL(18,4) NOT NULL CHECK (quantity > 0),
  uom VARCHAR(20) NOT NULL,
  notes VARCHAR(2000),
  status VARCHAR(16) NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT','SUBMITTED','SUPERSEDED')),
  sales_org_code VARCHAR(32),
  business_unit_code VARCHAR(32),
  owner_id VARCHAR(100) NOT NULL,
  version INTEGER NOT NULL DEFAULT 1,
  submitted_at TIMESTAMPTZ(3),
  created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT sales_forecasts_pkey PRIMARY KEY (id)
);
CREATE INDEX IF NOT EXISTS sales_forecasts_company_month_idx ON crm.sales_forecasts (company_code, forecast_month, status);
CREATE INDEX IF NOT EXISTS sales_forecasts_company_customer_item_idx ON crm.sales_forecasts (company_code, erp_customer_id, item_id);
CREATE INDEX IF NOT EXISTS sales_forecasts_company_scope_idx ON crm.sales_forecasts (company_code, sales_org_code, business_unit_code);
