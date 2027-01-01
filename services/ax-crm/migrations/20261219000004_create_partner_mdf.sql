-- 파트너 MDF(Market Development Fund) 신청·승인·집행 증적 워크플로우 테이블을 생성한다.
-- 회계·지급 전표는 ERP가 소유하며 CRM은 신청·승인·증적 상태만 관리한다.
CREATE TABLE IF NOT EXISTS crm.partner_mdf_requests (
  id UUID NOT NULL,
  company_code VARCHAR(32) NOT NULL,
  requester_id VARCHAR(100) NOT NULL,
  partner_erp_customer_id UUID,
  sales_org_code VARCHAR(32),
  business_unit_code VARCHAR(32),
  title VARCHAR(200) NOT NULL,
  campaign_type VARCHAR(32) NOT NULL,
  currency VARCHAR(3) NOT NULL DEFAULT 'KRW',
  requested_amount DECIMAL(18,4) NOT NULL,
  fx_rate DECIMAL(18,6),
  fx_rate_date DATE,
  requested_amount_krw DECIMAL(18,4),
  planned_start_date DATE NOT NULL,
  planned_end_date DATE NOT NULL,
  description VARCHAR(4000) NOT NULL,
  evidence_note VARCHAR(4000),
  actual_spend_amount DECIMAL(18,4),
  status VARCHAR(24) NOT NULL DEFAULT 'DRAFT',
  reviewer_id VARCHAR(100),
  review_note VARCHAR(1000),
  reviewed_at TIMESTAMPTZ(3),
  version INTEGER NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT partner_mdf_requests_pkey PRIMARY KEY (id),
  CONSTRAINT partner_mdf_requests_amount_check CHECK (requested_amount > 0),
  CONSTRAINT partner_mdf_requests_dates_check CHECK (planned_end_date >= planned_start_date),
  CONSTRAINT partner_mdf_requests_campaign_check CHECK (campaign_type IN ('EXHIBITION', 'SEMINAR', 'DIGITAL', 'CO_MARKETING', 'OTHER')),
  CONSTRAINT partner_mdf_requests_status_check CHECK (status IN ('DRAFT', 'SUBMITTED', 'APPROVED', 'REJECTED', 'CLAIM_SUBMITTED', 'CLOSED'))
);

CREATE INDEX IF NOT EXISTS partner_mdf_requests_company_status_idx
  ON crm.partner_mdf_requests (company_code, status, created_at DESC);
