# IMP 변경 요청서 — AX-CRM Keycloak 클라이언트·역할·데이터 범위 속성, 공용 event-schema (초안)

| 항목 | 내용 |
|---|---|
| 요청 번호 | CRM-IMP-REQ-002 |
| 요청일 | 2026-12-10 |
| 수신 | AX-IMP Keycloak realm·공용 event-schema 관리 담당 |
| 요청자 | AX-CRM (사용자 확정 결정 2026-12-10, `crm-prd-v2.md` 13장 D1·D2·D3·D5·D7) |
| 대상 | realm `ax-enterprise` 클라이언트·역할·사용자 속성·토큰 매퍼, `packages/event-schema/src/crm-events.ts` |
| 상태 | 초안. 사용자 검토 후 IMP 담당에 전달 (D7). AX-CRM은 realm 파일과 공용 스키마를 직접 수정하지 않는다 |

- 용어: PKCE(브라우저 앱용 OAuth 로그인 방식, 클라이언트 비밀 없음), 토큰 매퍼(사용자 속성을 JWT 클레임으로 넣는 Keycloak 설정), 클레임(JWT 안의 필드)
- 근거 파일(읽기만 함): `AX-Platform/platform/infra/keycloak/realm-export/ax-enterprise-realm.json`, `AX-Platform/platform/packages/event-schema/src/crm-events.ts`

## 1. 요약

| # | 요청 | 현재 상태 (근거 파일 확인) | 필요한 시점 | 막는 작업 |
|---|---|---|---|---|
| R1 | `ax-crm-web` 공개 클라이언트(PKCE) 등록 | realm에 CRM 클라이언트 없음 | 즉시 | Phase 0 T5 실 Keycloak E2E (D1 완료 조건) |
| R2 | `crm:*` 9개 역할 시드 | realm 역할에 `crm:*` 없음 (`platform:*`, `mes:*`, `mdm:*`, `portal-*`만 존재) | 즉시 | Phase 0 T5 |
| R3 | 다중값 속성 `sales_org_codes`·`business_unit_codes`와 토큰 매퍼 | `ax-claims` 스코프에 `company_code`·`plant_codes`·`sensitivity_clearance`·`roles` 매퍼만 존재 | Phase 1 착수 전 | Phase 1 데이터 범위 RBAC |
| R4 | `ErpHandoffRequestedPayload`에 `handoffType`·`erpCustomerId` 추가 | 현재 필드: `handoffId`, `opportunityId`, `companyCode`, `customerRef?`, `requestedAt` | Phase 3 착수 전 (가능하면 Phase 0 PR과 함께) | ERP 수신 계약 정합 (D2) |

## 2. 상세

### R1. 클라이언트 `ax-crm-web`

| 설정 | 값 |
|---|---|
| Client type | OpenID Connect, Public (Client authentication OFF) |
| Flow | Standard flow만 ON, PKCE method `S256` 강제. Direct access grants OFF |
| Valid redirect URIs | `http://localhost:3003/crm.html`, `http://localhost:3010/crm.html` |
| Valid post logout redirect URIs | 위와 동일 |
| Web origins | `http://localhost:3003`, `http://localhost:3010` |
| Default client scopes | realm 기본(`email`, `profile`, `roles`, `web-origins`, `ax-claims`) 그대로 |
| Audience | 토큰 `aud`에 `ax-crm-web` 포함 (Audience 매퍼). CRM 서버는 운영(`APP_ENV=production`)에서 `OIDC_AUDIENCE`가 없으면 기동하지 않는다 |

### R2. 역할 시드 (realm role 9개)

