-- AX-CRM crm 스키마를 기존 Prisma 테이블과 호환되게 멱등 생성한다 (이미 있으면 건너뛴다).
CREATE SCHEMA IF NOT EXISTS crm;

DO $$
DECLARE e record;
BEGIN
  FOR e IN SELECT * FROM (VALUES
    ('LeadStatus', ARRAY['NEW','QUALIFYING','QUALIFIED','CONVERTED','DISQUALIFIED']),
    ('ConsentStatus', ARRAY['UNKNOWN','GRANTED','WITHDRAWN']),
    ('PreferredChannel', ARRAY['EMAIL','PHONE','NONE']),
    ('OpportunityStage', ARRAY['OPEN','DISCOVERY','PROPOSAL','NEGOTIATION','WON','LOST']),
    ('OpportunityStatus', ARRAY['OPEN','WON','LOST']),
    ('HandoffType', ARRAY['QUOTATION','SALES_ORDER']),
    ('HandoffStatus', ARRAY['NOT_REQUESTED','PENDING','ACCEPTED','REJECTED']),
    ('InteractionChannel', ARRAY['MEETING','PHONE','EMAIL','NOTE']),
    ('Priority', ARRAY['LOW','NORMAL','HIGH','CRITICAL']),
    ('ServiceRequestStatus', ARRAY['NEW','TRIAGED','IN_PROGRESS','WAITING_CUSTOMER','RESOLVED','CLOSED']),
    ('ClaimStatus', ARRAY['RECEIVED','TRIAGED','REFERRED_TO_QMS','RESPONSE_READY','CLOSED']),
    ('CommunicationStatus', ARRAY['PENDING','IN_PROGRESS','READY','SENT']),
    ('SourceSystem', ARRAY['CRM','ERP','QMS','WMS']),
    ('InsightType', ARRAY['INTERACTION_SUMMARY','NEXT_ACTION','DUPLICATE_LEAD']),
    ('InsightStatus', ARRAY['PROPOSED','ACCEPTED','REJECTED','EXPIRED'])
  ) AS t(name, labels) LOOP
    IF NOT EXISTS (SELECT 1 FROM pg_type ty JOIN pg_namespace n ON n.oid = ty.typnamespace WHERE n.nspname = 'crm' AND ty.typname = e.name) THEN
      EXECUTE format('CREATE TYPE crm.%I AS ENUM (%s)', e.name, (SELECT string_agg(quote_literal(l), ',') FROM unnest(e.labels) l));
    END IF;
  END LOOP;
END $$;

CREATE TABLE IF NOT EXISTS crm.leads (
  id UUID NOT NULL, company_code VARCHAR(32) NOT NULL, prospect_name VARCHAR(200) NOT NULL, contact_name VARCHAR(100), email VARCHAR(320), phone VARCHAR(50), source VARCHAR(50),
  status crm."LeadStatus" NOT NULL DEFAULT 'NEW', owner_id VARCHAR(100) NOT NULL, disqualify_reason VARCHAR(500), converted_at TIMESTAMPTZ(3), retention_until DATE,
  legal_hold BOOLEAN NOT NULL DEFAULT false, version INTEGER NOT NULL DEFAULT 1, created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP, updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT leads_pkey PRIMARY KEY (id));
CREATE INDEX IF NOT EXISTS leads_company_code_status_owner_id_idx ON crm.leads (company_code, status, owner_id);

CREATE TABLE IF NOT EXISTS crm.contacts (
  id UUID NOT NULL, company_code VARCHAR(32) NOT NULL, source_lead_id UUID REFERENCES crm.leads(id), erp_customer_id UUID, full_name VARCHAR(100) NOT NULL, email VARCHAR(320), phone VARCHAR(50),
  preferred_channel crm."PreferredChannel" NOT NULL DEFAULT 'NONE', consent_status crm."ConsentStatus" NOT NULL DEFAULT 'UNKNOWN', owner_id VARCHAR(100) NOT NULL, retention_until DATE,
  legal_hold BOOLEAN NOT NULL DEFAULT false, version INTEGER NOT NULL DEFAULT 1, created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP, updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT contacts_pkey PRIMARY KEY (id));
CREATE INDEX IF NOT EXISTS contacts_company_code_erp_customer_id_idx ON crm.contacts (company_code, erp_customer_id);
CREATE INDEX IF NOT EXISTS contacts_company_code_email_idx ON crm.contacts (company_code, email);

