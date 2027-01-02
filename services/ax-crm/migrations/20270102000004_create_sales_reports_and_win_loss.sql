-- B2B To-Be Manual Phase 2: 영업리포트 스냅샷 및 Win/Loss 표준 사유 코드 컬럼을 추가한다.
ALTER TABLE crm.opportunities
  ADD COLUMN IF NOT EXISTS close_reason_code VARCHAR(40);

CREATE TABLE IF NOT EXISTS crm.sales_reports (
  id UUID NOT NULL,
  company_code VARCHAR(32) NOT NULL,
  report_type VARCHAR(32) NOT NULL,
  title VARCHAR(200) NOT NULL,
  period_from DATE NOT NULL,
  period_to DATE NOT NULL,
  sales_org_code VARCHAR(32),
  business_unit_code VARCHAR(32),
  metrics_snapshot JSONB NOT NULL DEFAULT '{}'::jsonb,
  executive_summary VARCHAR(4000),
  issues_and_blockers VARCHAR(2000),
  action_plan VARCHAR(2000),
  status VARCHAR(16) NOT NULL DEFAULT 'DRAFT',
  created_by VARCHAR(100) NOT NULL,
  published_at TIMESTAMPTZ(3),
  version INTEGER NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT sales_reports_pkey PRIMARY KEY (id),
  CONSTRAINT sales_reports_type_check CHECK (report_type IN ('WEEKLY_PIPELINE', 'MONTHLY_SALES', 'WIN_LOSS_ANALYSIS', 'BIG_DEAL_REVIEW')),
  CONSTRAINT sales_reports_status_check CHECK (status IN ('DRAFT', 'PUBLISHED')),
  CONSTRAINT sales_reports_dates_check CHECK (period_to >= period_from)
);

CREATE INDEX IF NOT EXISTS sales_reports_company_created_idx
  ON crm.sales_reports (company_code, report_type, created_at DESC);
