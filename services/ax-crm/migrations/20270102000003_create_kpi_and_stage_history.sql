-- B2B To-Be Manual Phase 1: KPI 목표 설정 및 Opportunity Stage 전환 이력 테이블을 생성한다.
CREATE TABLE IF NOT EXISTS crm.kpi_targets (
  id UUID NOT NULL,
  company_code VARCHAR(32) NOT NULL,
  kpi_code VARCHAR(40) NOT NULL,
  period VARCHAR(7) NOT NULL,
  sales_org_code VARCHAR(32) NOT NULL DEFAULT '',
  business_unit_code VARCHAR(32) NOT NULL DEFAULT '',
  target_value DECIMAL(18,4) NOT NULL,
  warn_threshold_pct DECIMAL(5,2) NOT NULL DEFAULT 80.0,
  updated_by VARCHAR(100) NOT NULL,
  updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT kpi_targets_pkey PRIMARY KEY (id),
  CONSTRAINT kpi_targets_unique UNIQUE (company_code, kpi_code, period, sales_org_code, business_unit_code)
);

CREATE TABLE IF NOT EXISTS crm.opportunity_stage_history (
  id UUID NOT NULL,
  company_code VARCHAR(32) NOT NULL,
  opportunity_id UUID NOT NULL REFERENCES crm.opportunities(id) ON DELETE CASCADE,
  from_stage VARCHAR(24),
  to_stage VARCHAR(24) NOT NULL,
  changed_by VARCHAR(100) NOT NULL,
  changed_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT opportunity_stage_history_pkey PRIMARY KEY (id)
);

CREATE INDEX IF NOT EXISTS opp_stage_history_opp_idx
  ON crm.opportunity_stage_history (company_code, opportunity_id, changed_at DESC);
