-- PRM MVP Deal Registration 등록·조회 기반을 추가한다. 승인 workflow는 후속 증분에서 확장한다.
CREATE TABLE IF NOT EXISTS crm.partner_deal_registrations (
  id UUID NOT NULL,
  company_code VARCHAR(32) NOT NULL,
  submitted_by VARCHAR(100) NOT NULL,
  erp_customer_id UUID,
  prospect_name VARCHAR(200) NOT NULL,
  product_id UUID,
  territory_code VARCHAR(32),
  sales_org_code VARCHAR(32),
  business_unit_code VARCHAR(32),
  expected_amount DECIMAL(18,4),
  currency VARCHAR(3) NOT NULL DEFAULT 'KRW',
  expected_close_date DATE,
  status VARCHAR(20) NOT NULL DEFAULT 'SUBMITTED',
  conflict_reason VARCHAR(1000),
  protection_until DATE,
  version INTEGER NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT partner_deal_registrations_pkey PRIMARY KEY (id),
  CONSTRAINT partner_deal_registrations_status_check CHECK (status IN ('SUBMITTED','UNDER_REVIEW','APPROVED','REJECTED','CONFLICT')),
  CONSTRAINT partner_deal_registrations_currency_check CHECK (currency ~ '^[A-Z]{3}$')
);
CREATE INDEX IF NOT EXISTS partner_deal_registrations_company_status_idx ON crm.partner_deal_registrations (company_code, status, created_at);
CREATE INDEX IF NOT EXISTS partner_deal_registrations_company_customer_idx ON crm.partner_deal_registrations (company_code, erp_customer_id, status);
CREATE INDEX IF NOT EXISTS partner_deal_registrations_company_prospect_idx ON crm.partner_deal_registrations (company_code, lower(prospect_name), status);

ALTER TABLE crm.partner_deal_registrations ADD COLUMN IF NOT EXISTS opportunity_id UUID REFERENCES crm.opportunities(id);
ALTER TABLE crm.partner_deal_registrations DROP CONSTRAINT IF EXISTS partner_deal_registrations_status_check;
ALTER TABLE crm.partner_deal_registrations ADD CONSTRAINT partner_deal_registrations_status_check CHECK (status IN ('SUBMITTED','UNDER_REVIEW','APPROVED','REJECTED','CONFLICT','CONVERTED'));
CREATE UNIQUE INDEX IF NOT EXISTS partner_deal_registrations_opportunity_key ON crm.partner_deal_registrations (opportunity_id) WHERE opportunity_id IS NOT NULL;

CREATE TABLE IF NOT EXISTS crm.partner_lead_assignments (
  id UUID NOT NULL,
  company_code VARCHAR(32) NOT NULL,
  lead_id UUID NOT NULL REFERENCES crm.leads(id),
  assigned_to VARCHAR(100) NOT NULL,
  assigned_by VARCHAR(100) NOT NULL,
  status VARCHAR(20) NOT NULL DEFAULT 'ASSIGNED',
  accept_by TIMESTAMPTZ(3) NOT NULL,
  accepted_at TIMESTAMPTZ(3),
  created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT partner_lead_assignments_pkey PRIMARY KEY (id),
  CONSTRAINT partner_lead_assignments_status_check CHECK (status IN ('ASSIGNED','ACCEPTED','DECLINED','EXPIRED'))
);
CREATE INDEX IF NOT EXISTS partner_lead_assignments_company_assignee_idx ON crm.partner_lead_assignments (company_code, assigned_to, status, accept_by);
CREATE UNIQUE INDEX IF NOT EXISTS partner_lead_assignments_active_lead_key ON crm.partner_lead_assignments (company_code, lead_id) WHERE status IN ('ASSIGNED','ACCEPTED');
