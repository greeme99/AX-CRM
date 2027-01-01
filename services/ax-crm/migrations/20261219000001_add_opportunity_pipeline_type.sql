-- 멀티 파이프라인 지원을 위해 opportunities 테이블에 pipeline_type 컬럼과 인덱스를 추가한다.
ALTER TABLE crm.opportunities
  ADD COLUMN IF NOT EXISTS pipeline_type VARCHAR(32) NOT NULL DEFAULT 'STANDARD';

DO $$
BEGIN
  IF NOT EXISTS (
    SELECT 1 FROM pg_constraint
    WHERE conname = 'opportunities_pipeline_type_check'
      AND conrelid = 'crm.opportunities'::regclass
  ) THEN
    ALTER TABLE crm.opportunities
      ADD CONSTRAINT opportunities_pipeline_type_check
      CHECK (pipeline_type IN ('STANDARD', 'ENTERPRISE_OEM', 'CHANNEL', 'PROCUREMENT'));
  END IF;
END $$;

CREATE INDEX IF NOT EXISTS opportunities_company_code_pipeline_stage_idx
  ON crm.opportunities (company_code, pipeline_type, stage);
