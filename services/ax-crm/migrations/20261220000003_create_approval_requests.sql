-- 세일즈포인트 벤치마킹: 한국형 범용 품의/샘플/승인원 워크플로우 테이블을 생성한다.
CREATE TABLE IF NOT EXISTS crm.approval_requests (
  id UUID NOT NULL,
  company_code VARCHAR(32) NOT NULL,
  requester_id VARCHAR(100) NOT NULL,
  approver_id VARCHAR(100),
  sales_org_code VARCHAR(32),
  business_unit_code VARCHAR(32),
  category VARCHAR(24) NOT NULL,
  title VARCHAR(200) NOT NULL,
  body VARCHAR(4000) NOT NULL,
  related_entity_type VARCHAR(40),
  related_entity_id UUID,
  requested_amount DECIMAL(18,4),
  currency VARCHAR(3) NOT NULL DEFAULT 'KRW',
  status VARCHAR(16) NOT NULL DEFAULT 'DRAFT',
  decision_comment VARCHAR(1000),
  decided_at TIMESTAMPTZ(3),
  version INTEGER NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT approval_requests_pkey PRIMARY KEY (id),
  CONSTRAINT approval_requests_category_check CHECK (category IN ('SAMPLE', 'DISCOUNT', 'SPECIAL_PRICE', 'CONTRACT', 'EXPENSE', 'OTHER')),
  CONSTRAINT approval_requests_status_check CHECK (status IN ('DRAFT', 'PENDING', 'APPROVED', 'REJECTED'))
);

CREATE INDEX IF NOT EXISTS approval_requests_company_status_idx
  ON crm.approval_requests (company_code, status, created_at DESC);
