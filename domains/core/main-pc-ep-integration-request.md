# AX-CRM 메인 PC 통합 실행 요구서

| 항목 | 내용 |
|---|---|
| 요청 번호 | CRM-EP-REQ-003 |
| 요청일 | 2026-12-12 |
| 요청자 | AX-CRM |
| 대상 환경 | 메인 PC의 AX-EP Portal·AX-Platform·AX-IMP·Keycloak·공유 PostgreSQL·ERP·QMS·Archive |
| 목적 | AX-CRM을 실제 AX-EP 공통 인증·연계·운영 환경에서 T5 관통 검증 가능한 상태로 전환 |
| AX-CRM 현재 상태 | Rust API/Web 구현 완료, 단위 테스트 26/26 통과, 외부 환경 검증 대기 |

## 1. 실행 순서

| 순서 | 담당 | 우선순위 | 완료 조건 |
|---|---|---|---|
| 1 | AX-IMP·Keycloak | P0 | `ax-crm-web`, `crm:*` 역할, 범위 클레임, 검증 사용자 반영 |
| 2 | AX-Platform·Portal | P0 | 공통 로그아웃·UI 변경 커밋 및 CRM 공통 셸 런타임 확인 |
| 3 | AX-EP 운영 | P0 | 공유 PostgreSQL migration과 서비스 기동 환경 제공 |
| 4 | ERP·QMS·Archive | P1 | CRM Event 수신·회신·보관 엔드포인트와 secret 설정 확인 |
| 5 | AX-CRM·통합 담당 | P1 | 실제 PKCE·업무·권한·재처리 관통 E2E 실행 및 결과 회신 |

## 2. AX-IMP·Keycloak 요청

### 2.1 CRM 클라이언트

AX-Platform 원격 seed에는 아래 항목이 확인되었으므로 메인 PC Keycloak realm에 실제 반영하고 결과를 회신해 달라.

| 설정 | 기준값 |
|---|---|
| Client ID | `ax-crm-web` |
| Client type | Public OIDC client |
| Flow | Authorization Code + PKCE S256 |
| Redirect URI | `http://localhost:3003/crm.html`, `http://localhost:3010/crm.html` |
| Web origins | `http://localhost:3003`, `http://localhost:3010` |
| Scope | `openid email profile ax-claims` |
| Audience | `ax-crm-web` |

완료 증적은 realm 반영 버전, redirect·origin 목록, audience 확인 결과이며 client secret이나 사용자 비밀번호는 요구서에 기록하지 않는다.

### 2.2 CRM 역할

아래 10개 realm 역할과 역할별 검증 사용자를 생성한다. 검증 사용자는 최소 하나의 `company_code`를 가져야 하며 비밀번호는 별도 보안 채널로 전달한다.

`crm:viewer`, `crm:operator`, `crm:supervisor`, `crm:admin`, `crm:partner-sales`, `crm:sales-representative`, `crm:sales-manager`, `crm:service-agent`, `crm:service-manager`, `crm:quality-liaison`

완료 증적은 역할 목록, 사용자별 역할, 사용자별 company scope이며 비밀번호·토큰 원문은 제출하지 않는다.

### 2.3 JWT 범위 클레임

`ax-claims` scope에 다음 다중값 mapper를 추가한다.

| Claim | 형식 | 예시 |
|---|---|---|
| `company_code` | String | `C100` |
| `sales_org_codes` | String array | `KR01`, `VN01` |
| `business_unit_codes` | String array | `AUTO`, `ELEC` |
| `roles` | String array | `crm:viewer` |

완료 증적은 검증 사용자의 JWT를 비밀값 없이 필요한 claim 이름과 배열 값만 마스킹해 제시하는 것이다. 범위가 없는 일반 사용자는 CRM에서 기본 거부되어야 하며 `platform:executive`와 `crm:admin`만 전사 범위를 가져야 한다.

## 3. AX-Platform·Portal 요청

### 3.1 공통 로그아웃

AX-Platform 작업 트리에 있는 `ax-common.js`의 `id_token_hint` 전달 변경을 검토·커밋하고, `AX_LOGOUT`이 반환한 모듈별 token hint와 client ID로 Keycloak 단일 로그아웃이 수행되는지 확인한다.

완료 증적은 공통 파일 커밋 ID, 반영 버전, CRM에서 로그아웃 후 복귀한 URL과 Keycloak 세션 종료 결과다.

### 3.2 공통 UI

AX-CRM이 `http://localhost:3010/ax-common.js`를 로드하는지와 다음 항목을 메인 Portal에서 런타임 확인한다.

- AX-EP 이동 버튼과 최근 접속 메뉴 5개 공유.
- 공통 사용자 메뉴와 단일 로그아웃.
- 사이드바 접기·폭 조절 상태 공유.
- 공지·알람 센터와 `AX_NOTIFICATIONS` 갱신.
- 로그인 후 CRM 사용자 이름·역할 표시.