| 역할 | 용도 (CRM 서버 `auth.rs`·`sales.rs`·`service.rs` 기준) |
|---|---|
| `crm:viewer` | 조회 최소 등급 |
| `crm:operator` | 일반 쓰기 최소 등급 |
| `crm:supervisor` | operator 상위 등급 |
| `crm:admin` | 최상위 등급, 이벤트 수신·Outbox 릴레이, 전사 데이터 범위(D3) |
| `crm:sales-representative` | 리드·영업기회·담당자 작성 |
| `crm:sales-manager` | 영업 작성 + 관리자 전용 영업 작업(단계 변경·ERP 인계 등) |
| `crm:service-agent` | 서비스 요청·클레임 처리, 담당자 작성 |
| `crm:service-manager` | 서비스 처리 + 관리자 전용 작업, 클레임 QMS 이관 |
| `crm:quality-liaison` | 클레임 QMS 이관 |

- 토큰 클레임: 기존 `ax-claims` 스코프의 `roles` 배열에 포함되면 된다 (추가 매퍼 불필요). `company_code`도 기존 매퍼를 그대로 쓴다
- 기존 역할 `platform:executive`는 CRM에서 전사 조회 범위로 쓴다(D3). 변경 요청은 없다
- 검증용 테스트 사용자: 역할별 1명, `company_code` 1개 회사. 비밀번호는 IMP 관리값을 쓰고 문서에 적지 않는다

### R3. 데이터 범위 속성 (D3·D5)

기존 `plant_codes` 매퍼와 같은 형식으로 `ax-claims` 스코프에 매퍼 두 개를 추가해 주기 바란다.

| 사용자 속성 | 예시 값 | 매퍼 설정 (현재 `plant_codes`와 동일) |
|---|---|---|
| `sales_org_codes` | `KR01`, `VN01` | `oidc-usermodel-attribute-mapper`, `claim.name=sales_org_codes`, `jsonType.label=String`, `multivalued=true`, `access.token.claim=true` |
| `business_unit_codes` | `AUTO`, `ELEC` | 위와 같음, `claim.name=business_unit_codes` |

- 전사 범위는 속성 값이 아니라 역할(`platform:executive`, `crm:admin`)로 부여한다. `*` 같은 와일드카드 값은 쓰지 않는다
- 속성이 없는 사용자: CRM은 기본 거부한다(목록 빈 결과, 단건 404). `company_code` 경계는 항상 적용한다
- 코드 체계(거점·사업부 코드)의 원천을 MDM 조직 코드와 맞추는 방안을 회신해 주기 바란다
- 같은 스코프에 두면 ERP·SCM 등 다른 모듈도 같은 클레임을 쓸 수 있다

### R4. 공용 event-schema `crm-events.ts` (D2)

`com.ax.crm.erp-handoff.requested.v1`의 `ErpHandoffRequestedPayload`에 아래 필드를 추가해 주기 바란다.

| 필드 | 형식 | 값 | 이유 |
|---|---|---|---|
| `handoffType` | 문자열 리터럴 | `"SALES_ORDER"` | D2로 견적(QUOTATION) 인계를 폐지하고 수주만 인계한다. 값을 명시해 ERP가 인계 종류를 구분한다 |
| `erpCustomerId` | UUID 문자열 | ERP 고객 ID | CRM은 이미 이 값을 발행한다(`domains/core/contracts/crm-event-proposals.yaml`). 현재 공용 스키마에는 `customerRef?`만 있다 |

- 기존 필드는 유지하고 추가만 하므로 하위 호환이다
- 견적 버전·승인·공식 견적번호는 CRM이 소유하므로 ERP 견적 이벤트·API 신설은 요청하지 않는다

## 3. 영향

| 대상 | 영향 |
|---|---|
| 기존 클라이언트·사용자 | 변경 없음 (클라이언트·역할·매퍼·필드 추가만) |
| AX-CRM | R1·R2 반영 후 T5 E2E, R3 반영 후 Phase 1 행 필터, R4 반영 후 제안 계약을 공용 스키마로 대체 |
| ERP | R4 반영 시 `handoffType`으로 수주 인계를 식별 (현재도 SALES_ORDER만 수신) |
| 타 모듈 | R3 클레임을 선택적으로 재사용 가능 |

