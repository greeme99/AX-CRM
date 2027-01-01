-- 리드 자동 배정 규칙(리캐치 벤치마킹)을 위한 테이블을 생성한다.
CREATE TABLE IF NOT EXISTS crm.lead_routing_rules (
  id UUID NOT NULL,
  company_code VARCHAR(32) NOT NULL,
  name VARCHAR(120) NOT NULL,
  priority INTEGER NOT NULL DEFAULT 100,
  active BOOLEAN NOT NULL DEFAULT true,
  country_code VARCHAR(8),
  product_group VARCHAR(64),
  source VARCHAR(50),
  sales_org_code VARCHAR(32),
  business_unit_code VARCHAR(32),
  assign_mode VARCHAR(16) NOT NULL DEFAULT 'INTERNAL',
  assign_owner_id VARCHAR(100) NOT NULL,
  accept_hours INTEGER NOT NULL DEFAULT 48,
  version INTEGER NOT NULL DEFAULT 1,
  created_by VARCHAR(100) NOT NULL,
  created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT lead_routing_rules_pkey PRIMARY KEY (id),
  CONSTRAINT lead_routing_rules_mode_check CHECK (assign_mode IN ('INTERNAL', 'PARTNER')),
  CONSTRAINT lead_routing_rules_priority_check CHECK (priority >= 1 AND priority <= 9999),
  CONSTRAINT lead_routing_rules_accept_hours_check CHECK (accept_hours >= 1 AND accept_hours <= 720)
);

CREATE INDEX IF NOT EXISTS lead_routing_rules_company_active_priority_idx
  ON crm.lead_routing_rules (company_code, active, priority);
