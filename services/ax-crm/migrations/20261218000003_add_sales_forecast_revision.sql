-- 제출 Forecast는 불변으로 남기고 새 초안이 이전 버전을 대체하도록 연결한다.
ALTER TABLE crm.sales_forecasts
  ADD COLUMN IF NOT EXISTS supersedes_id UUID REFERENCES crm.sales_forecasts(id);

CREATE INDEX IF NOT EXISTS sales_forecasts_company_supersedes_idx ON crm.sales_forecasts (company_code, supersedes_id);
