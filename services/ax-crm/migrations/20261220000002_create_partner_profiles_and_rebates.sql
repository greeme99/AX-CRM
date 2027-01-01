-- PRM Phase 4: 파트너 등급/목표(partner_profiles)와 리베이트 결과 읽기 Projection 테이블을 생성한다.
-- 리베이트율·지급 전표·회계 확정은 ERP가 소유하며 CRM은 결과 Projection만 읽기 전용으로 표시한다.
CREATE TABLE IF NOT EXISTS crm.partner_profiles (
  id UUID NOT NULL,
  company_code VARCHAR(32) NOT NULL,
  partner_user_id VARCHAR(100) NOT NULL,
  erp_customer_id UUID,
  sales_org_code VARCHAR(32),
  business_unit_code VARCHAR(32),
  tier VARCHAR(24) NOT NULL DEFAULT 'SILVER',
  region_code VARCHAR(32),
  fiscal_year INTEGER NOT NULL,
  annual_quota_krw DECIMAL(18,4) NOT NULL DEFAULT 0,
  status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE',
  version INTEGER NOT NULL DEFAULT 1,
  updated_by VARCHAR(100) NOT NULL,
  created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT partner_profiles_pkey PRIMARY KEY (id),
  CONSTRAINT partner_profiles_unique UNIQUE (company_code, partner_user_id, fiscal_year),
  CONSTRAINT partner_profiles_tier_check CHECK (tier IN ('BRONZE', 'SILVER', 'GOLD', 'PLATINUM')),
  CONSTRAINT partner_profiles_status_check CHECK (status IN ('ACTIVE', 'INACTIVE'))
);

CREATE TABLE IF NOT EXISTS crm.partner_rebate_projections (
  id UUID NOT NULL,
  company_code VARCHAR(32) NOT NULL,
  partner_user_id VARCHAR(100) NOT NULL,
  sales_org_code VARCHAR(32),
  business_unit_code VARCHAR(32),
  period VARCHAR(16) NOT NULL,
  currency VARCHAR(3) NOT NULL DEFAULT 'KRW',
  qualifying_sales_amount DECIMAL(18,4) NOT NULL DEFAULT 0,
  rebate_rate_pct DECIMAL(6,3) NOT NULL DEFAULT 0,
  rebate_amount DECIMAL(18,4) NOT NULL DEFAULT 0,
  erp_voucher_no VARCHAR(100),
  payout_status VARCHAR(24) NOT NULL DEFAULT 'CALCULATED',
  source_version INTEGER NOT NULL DEFAULT 1,
  synced_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT partner_rebate_projections_pkey PRIMARY KEY (id),
  CONSTRAINT partner_rebate_unique UNIQUE (company_code, partner_user_id, period),
  CONSTRAINT partner_rebate_status_check CHECK (payout_status IN ('CALCULATED', 'APPROVED', 'PAID', 'HOLD'))
);