CREATE TABLE IF NOT EXISTS crm.opportunities (
  id UUID NOT NULL, company_code VARCHAR(32) NOT NULL, source_lead_id UUID REFERENCES crm.leads(id), contact_id UUID REFERENCES crm.contacts(id), erp_customer_id UUID, name VARCHAR(200) NOT NULL,
  stage crm."OpportunityStage" NOT NULL DEFAULT 'OPEN', status crm."OpportunityStatus" NOT NULL DEFAULT 'OPEN', expected_amount DECIMAL(18,4) NOT NULL DEFAULT 0, currency VARCHAR(3) NOT NULL DEFAULT 'KRW',
  probability INTEGER NOT NULL DEFAULT 0, expected_close_date DATE, owner_id VARCHAR(100) NOT NULL, close_reason VARCHAR(500), handoff_status crm."HandoffStatus" NOT NULL DEFAULT 'NOT_REQUESTED',
  erp_reference_id VARCHAR(100), version INTEGER NOT NULL DEFAULT 1, created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP, updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT opportunities_pkey PRIMARY KEY (id));
CREATE INDEX IF NOT EXISTS opportunities_company_code_stage_owner_id_idx ON crm.opportunities (company_code, stage, owner_id);
CREATE INDEX IF NOT EXISTS opportunities_company_code_erp_customer_id_idx ON crm.opportunities (company_code, erp_customer_id);

CREATE TABLE IF NOT EXISTS crm.external_handoffs (
  id UUID NOT NULL, company_code VARCHAR(32) NOT NULL, opportunity_id UUID NOT NULL REFERENCES crm.opportunities(id), handoff_type crm."HandoffType" NOT NULL,
  status crm."HandoffStatus" NOT NULL DEFAULT 'PENDING', correlation_id UUID NOT NULL, external_id VARCHAR(100), attempt_count INTEGER NOT NULL DEFAULT 0, last_error VARCHAR(2000),
  requested_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP, completed_at TIMESTAMPTZ(3), CONSTRAINT external_handoffs_pkey PRIMARY KEY (id));
CREATE UNIQUE INDEX IF NOT EXISTS external_handoffs_correlation_id_key ON crm.external_handoffs (correlation_id);
CREATE INDEX IF NOT EXISTS external_handoffs_company_code_status_requested_at_idx ON crm.external_handoffs (company_code, status, requested_at);

CREATE TABLE IF NOT EXISTS crm.interactions (
  id UUID NOT NULL, company_code VARCHAR(32) NOT NULL, erp_customer_id UUID, contact_id UUID REFERENCES crm.contacts(id), opportunity_id UUID REFERENCES crm.opportunities(id),
  channel crm."InteractionChannel" NOT NULL, subject VARCHAR(200) NOT NULL, content VARCHAR(10000) NOT NULL, occurred_at TIMESTAMPTZ(3) NOT NULL, created_by VARCHAR(100) NOT NULL,
  retention_until DATE, legal_hold BOOLEAN NOT NULL DEFAULT false, created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP, CONSTRAINT interactions_pkey PRIMARY KEY (id));
CREATE INDEX IF NOT EXISTS interactions_company_code_erp_customer_id_occurred_at_idx ON crm.interactions (company_code, erp_customer_id, occurred_at);
CREATE INDEX IF NOT EXISTS interactions_contact_id_occurred_at_idx ON crm.interactions (contact_id, occurred_at);

CREATE TABLE IF NOT EXISTS crm.service_requests (
  id UUID NOT NULL, company_code VARCHAR(32) NOT NULL, erp_customer_id UUID NOT NULL, contact_id UUID REFERENCES crm.contacts(id), title VARCHAR(200) NOT NULL, description VARCHAR(10000) NOT NULL,
  priority crm."Priority" NOT NULL DEFAULT 'NORMAL', status crm."ServiceRequestStatus" NOT NULL DEFAULT 'NEW', queue VARCHAR(100) NOT NULL DEFAULT 'DEFAULT', assignee_id VARCHAR(100),
  response_due_at TIMESTAMPTZ(3) NOT NULL, resolution_due_at TIMESTAMPTZ(3) NOT NULL, resolution_code VARCHAR(50), resolution_note VARCHAR(5000), resolved_at TIMESTAMPTZ(3), closed_at TIMESTAMPTZ(3),
  retention_until DATE, legal_hold BOOLEAN NOT NULL DEFAULT false, version INTEGER NOT NULL DEFAULT 1, created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP, updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT service_requests_pkey PRIMARY KEY (id));
