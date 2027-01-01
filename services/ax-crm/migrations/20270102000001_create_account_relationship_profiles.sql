-- ADR-CRM-001 (2단계): 단일 거래처 마스터의 Customer/Partner 역할·관계 오버레이 테이블을 생성한다.
CREATE TABLE IF NOT EXISTS crm.account_relationship_profiles (
  company_code VARCHAR(32) NOT NULL,
  erp_customer_id UUID NOT NULL,
  is_customer BOOLEAN NOT NULL DEFAULT true,
  is_partner BOOLEAN NOT NULL DEFAULT false,
  is_prospect BOOLEAN NOT NULL DEFAULT false,
  customer_segment VARCHAR(32),
  partner_tier VARCHAR(24),
  partner_channel_type VARCHAR(32),
  notes VARCHAR(1000),
  version INTEGER NOT NULL DEFAULT 1,
  updated_by VARCHAR(100) NOT NULL,
  created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT account_relationship_profiles_pkey PRIMARY KEY (company_code, erp_customer_id),
  CONSTRAINT account_relationship_profiles_tier_check CHECK (partner_tier IS NULL OR partner_tier IN ('BRONZE', 'SILVER', 'GOLD', 'PLATINUM')),
  CONSTRAINT account_relationship_profiles_channel_check CHECK (partner_channel_type IS NULL OR partner_channel_type IN ('DISTRIBUTOR', 'RESELLER', 'SI', 'AGENCY', 'OTHER'))
);
