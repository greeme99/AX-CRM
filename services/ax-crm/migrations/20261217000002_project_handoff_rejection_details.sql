-- ERP Handoff 거절 결과를 Quote 유무와 무관하게 상관관계 원장에 보존한다.
ALTER TABLE crm.external_handoffs
  ADD COLUMN IF NOT EXISTS rejection_code VARCHAR(100),
  ADD COLUMN IF NOT EXISTS rejection_reason VARCHAR(2000);
