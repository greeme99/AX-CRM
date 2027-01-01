-- 한국형 영업일보(세일즈포인트 벤치마킹) 테이블을 생성한다.
CREATE TABLE IF NOT EXISTS crm.sales_daily_reports (
  id UUID NOT NULL,
  company_code VARCHAR(32) NOT NULL,
  owner_id VARCHAR(100) NOT NULL,
  report_date DATE NOT NULL,
  sales_org_code VARCHAR(32),
  business_unit_code VARCHAR(32),
  summary VARCHAR(4000) NOT NULL,
  next_plan VARCHAR(2000),
  issues VARCHAR(2000),
  interaction_count INTEGER NOT NULL DEFAULT 0,
  status VARCHAR(16) NOT NULL DEFAULT 'DRAFT',
  reviewer_id VARCHAR(100),
  review_comment VARCHAR(1000),
  reviewed_at TIMESTAMPTZ(3),
  version INTEGER NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT sales_daily_reports_pkey PRIMARY KEY (id),
  CONSTRAINT sales_daily_reports_unique_owner_date UNIQUE (company_code, owner_id, report_date),
  CONSTRAINT sales_daily_reports_status_check CHECK (status IN ('DRAFT', 'SUBMITTED', 'REVIEWED'))
);

CREATE INDEX IF NOT EXISTS sales_daily_reports_company_date_status_idx
  ON crm.sales_daily_reports (company_code, report_date DESC, status);
