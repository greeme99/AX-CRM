# AX-CRM API E2E 시나리오

실제 Keycloak 대신 임시 JWKS 서버로 서명한 토큰을 써서, 일회성 PostgreSQL에 대해 75개 API 시나리오를 실행한다. 토큰 기본 데이터 범위는 `sales_org_codes=["KR01"]`이며, 시나리오 시작 시 테스트 거래처를 KR01 계층에 시드한다.

1. 일회성 DB를 띄운다 (값은 로컬 테스트 전용으로 직접 정한다)
2. `python tests/e2e/jwks.py tests/e2e` 실행 (127.0.0.1:18081, 역할별 토큰 `*.tok` 생성)
3. 서비스 실행 `DATABASE_URL=<일회성 DB URL> OIDC_ISSUER=http://127.0.0.1:18081/realms/test PORT=14060 WEB_PORT=13003 OUTBOX_TRANSPORT=shadow cargo run`
4. `bash tests/e2e/run.sh` → `RESULT pass=75 fail=0`

생성되는 `*.tok`, `body.json`, `utf8.json`은 커밋하지 않는다.

## 로컬 포털 확인 (로컬 전용)

`bash tests/e2e/portal-local.sh`는 일회성 Postgres(기본 포트 25471, `PG_PORT`로 변경) + 임시 OIDC(`jwks.py`, 127.0.0.1:18081) + CRM 서비스를 띄우고 e2e 시나리오와 MDM 거래처 이벤트로 데이터를 채운다(`SEED=0`이면 생략).

- 포털: `http://localhost:13003/crm.html` → [Keycloak으로 로그인] → 임시 OIDC 화면에서 사용자(역할) 선택.
- 포털 사본에만 `window.AX_OIDC_ISSUER`를 주입하므로 저장소 포털 코드는 바뀌지 않는다. 다른 사용자로 바꾸려면 쿼리가 다른 주소(예: `crm.html?u=2`)로 새로 연 뒤 다시 로그인한다.
- 임시 OIDC는 PKCE·client 검증을 하지 않고 로컬 주소로만 되돌려 보낸다. 운영·공유 환경에서 쓰지 않는다.
- Ctrl+C(또는 TERM)로 종료하면 컨테이너·프로세스·포털 사본을 정리한다.
