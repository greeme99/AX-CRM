# AX-CRM API E2E 시나리오

실제 Keycloak 대신 임시 JWKS 서버로 서명한 토큰을 써서, 일회성 PostgreSQL에 대해 75개 API 시나리오를 실행한다. 토큰 기본 데이터 범위는 `sales_org_codes=["KR01"]`이며, 시나리오 시작 시 테스트 거래처를 KR01 계층에 시드한다.

1. 일회성 DB를 띄운다 (값은 로컬 테스트 전용으로 직접 정한다)
2. `python tests/e2e/jwks.py tests/e2e` 실행 (127.0.0.1:18081, 역할별 토큰 `*.tok` 생성)
3. 서비스 실행 `DATABASE_URL=<일회성 DB URL> OIDC_ISSUER=http://127.0.0.1:18081/realms/test PORT=14060 WEB_PORT=13003 OUTBOX_TRANSPORT=shadow cargo run`
4. `bash tests/e2e/run.sh` → `RESULT pass=75 fail=0`

생성되는 `*.tok`, `body.json`, `utf8.json`은 커밋하지 않는다.