CREATE INDEX IF NOT EXISTS service_requests_company_code_status_queue_priority_idx ON crm.service_requests (company_code, status, queue, priority);
CREATE INDEX IF NOT EXISTS service_requests_company_code_erp_customer_id_idx ON crm.service_requests (company_code, erp_customer_id);

CREATE TABLE IF NOT EXISTS crm.sla_events (
  id UUID NOT NULL, service_request_id UUID NOT NULL REFERENCES crm.service_requests(id) ON DELETE CASCADE, event_type VARCHAR(50) NOT NULL, detail JSONB NOT NULL,
  occurred_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP, CONSTRAINT sla_events_pkey PRIMARY KEY (id));
CREATE INDEX IF NOT EXISTS sla_events_service_request_id_occurred_at_idx ON crm.sla_events (service_request_id, occurred_at);

CREATE TABLE IF NOT EXISTS crm.customer_claims (
  id UUID NOT NULL, company_code VARCHAR(32) NOT NULL, erp_customer_id UUID NOT NULL, contact_id UUID REFERENCES crm.contacts(id), product_id UUID, title VARCHAR(200) NOT NULL, description VARCHAR(10000) NOT NULL,
  severity crm."Priority" NOT NULL DEFAULT 'NORMAL', status crm."ClaimStatus" NOT NULL DEFAULT 'RECEIVED', qms_correlation_id UUID, qms_case_id UUID,
  customer_communication_status crm."CommunicationStatus" NOT NULL DEFAULT 'PENDING', customer_response VARCHAR(10000), retention_until DATE, legal_hold BOOLEAN NOT NULL DEFAULT false,
  version INTEGER NOT NULL DEFAULT 1, created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP, updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP, closed_at TIMESTAMPTZ(3),
  CONSTRAINT customer_claims_pkey PRIMARY KEY (id));
CREATE UNIQUE INDEX IF NOT EXISTS customer_claims_qms_correlation_id_key ON crm.customer_claims (qms_correlation_id);
CREATE INDEX IF NOT EXISTS customer_claims_company_code_status_severity_idx ON crm.customer_claims (company_code, status, severity);
CREATE INDEX IF NOT EXISTS customer_claims_company_code_erp_customer_id_idx ON crm.customer_claims (company_code, erp_customer_id);

CREATE TABLE IF NOT EXISTS crm.account_projections (
  id UUID NOT NULL, company_code VARCHAR(32) NOT NULL, erp_customer_id UUID NOT NULL, customer_code VARCHAR(50), customer_name VARCHAR(200), status VARCHAR(30), source_version INTEGER,
  last_event_at TIMESTAMPTZ(3) NOT NULL, CONSTRAINT account_projections_pkey PRIMARY KEY (id));
CREATE UNIQUE INDEX IF NOT EXISTS account_projections_company_code_erp_customer_id_key ON crm.account_projections (company_code, erp_customer_id);

CREATE TABLE IF NOT EXISTS crm.external_reference_projections (
  id UUID NOT NULL, company_code VARCHAR(32) NOT NULL, source_system crm."SourceSystem" NOT NULL, reference_type VARCHAR(100) NOT NULL, reference_id VARCHAR(100) NOT NULL,
  erp_customer_id UUID NOT NULL, source_version INTEGER, last_event_at TIMESTAMPTZ(3) NOT NULL, CONSTRAINT external_reference_projections_pkey PRIMARY KEY (id));
CREATE UNIQUE INDEX IF NOT EXISTS external_reference_projections_company_code_source_system_r_key ON crm.external_reference_projections (company_code, source_system, reference_type, reference_id);
CREATE INDEX IF NOT EXISTS external_reference_projections_company_code_erp_customer_id_idx ON crm.external_reference_projections (company_code, erp_customer_id);

CREATE TABLE IF NOT EXISTS crm.timeline_entries (
  id UUID NOT NULL, dedup_key VARCHAR(300) NOT NULL, company_code VARCHAR(32) NOT NULL, erp_customer_id UUID NOT NULL, source_system crm."SourceSystem" NOT NULL, source_type VARCHAR(100) NOT NULL,
  source_id VARCHAR(100) NOT NULL, source_version INTEGER, occurred_at TIMESTAMPTZ(3) NOT NULL, summary VARCHAR(1000) NOT NULL, created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT timeline_entries_pkey PRIMARY KEY (id));
CREATE UNIQUE INDEX IF NOT EXISTS timeline_entries_dedup_key_key ON crm.timeline_entries (dedup_key);
CREATE INDEX IF NOT EXISTS timeline_entries_company_code_erp_customer_id_occurred_at_idx ON crm.timeline_entries (company_code, erp_customer_id, occurred_at);

