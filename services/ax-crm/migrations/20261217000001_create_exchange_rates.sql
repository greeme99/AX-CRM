-- D4 환율표: CRM 관리자가 일자별 KRW 환율을 입력하고, Opportunity·파트너 견적 저장 시 환율·환율일·KRW 환산액을 고정한다.
CREATE TABLE IF NOT EXISTS crm.exchange_rates (
  id UUID NOT NULL,
  company_code VARCHAR(32) NOT NULL,
  currency VARCHAR(3) NOT NULL,
  rate_date DATE NOT NULL,
  rate_to_krw DECIMAL(18,6) NOT NULL,
  updated_by VARCHAR(100) NOT NULL,
  created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT exchange_rates_pkey PRIMARY KEY (company_code, currency, rate_date),
  CONSTRAINT exchange_rates_id_key UNIQUE (id),
  CONSTRAINT exchange_rates_currency_check CHECK (currency ~ '^[A-Z]{3}$' AND currency <> 'KRW'),
  CONSTRAINT exchange_rates_rate_check CHECK (rate_to_krw > 0)
);

-- 기존 행은 환율 미고정(NULL)으로 두고, 다음 금액·통화 저장 시 고정한다.
ALTER TABLE crm.opportunities
  ADD COLUMN IF NOT EXISTS fx_rate DECIMAL(18,6),
  ADD COLUMN IF NOT EXISTS fx_rate_date DATE,
  ADD COLUMN IF NOT EXISTS expected_amount_krw DECIMAL(24,4);
ALTER TABLE crm.partner_quotes
  ADD COLUMN IF NOT EXISTS fx_rate DECIMAL(18,6),
  ADD COLUMN IF NOT EXISTS fx_rate_date DATE,
  ADD COLUMN IF NOT EXISTS total_amount_krw DECIMAL(24,4);
