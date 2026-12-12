-- ERP Sales Order 거절 사유를 PRM Quote Projection에 보관한다.
ALTER TABLE crm.partner_quotes ADD COLUMN IF NOT EXISTS order_rejection_code VARCHAR(100);
ALTER TABLE crm.partner_quotes ADD COLUMN IF NOT EXISTS order_rejection_reason VARCHAR(2000);