CREATE TABLE IF NOT EXISTS crm.insights (
  id UUID NOT NULL, company_code VARCHAR(32) NOT NULL, insight_type crm."InsightType" NOT NULL, subject_type VARCHAR(50) NOT NULL, subject_id UUID NOT NULL, input_references JSONB NOT NULL,
  content VARCHAR(5000) NOT NULL, confidence DECIMAL(5,4), model_version VARCHAR(100) NOT NULL, status crm."InsightStatus" NOT NULL DEFAULT 'PROPOSED', reviewed_by VARCHAR(100),
  review_reason VARCHAR(500), generated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP, reviewed_at TIMESTAMPTZ(3), version INTEGER NOT NULL DEFAULT 1, CONSTRAINT insights_pkey PRIMARY KEY (id));
CREATE INDEX IF NOT EXISTS insights_company_code_status_insight_type_idx ON crm.insights (company_code, status, insight_type);

CREATE TABLE IF NOT EXISTS crm.processed_events (
  event_id UUID NOT NULL, event_type VARCHAR(200) NOT NULL, event_source VARCHAR(100) NOT NULL, business_key VARCHAR(200) NOT NULL, payload_hash VARCHAR(64) NOT NULL, source_version INTEGER,
  processed_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP, CONSTRAINT processed_events_pkey PRIMARY KEY (event_id));
CREATE INDEX IF NOT EXISTS processed_events_event_type_processed_at_idx ON crm.processed_events (event_type, processed_at);

CREATE TABLE IF NOT EXISTS crm.outbox (
  id UUID NOT NULL, type VARCHAR(200) NOT NULL, source VARCHAR(100) NOT NULL, time TIMESTAMPTZ(3) NOT NULL, payload JSONB NOT NULL, attempts INTEGER NOT NULL DEFAULT 0,
  created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP, published_at TIMESTAMPTZ(3), archived_at TIMESTAMPTZ(3), CONSTRAINT outbox_pkey PRIMARY KEY (id));
ALTER TABLE crm.outbox ADD COLUMN IF NOT EXISTS archived_at TIMESTAMPTZ;
CREATE INDEX IF NOT EXISTS outbox_published_at_created_at_idx ON crm.outbox (published_at, created_at);
CREATE INDEX IF NOT EXISTS outbox_archived_at_created_at_idx ON crm.outbox (archived_at, created_at);

CREATE TABLE IF NOT EXISTS crm.idempotency_records (
  scope VARCHAR(700) NOT NULL, request_hash VARCHAR(64) NOT NULL, state VARCHAR(20) NOT NULL DEFAULT 'PENDING', status_code INTEGER, response JSONB,
  created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP, expires_at TIMESTAMPTZ(3) NOT NULL, CONSTRAINT idempotency_records_pkey PRIMARY KEY (scope));
CREATE INDEX IF NOT EXISTS idempotency_records_expires_at_idx ON crm.idempotency_records (expires_at);

CREATE TABLE IF NOT EXISTS crm.audit_logs (
  id UUID NOT NULL, actor_id VARCHAR(100) NOT NULL, roles JSONB NOT NULL, action VARCHAR(100) NOT NULL, resource VARCHAR(100) NOT NULL, resource_id VARCHAR(100), company_code VARCHAR(32) NOT NULL,
  reason VARCHAR(2000), before JSONB, after JSONB, trace_id VARCHAR(100), created_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP, CONSTRAINT audit_logs_pkey PRIMARY KEY (id));
CREATE INDEX IF NOT EXISTS audit_logs_company_code_resource_resource_id_created_at_idx ON crm.audit_logs (company_code, resource, resource_id, created_at);

-- 기존 Prisma 생성 테이블은 updated_at에 DEFAULT가 없어 Rust INSERT 시 NOT NULL 위반이 발생할 수 있으므로 멱등 보정한다.
ALTER TABLE crm.leads ALTER COLUMN updated_at SET DEFAULT CURRENT_TIMESTAMP;
ALTER TABLE crm.contacts ALTER COLUMN updated_at SET DEFAULT CURRENT_TIMESTAMP;
ALTER TABLE crm.opportunities ALTER COLUMN updated_at SET DEFAULT CURRENT_TIMESTAMP;
ALTER TABLE crm.service_requests ALTER COLUMN updated_at SET DEFAULT CURRENT_TIMESTAMP;
ALTER TABLE crm.customer_claims ALTER COLUMN updated_at SET DEFAULT CURRENT_TIMESTAMP;
