-- Keycloak JWT 클레임(name, preferred_username, email)을 캐싱해 타 사용자 실명을 표시한다.
CREATE TABLE IF NOT EXISTS crm.user_profiles (
  company_code VARCHAR(32) NOT NULL,
  user_id VARCHAR(100) NOT NULL,
  display_name VARCHAR(200),
  email VARCHAR(320),
  updated_at TIMESTAMPTZ(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT user_profiles_pkey PRIMARY KEY (company_code, user_id)
);
