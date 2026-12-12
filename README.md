# AX-CRM

AX-EP(제조 통합 플랫폼)의 고객관계관리 모듈입니다. 리드·영업기회·고객 정보·서비스 요청·고객 클레임·영업 분석을 다루고, ERP·QMS·MDM 등 유관 모듈과 이벤트로 연동합니다.

HRP·IMP·AMP와 같은 방식으로 **Rust(axum)** 서비스로 전환하는 중이며, 기존 NestJS CRM(`apps/crm`)을 대체합니다.

## 현재 상태 (2026-12-11)

| 구분 | 상태 |
|---|---|
| Phase 0 (Rust 전환) | API 34종·이벤트 연동·포털 화면 구현 완료, 실 Keycloak E2E(T5) 대기 |
| 검증 | 단위 테스트 18건, E2E 60건 통과 (임시 DB + 임시 JWKS) |
| 선행 조건 | IMP에 Keycloak `ax-crm-web` 클라이언트·`crm:*` 역할·거점/사업부 속성 등록 요청 |
| 다음 단계 | Phase 1 거래처 계층·데이터 범위 권한 → Phase 2 멀티 파이프라인 → Phase 3 견적·물량예측 → Phase 4 ERP 실적·경영진 대시보드 |

## 구성

```
services/ax-crm/        Rust 서비스 (API :4060, 포털 :3003)
  src/                  main · auth · idempotency · sales · service · integration · policy
  migrations/           PostgreSQL 스키마 crm (sqlx)
  tests/e2e/            API 시나리오 (run.sh, 임시 JWKS)
portal/                 정적 포털 화면 (crm.html, crm-app.js, crm-sso.js)
domains/core/           PRD·개발 계획·계약·요청서
  crm-prd-v2.md         PRD v2.3 (PRM 통합·결정 D1~D7 반영)
  development-plan.md   통합 개발 계획
  rust-migration-plan.md  Rust 전환 계획과 진행 상태(T1~T6)
  prm-integration-plan.md PRM 통합 개발 계획(Deal Registration·파트너 연계)
  erp-prm-support-requirements.md ERP 지원 요구서(PRM Quote·Sales Order 연계)
  contracts/            OpenAPI, 이벤트 제안
  imp-request-keycloak-crm.md  IMP 요청서 (R1~R4)
```

## 주요 결정

- **견적**: CRM이 버전·승인을 소유하고, ERP에는 수주(`SALES_ORDER`)만 인계합니다.
- **데이터 범위**: Keycloak 다중값 속성 `sales_org_codes`, `business_unit_codes`로 정하고, 전사 범위는 `platform:executive`, `crm:admin` 역할에만 줍니다. 범위 정보가 없는 토큰은 거부합니다.
- **통화**: 기준 KRW, 보조 USD, 환율은 CRM 관리자가 입력합니다.
- **경계**: 거래처·품목 원장은 MDM/ERP가 소유하고, CRM은 리드·영업기회·견적 이력·예측·활동만 소유합니다.

## 실행

필요한 것: Rust stable, PostgreSQL, Keycloak(realm `ax-enterprise`, 기본 `http://localhost:8081`).

```bash
cd services/ax-crm
DATABASE_URL=<PostgreSQL URL> cargo run --release
```

- API `http://localhost:4060/api/v1`, 상태 확인 `/health`, `/health/ready`
- 포털 `http://localhost:3003/crm.html` (공통 `ax-common.js`는 `http://localhost:3010`에서 로드)
- 기동 시 마이그레이션을 자동 적용합니다.

### 환경 변수

| 이름 | 기본값 | 설명 |
|---|---|---|
| `DATABASE_URL` | (필수) | PostgreSQL 접속 URL |
| `PORT` / `WEB_PORT` | 4060 / 3003 | API / 포털 포트 |
| `OIDC_ISSUER` | `http://localhost:8081/realms/ax-enterprise` | 토큰 발급자 |
| `OIDC_AUDIENCE` | 없음 | 토큰 대상. `APP_ENV=production`이면 필수 |
| `CORS_ORIGINS` | `http://localhost:3003,http://localhost:3010` | 허용 출처 |
| `OUTBOX_TRANSPORT` | `log` | `log`(기록만) 또는 `shadow`(수동 릴레이 API 허용). Archive 전송은 아래 ARCHIVE_* 설정으로 켭니다 |
| `OUTBOX_RELAY_INTERVAL_MS` | 2000 | Outbox 전송 주기(최소 500) |
| `EVENT_RELAY_MAP` | 없음 | 이벤트 유형별 HTTP 전달 URL(JSON). 설정하면 해당 유형의 미발행 Outbox를 주기적으로 전달합니다. 형식은 `domains/core/contracts/r3-consumer-endpoint-contract-draft.md` 참고 |
| `INTERNAL_EVENT_SECRET` | 없음 | 내부 이벤트 수신 인증 및 릴레이 전송 헤더(`X-Internal-Event-Secret`). 릴레이에 필수 |
| `ARCHIVE_URL`, `ARCHIVE_TOKEN_URL`, `ARCHIVE_CLIENT_ID`, `ARCHIVE_CLIENT_SECRET` | 없음 | Event Archive 전송 설정. 네 값을 모두 주거나 모두 비웁니다 |
| `AI_MODE` | `mock` | 인사이트 생성 방식 |
| `PORTAL_DIR` | `../../portal` | 포털 정적 파일 위치 |

비밀값은 저장소에 두지 않습니다(STD-AUTH-05).

## 테스트

```bash
cd services/ax-crm
cargo test                 # 단위 테스트
cargo clippy               # 정적 검사
```

API 시나리오 E2E는 [services/ax-crm/tests/e2e/README.md](services/ax-crm/tests/e2e/README.md)를 따릅니다.

## 공통 규칙

AX-EP-STD-001(`AX-Platform/platform/apps/all-in-one-portal/dev-standards.md`)을 따릅니다.

- 화면: STD-UI-00~09 (헤더·탭바 색과 높이, 최근 메뉴, AX-EP 버튼, 집 아이콘, 공통 사용자 메뉴, 알림 벨). 점검 결과는 `domains/core/ui-checklist-evidence.md`에 있습니다.
- 인증: Keycloak 전용, PKCE, scope `openid email profile ax-claims`.
- 연동: OpenAPI 계약, CloudEvents, Outbox 방식.

Rust 적용과 규칙집 CRM 행 갱신은 `domains/core/std-amendment-request-rust.md`로 IMP에 요청했습니다.
