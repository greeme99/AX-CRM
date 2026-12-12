-- Phase 1-A: CRM 데이터 범위와 거래처 계층 overlay.
ALTER TABLE crm.leads ADD COLUMN IF NOT EXISTS sales_org_code VARCHAR(32);
ALTER TABLE crm.leads ADD COLUMN IF NOT EXISTS business_unit_code VARCHAR(32);
ALTER TABLE crm.contacts ADD COLUMN IF NOT EXISTS sales_org_code VARCHAR(32);
ALTER TABLE crm.contacts ADD COLUMN IF NOT EXISTS business_unit_code VARCHAR(32);
ALTER TABLE crm.opportunities ADD COLUMN IF NOT EXISTS sales_org_code VARCHAR(32);
ALTER TABLE crm.opportunities ADD COLUMN IF NOT EXISTS business_unit_code VARCHAR(32);

CREATE INDEX IF NOT EXISTS leads_company_scope_idx ON crm.leads (company_code, sales_org_code, business_unit_code);
CREATE INDEX IF NOT EXISTS contacts_company_scope_idx ON crm.contacts (company_code, sales_org_code, business_unit_code);
CREATE INDEX IF NOT EXISTS opportunities_company_scope_idx ON crm.opportunities (company_code, sales_org_code, business_unit_code);

CREATE TABLE IF NOT EXISTS crm.account_hierarchy (
  id UUID NOT NULL,
  company_code VARCHAR(32) NOT NULL,
  erp_customer_id UUID NOT NULL,
  parent_erp_customer_id UUID,
  level VARCHAR(20) NOT NULL,
  country_code VARCHAR(2),
  sales_org_code VARCHAR(32),
  business_unit_code VARCHAR(32),
  created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT account_hierarchy_pkey PRIMARY KEY (id),
  CONSTRAINT account_hierarchy_level_check CHECK (level IN ('GROUP','HQ','SUBSIDIARY','DIVISION','PLANT')),
  CONSTRAINT account_hierarchy_not_self_parent CHECK (parent_erp_customer_id IS NULL OR parent_erp_customer_id <> erp_customer_id)
);
CREATE UNIQUE INDEX IF NOT EXISTS account_hierarchy_company_customer_key ON crm.account_hierarchy (company_code, erp_customer_id);
CREATE INDEX IF NOT EXISTS account_hierarchy_company_parent_idx ON crm.account_hierarchy (company_code, parent_erp_customer_id);
CREATE INDEX IF NOT EXISTS account_hierarchy_company_scope_idx ON crm.account_hierarchy (company_code, sales_org_code, business_unit_code);
