-- MDM 거래처 이벤트와 ERP 고객 이벤트는 버전 체계가 달라 원천별로 역순 방어 버전을 분리한다.
ALTER TABLE crm.account_projections ADD COLUMN IF NOT EXISTS mdm_source_version INTEGER;
