-- WMS 출하 실적은 외부 원장의 읽기 Projection으로만 Forecast에 반영한다.
ALTER TABLE crm.sales_forecasts
  ADD COLUMN IF NOT EXISTS shipped_quantity DECIMAL(18,4),
  ADD COLUMN IF NOT EXISTS shipment_id VARCHAR(100),
  ADD COLUMN IF NOT EXISTS shipped_updated_at TIMESTAMPTZ(3);

CREATE INDEX IF NOT EXISTS sales_forecasts_company_shipment_idx ON crm.sales_forecasts (company_code, shipped_updated_at, forecast_month);
