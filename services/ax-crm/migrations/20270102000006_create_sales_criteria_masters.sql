-- B2B To-Be Manual 기준정보 마스터: Win/Loss 사유 코드, Stage 활동 템플릿, 기본값 시드를 생성한다.
CREATE TABLE IF NOT EXISTS crm.win_loss_codes (
  id UUID NOT NULL,
  company_code VARCHAR(32) NOT NULL,
  code VARCHAR(40) NOT NULL,
  grp VARCHAR(8) NOT NULL CHECK (grp IN ('WIN', 'LOSS')),
  factor VARCHAR(16) NOT NULL CHECK (factor IN ('INTERNAL', 'EXTERNAL')),
  label VARCHAR(200) NOT NULL,
  sort_order INT NOT NULL DEFAULT 100,
  is_active BOOLEAN NOT NULL DEFAULT TRUE,
  updated_by VARCHAR(100) NOT NULL DEFAULT 'system',
  updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT win_loss_codes_pkey PRIMARY KEY (id),
  CONSTRAINT win_loss_codes_unique UNIQUE (company_code, code)
);

CREATE TABLE IF NOT EXISTS crm.stage_activity_templates (
  id UUID NOT NULL,
  company_code VARCHAR(32) NOT NULL,
  stage VARCHAR(24) NOT NULL,
  activity_code VARCHAR(40) NOT NULL,
  title VARCHAR(200) NOT NULL,
  responsibility VARCHAR(24) NOT NULL CHECK (responsibility IN ('CRM', 'PARTNER', 'INTERNAL')),
  is_exit_required BOOLEAN NOT NULL DEFAULT FALSE,
  sort_order INT NOT NULL DEFAULT 100,
  is_active BOOLEAN NOT NULL DEFAULT TRUE,
  updated_by VARCHAR(100) NOT NULL DEFAULT 'system',
  updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT stage_activity_templates_pkey PRIMARY KEY (id),
  CONSTRAINT stage_activity_templates_unique UNIQUE (company_code, stage, activity_code)
);

CREATE INDEX IF NOT EXISTS stage_activity_templates_stage_idx
  ON crm.stage_activity_templates (company_code, stage, sort_order);
