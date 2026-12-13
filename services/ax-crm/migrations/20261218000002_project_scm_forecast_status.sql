-- SCM 수요예측·S&OP 회신은 외부 원장의 읽기 Projection으로만 보관한다.
ALTER TABLE crm.sales_forecasts
  ADD COLUMN IF NOT EXISTS scm_status VARCHAR(16) NOT NULL DEFAULT 'PENDING',
  ADD COLUMN IF NOT EXISTS scm_forecast_id VARCHAR(100),
  ADD COLUMN IF NOT EXISTS sop_status VARCHAR(16) NOT NULL DEFAULT 'PENDING',
  ADD COLUMN IF NOT EXISTS sop_reference_id VARCHAR(100),
  ADD COLUMN IF NOT EXISTS scm_reason VARCHAR(2000),
  ADD COLUMN IF NOT EXISTS scm_updated_at TIMESTAMPTZ(3);

ALTER TABLE crm.sales_forecasts
  DROP CONSTRAINT IF EXISTS sales_forecasts_scm_status_check,
  ADD CONSTRAINT sales_forecasts_scm_status_check CHECK (scm_status IN ('PENDING','PUBLISHED','REJECTED')),
  DROP CONSTRAINT IF EXISTS sales_forecasts_sop_status_check,
  ADD CONSTRAINT sales_forecasts_sop_status_check CHECK (sop_status IN ('PENDING','APPROVED','REJECTED'));

CREATE INDEX IF NOT EXISTS sales_forecasts_company_scm_status_idx ON crm.sales_forecasts (company_code, scm_status, forecast_month);
