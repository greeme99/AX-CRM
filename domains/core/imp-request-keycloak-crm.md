# Keycloak 설정 요청서 — AX-CRM 클라이언트·역할·데이터 범위 속성 (초안)

| 항목 | 내용 |
|---|---|
| 요청 번호 | CRM-IMP-REQ-002 |
| 요청일 | 2026-12-10 |
| 수신 | AX-IMP Keycloak realm 관리 담당 |
| 요청자 | AX-CRM (사용자 결정 2026-12-10, PRD v2.1 13장 D1·D3 "권장안대로 진행") |
| 대상 | realm `ax-enterprise` 클라이언트·역할 시드, 사용자 속성, 토큰 매퍼 |
| 상태 | 초안. 사용자 검토 후 IMP 담당에 전달 |

- 용어: PKCE(브라우저 앱용 OAuth 로그인 방식, 클라이언트 비밀 없음), 토큰 매퍼(사용자 속성을 JWT 클레임으로 넣는 Keycloak 설정), 클레임(JWT 안의 필드)

## 1. 요약

| # | 요청 | 필요한 시점 | 막는 작업 |
|---|---|---|---|
| R1 | `ax-crm-web` 공개 클라이언트(PKCE) 등록 | 즉시 | Phase 0 T5 실 Keycloak E2E |
| R2 | `crm:*` 7개 역할 시드와 기존 토큰 `roles` 클레임 포함 확인 | 즉시 | Phase 0 T5 |
| R3 | 사용자 속성 `sales_org`·`business_unit` 및 토큰 매퍼 | Phase 1 착수 전 | Phase 1 데이터 범위 RBAC |

## 2. 상세

### R1. 클라이언트 `ax-crm-web`

| 설정 | 값 |
|---|---|
| Client type | OpenID Connect, Public (Client authentication OFF) |
| Flow | Standard flow만 ON, PKCE method `S256` 강제. Direct access grants OFF |
| Valid redirect URIs | `http://localhost:3003/crm.html`, `http://localhost:3010/crm.html` |
| Valid post logout redirect URIs | 위와 동일 |
| Web origins | `http://localhost:3003`, `http://localhost:3010` |
| Audience | 토큰 `aud`에 `ax-crm-web` 포함 (Audience 매퍼). CRM 서버는 운영에서 `OIDC_AUDIENCE=ax-crm-web`으로 검증한다 |

### R2. 역할 시드

- 역할: `crm:sales-representative`, `crm:sales-manager`, `crm:service-agent`, `crm:service-manager`, `crm:viewer`, `crm:operator`, `crm:admin`
  - ※ 역할 이름은 기존 NestJS 가드 기준이며, 시드 전에 IMP 쪽 정의와 대조가 필요하다
- 토큰 클레임: 기존 AX-EP 규칙대로 최상위 `roles` 배열과 `company_code` 문자열에 포함. (CRM 서버 `auth.rs`가 이 두 클레임을 읽는다)
- 검증용 테스트 사용자: 역할별 1명씩, `company_code=1000`. 비밀번호는 IMP 쪽 관리값을 쓰고 문서에 적지 않는다

### R3. 데이터 범위 속성 (Phase 1)

| 사용자 속성 | 형식 | 예시 | 토큰 클레임 |
|---|---|---|---|
| `sales_org` | 다중값 문자열 | `KR01`, `VN01` | `sales_org` (배열) |
| `business_unit` | 다중값 문자열 | `AUTO`, `ELEC` | `business_unit` (배열) |

- 전사 범위: 값 `*`. `crm:admin`·`platform:admin`도 전사로 취급한다
- 속성이 없는 사용자: CRM은 **접근 거부**(기본 거부)로 처리한다. 전사 조회로 해석하지 않는다
- 코드 목록(거점·사업부 코드)의 원천: MDM 조직 코드와 맞추는 방안을 IMP 담당이 회신해 주기 바란다
- 다른 모듈(ERP·SCM 등)도 같은 클레임을 쓸 수 있도록 realm 공통 Client scope로 만드는 것을 권장한다
- 다중값 표현(배열)과 `*` 규칙은 PRD v2.1 13장 D5로 사용자 최종 확인 중이다

## 3. 영향

| 대상 | 영향 |
|---|---|
| 기존 클라이언트·사용자 | 변경 없음 (클라이언트·역할 추가와 속성 추가만) |
| AX-CRM | R1·R2 반영 후 T5 E2E 실행, R3 반영 후 Phase 1 행 필터 구현 |
| 타 모듈 | R3을 공통 Client scope로 만들면 선택적으로 재사용 가능 |

## 4. 회신 요청

1. R1·R2 반영 일정과 realm export(또는 seed 파일 경로)
2. R3 코드 체계와 공통 Client scope 여부
3. 회신 전에는 AX-CRM이 Keycloak seed 파일을 수정하지 않는다