공통 CSS의 변경은 AX-Platform 소유자가 커밋한다. AX-CRM은 Platform 저장소를 직접 수정하지 않는다.

### 3.3 Event Schema 정합성

AX-Platform `@ax/event-schema` 0.9.0에는 `erpCustomerId`와 `handoffType`이 반영되어 있다. 다만 공용 타입이 `handoffType` 선택값과 `QUOTATION`을 허용하고 CRM 정본은 신규 요청을 `SALES_ORDER`만 허용하므로, Event Catalog 담당자가 다음 중 하나를 확정한다.

1. 공용 CRM Handoff 계약을 `SALES_ORDER` 필수로 변경.
2. CRM 정본의 호환성 규칙을 공용 계약에 맞춰 명시.

결정 전에는 CRM의 `SALES_ORDER` 제한을 완화하지 않는다.

## 4. AX-EP 운영 요청

### 4.1 공유 서비스

메인 PC에서 다음 서비스와 포트를 기동하고 외부 접근 가능한 로컬 주소를 회신한다.

| 서비스 | 포트 |
|---|---:|
| AX-EP Portal | 3010 |
| AX-CRM Web | 3003 |
| AX-CRM API | 4060 |
| Keycloak | 8081 |
| PostgreSQL | 15432 |
| ERP API | 4020 |
| QMS API | 4070 |
| Event Archive | 4050 |

### 4.2 CRM DB

CRM migration을 공유 PostgreSQL의 `crm` schema에 실행한다. 실행 결과에는 migration 목록과 성공 여부만 포함하고 접속 문자열·비밀번호는 포함하지 않는다.

### 4.3 실행 환경

AX-CRM에 다음 운영 설정을 주입한다.

- `DATABASE_URL`
- `OIDC_ISSUER`
- `OIDC_AUDIENCE=ax-crm-web`
- `OIDC_JWKS_URL`
- `INTERNAL_EVENT_SECRET`
- ERP·QMS·Archive relay URL

운영 모드에서 audience가 없으면 CRM이 기동하지 않아야 한다. secret은 환경변수나 보안 저장소로만 제공한다.

## 5. ERP·QMS·Archive 요청

- ERP는 `com.ax.crm.erp-handoff.requested.v1`를 수신하고 `com.ax.erp.crm-handoff.completed.v1`로 회신한다.
- QMS는 `com.ax.crm.customer-claim.received.v1`를 수신하고 CRM Claim ID와 QMS correlation ID를 보존한다.
- ERP·QMS 소비자는 CloudEvents `id` 기준 중복 수신을 멱등 처리한다.
- Archive는 업무 소비자로 집계하지 않고 Outbox 보관 대상으로만 처리한다.
- HTTP 전달은 `X-Internal-Event-Secret`을 사용하며 secret 원문은 로그에 남기지 않는다.

완료 증적은 소비자 endpoint health, 신규 Event 수신 1건, 동일 Event 재전송 결과, CRM Inbox·Outbox 상태, Archive 보관 결과다.

## 6. T5 관통 검증

모든 선행 조건 반영 후 아래 순서로 실행한다.

1. Portal에서 Keycloak PKCE 로그인.
2. CRM에서 viewer·sales·service 역할별 401/403 확인.
3. Lead 생성 → QUALIFIED → Opportunity WON.
4. `SALES_ORDER` Handoff → ERP 수신 → 완료 회신.
5. Customer Claim 생성 → QMS 이관 → QMS 상태 회신 → Claim 종결.
6. 동일 Event 재전송과 Outbox relay 재시도 확인.
7. 다른 `company_code`, sales org, business unit 접근 차단 확인.
8. 로그아웃 후 Portal 세션과 Keycloak 세션 종료 확인.

최종 회신 형식은 다음 항목을 포함한다.

| 항목 | 결과 |
|---|---|
| 실행 시각 | ISO 8601 |
| 대상 commit 또는 image | 식별자 |
| 테스트 결과 | `RESULT pass=N fail=0` |
| Keycloak | client·역할·claim 확인 |
| PostgreSQL | migration 성공 |
| ERP/QMS | 수신·회신·멱등 결과 |
| Archive | 보관 결과 |
| 미해결 | 담당자와 다음 조치 |

## 7. 소유권과 금지사항

- AX-CRM은 AX-Platform `packages`, Keycloak realm export, AX-EP 실행 스크립트, 공유 PostgreSQL, ERP·QMS·Archive 원본을 직접 수정하지 않는다.
- 비밀번호·토큰·client secret·내부 event secret을 GitHub Issue, 문서, 로그, commit에 기록하지 않는다.
- 실제 T5가 완료되기 전에는 통합 완료나 AUTH-01 완료로 표시하지 않는다.
