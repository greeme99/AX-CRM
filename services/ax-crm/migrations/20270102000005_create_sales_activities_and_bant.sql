-- B2B To-Be Manual Phase 3: Lead BANT+Partner 평가 항목 및 Opportunity 미세 Sales Activity 체크리스트 테이블을 생성한다.
ALTER TABLE crm.leads ADD COLUMN IF NOT EXISTS bant_need BOOLEAN;
ALTER TABLE crm.leads ADD COLUMN IF NOT EXISTS bant_budget BOOLEAN;
ALTER TABLE crm.leads ADD COLUMN IF NOT EXISTS bant_timing VARCHAR(16);
ALTER TABLE crm.leads ADD COLUMN IF NOT EXISTS partner_contact_intention BOOLEAN;
ALTER TABLE crm.leads ADD COLUMN IF NOT EXISTS qualification_grade VARCHAR(12);

CREATE TABLE IF NOT EXISTS crm.opportunity_activities (
  id UUID NOT NULL,
  company_code VARCHAR(32) NOT NULL,
  opportunity_id UUID NOT NULL REFERENCES crm.opportunities(id) ON DELETE CASCADE,
  stage VARCHAR(24) NOT NULL,
  activity_code VARCHAR(64) NOT NULL,
  title VARCHAR(200) NOT NULL,
  responsibility VARCHAR(24) NOT NULL DEFAULT 'INTERNAL',
  is_exit_required BOOLEAN NOT NULL DEFAULT false,
  status VARCHAR(16) NOT NULL DEFAULT 'PENDING',
  assignee_id VARCHAR(100),
  result_note VARCHAR(1000),
  completed_by VARCHAR(100),
  completed_at TIMESTAMPTZ(3),
  created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT opportunity_activities_pkey PRIMARY KEY (id),
  CONSTRAINT opportunity_activities_status_check CHECK (status IN ('PENDING', 'DONE', 'NA')),
  CONSTRAINT opportunity_activities_unique UNIQUE (company_code, opportunity_id, stage, activity_code)
);

CREATE INDEX IF NOT EXISTS opp_activities_assignee_idx
  ON crm.opportunity_activities (company_code, assignee_id, status);
