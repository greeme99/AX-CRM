-- Quote 초안 제출·본사 승인 상태를 추가한다. ERP 수주 생성은 별도 Handoff에서 수행한다.
ALTER TABLE crm.partner_quotes DROP CONSTRAINT IF EXISTS partner_quotes_status_check;
ALTER TABLE crm.partner_quotes ADD CONSTRAINT partner_quotes_status_check CHECK (status IN ('DRAFT','SUBMITTED','APPROVED','REJECTED'));