## 4. 회신 요청

1. R1·R2 반영 일정과 realm export(또는 seed 파일 경로)
2. R3 코드 체계(MDM 조직 코드 연계 여부)
3. R4 반영 버전
4. 회신 전에는 AX-CRM이 Keycloak seed 파일·공용 event-schema를 수정하지 않는다

## 5. 2026-12-11 후속 요청 — Phase 1-A·T5 착수 조건

| 수신 | 요청 사항 | 완료 증적 | 차단 작업 |
|---|---|---|---|
| AX-IMP / Keycloak 담당 | R1 `ax-crm-web` PKCE 클라이언트 등록 | realm 설정 또는 seed 반영 회신, redirect·audience 확인 | T5 실 PKCE 로그인 |
| AX-IMP / Keycloak 담당 | R2 `crm:*` 9개 역할 및 검증 사용자 시드 | 역할 목록·테스트 사용자 company scope 회신 | T5 401/403·업무 E2E |
| AX-IMP / Keycloak 담당 | R3 `sales_org_codes`·`business_unit_codes` 다중값 매퍼 반영 | 실제 JWT 디코드 결과에 두 배열과 `company_code` 존재 | Phase 1 교차 거점 침투 테스트 |
| AX-Platform 담당 | 사용자 승인된 `ax-common.js` 로그아웃 `id_token_hint` 전달 변경 반영 | 공용 패키지 커밋 또는 반영 버전 | T5 로그아웃·SSO 회귀 검증 |
| AX-EP 운영 담당 | 공유 PostgreSQL에 CRM migration 실행 및 T5 접속 정보 제공 | migration 성공 로그와 비밀값 없는 접속 대상·포트 | 공유 DB 관통 E2E |

- AX-CRM은 realm export, 공용 패키지, AX-EP 실행 스크립트와 공유 DB를 직접 수정하지 않는다.
- R3 반영 전에도 AX-CRM 단위 테스트는 실행 가능하지만, 범위 클레임이 없는 실제 토큰의 기본 거부와 교차 거점 침투 테스트는 R3 반영 후에만 관통 검증할 수 있다.

## 6. 2026-12-12 GitHub 동기화 확인 결과

AX-Platform·AX-IMP 원격 저장소를 fetch한 뒤 AX-CRM 계약과 대조했다. fetch만 수행했으며, 사용자 미커밋 변경이 있는 외부 저장소에는 pull·merge를 수행하지 않았다.

| 요청 | 원격 확인 결과 | 현재 판정 | 다음 증적 |
|---|---|---|---|
| R1 `ax-crm-web` PKCE client | AX-Platform `seed-web-sso-clients.sh`와 `sync-sso-local.ps1`에 client 항목 존재 | seed 반영, Keycloak 실행 검증 대기 | 실제 realm client 설정·redirect·audience 확인 |
| R2 `crm:*` 역할·검증 사용자 | AX-IMP 원격에 역할 seed 반영 증적 없음 | 미반영 | 9개 역할과 company scope 사용자 목록 회신 |
| R3 범위 claim mapper | AX-IMP/AX-Platform 원격에서 `sales_org_codes`, `business_unit_codes` mapper 증적 없음 | 미반영 | 실제 JWT에 두 배열과 `company_code` 포함 확인 |
| R4 공용 CRM Event Schema | AX-Platform `@ax/event-schema` 0.9.0에 `erpCustomerId`, `handoffType` 필드 존재 | 부분 반영 | `handoffType=SALES_ORDER` 필수 여부를 CRM 계약과 정합화 |

R4는 공용 스키마가 `handoffType`을 선택값으로 두고 `QUOTATION`도 허용하는 반면, CRM 정본 계약은 신규 요청을 `SALES_ORDER`만 허용한다. 두 계약의 허용 범위를 AX-Platform Event Catalog 담당자가 확정해야 한다.
