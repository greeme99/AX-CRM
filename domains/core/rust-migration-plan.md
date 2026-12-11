# AX-CRM Rust 전환 분석 및 개발 계획 (초안, 승인 대기)

- 작성일 2026-12-10
- 상태 분석·준비 완료, 코드 수정 전 사용자 승인 대기
- 기준 문서 AX-EP-STD-001 v1.4(`AX-Platform/platform/apps/all-in-one-portal/dev-standards.md`), EDP-SPEC-028 v1.2(`Project_document/28_*`), CRM `domains/core/context.md`, `contracts/openapi.yaml`

## 1. 결론 요약

1. 현재 CRM UI(`AX-Platform/platform/apps/crm-web`, Next.js 3003)는 **그대로 사용할 수 없다.** 화면 1개짜리 개발용 Workbench이고 메뉴가 동작하지 않으며 인증·공통 UI 규칙 다수를 어긴다.
2. 반면 **업무 자산은 재사용 가치가 높다.** OpenAPI 34개 Operation, 상태전이 정책, Prisma 스키마(`crm` 스키마 약 20개 모델), CloudEvents 카탈로그 등록분은 Rust 구현의 입력 계약으로 그대로 쓴다.
3. HRP 방식(Axum 단일 서비스 + 정적 HTML 포털 + Keycloak JWKS 검증)을 따르되, HRP 자체에 있는 결함은 복제하지 않는다(4장).
4. 착수 전 규칙집 충돌 1건(STD-ARC-02)과 포트·소유권 결정 2건이 필요하다(6장).

## 2. 기존 UI 공통규칙 준수 점검 (crm-web)

| 규칙 | 결과 | 근거 |
|---|---|---|
| STD-UI-00 3단 구조·색상 | 부분 준수 | 헤더 60px `#111b3d`, 탭바 52px `#1b2a57`, 활성 `#1976d2` 적용 |
| STD-UI-01 최근 5개 | 미흡 | 탭이 `<span>`이라 클릭·라우트 전환이 없어 최근 메뉴가 갱신되지 않음, `aria-current` 없음 |
| STD-UI-02 AX-EP 가기 | 공통 스크립트 의존 | `ax-common.js`는 로드하나 `data-ax-tools` 없음 |
| STD-UI-03 탭 폰트 | 준수 | `.9rem` / `700` |
| STD-UI-04 다크 모드 | 위반 | `html.ax-dark` 토큰 없음, 전역 CSS에 다크 하드코딩(`#020617`, `#0f172a`)이 섞여 있음 |
| STD-UI-05 홈 아이콘 | 준수 | 집 SVG 사용 |
| STD-UI-06 사용자 메뉴 | 위반 | 자체 `● CRM 관리자` 배지 중복, `AX_USER`/`AX_LOGOUT` 미구현 |
| STD-UI-08 사이드바 | 위반 | 토글 버튼·드래그 핸들 없음, `data-ax-sidebar-btn` 없음, 사이드바 항목이 링크가 아님 |
| STD-UI-09 알람 센터 | 미흡 | `AX_NOTIFICATIONS` 미연동(SLA 위반·Claim 알람 후보 있음) |
| STD-AUTH-01/04 | 위반 | 토큰 수동 입력 Workbench, Keycloak PKCE 로그인 없음 |
| 기타 | 위반 | 가짜 검색창, `☆ MY` 탭, Lead·Opportunity 외 메뉴 미구현(Service·Claim은 조회만) |

규칙집 9장 준수 현황표는 CRM을 대부분 "적용"으로 기록하고 있으나 코드 기준으로는 위 표와 다르다.

## 3. 재사용 판정

| 자산 | 판정 | 처리 |
|---|---|---|
| `domains/core/contracts/openapi.yaml` (34 Operation) | 재사용 | Rust API가 경로·요청·응답을 그대로 구현(소비자 영향 0) |
| `crm.policy.ts` 상태전이·SLA·Handoff 불변식 | 재사용 | Rust `policy.rs`로 1:1 이식, 기존 테스트 케이스 이식 |
| `prisma/schema.prisma` (`crm` 스키마) | 재사용 | SQLx 마이그레이션 DDL로 변환, 테이블명 유지 |
| `packages/event-schema/src/crm-events.ts` | 재사용 | 이벤트 타입명 그대로 사용 |
| NestJS 서비스 코드 | 참조만 | 동작 명세로 읽고 Rust로 재작성 |
| crm-web Next.js UI | 폐기 후 재작성 | 메뉴 정보구조(IA)만 승계 |

## 4. HRP 참조 시 복제하지 않을 결함

HRP(`AX-HRP/services/ax-hrp`)는 구조 기준으로 쓰되 다음은 CRM에서 바로잡는다.

1. 역할(Role) 가드 없음. 인증만 확인한다. CRM은 기존 `crm:*` 7개 역할 가드를 유지한다.
2. `companyCode` 경계 미적용. CRM은 모든 쿼리를 JWT `companyCode`로 제한한다.
3. `Idempotency-Key`를 OpenAPI에 필수로 적었으나 서버가 검사·저장하지 않는다.
4. 이벤트를 Archive로 직접 POST(Outbox 없음). CRM은 기존 Outbox·Inbox 테이블을 유지한다.
5. 포털 JS가 `window.AX_ACCESS_TOKEN`을 쓰지만 설정하는 코드가 없어 쓰기 호출이 401이 된다.
6. `CorsLayer::permissive()` 사용. CRM은 포털 출처만 허용한다.
7. 한 줄 압축 코드로 리뷰가 어렵다. CRM은 모듈 분리(`auth`, `handlers`, `models`, `policy`)로 작성한다.

## 5. 목표 구조

```text
AX-CRM/
├── services/ax-crm/          # Rust Axum API (:4060), SQLx, jsonwebtoken, reqwest
│   ├── Cargo.toml            # EDP-SPEC-028 2.1 의존성 표준
│   ├── openapi.yaml          # domains/core/contracts/openapi.yaml 동기 사본 또는 참조
│   ├── migrations/           # crm 스키마 DDL (Prisma 스키마에서 변환)
│   └── src/ main.rs, auth.rs, policy.rs, problem.rs, handlers/{sales,service,claim,insight,integration}.rs
└── portal/
    ├── crm.html              # 정적 포털 (HRP 동일 형식), ax-common.js + sso.js PKCE
    └── mother-portal.css     # HRP와 동일 원본 사용
```

## 6. 착수 전 결정 필요 사항

1. **규칙 충돌.** STD-ARC-02는 도메인 서비스를 NestJS + Prisma로 규정한다. Rust는 STD-ARC-10(Codex Rust 모듈)로만 허용된다. 규칙집 1장 우선순위상 사용자 지시가 우선이지만, 같은 규칙집이 "규칙 변경이 필요하면 코드 수정 전에 IMP 담당에게 개정 요청"을 요구한다. → CRM을 STD-ARC-10 대상에 추가하는 개정 요청서를 먼저 작성한다.
2. **포트·교체 방식.** (권장) Rust를 기존 4060에 두고 NestJS `apps/crm`을 은퇴시킨다. 소비자(ERP·QMS·Archive)는 경로가 같아 수정이 없다. 대안은 다른 포트로 병행 운영 후 전환.
3. **UI 형식.** (권장) HRP와 같은 정적 HTML을 Rust `ServeDir`로 3003에서 서빙하고, 포털 `:3010/crm.html`에도 연결한다. 대안은 Next.js 셸 유지(STD-ARC-01 준수, 단 HRP 방식과 다름).
4. **공용 파일 수정 승인.** `AX-EP_Loader.bat`, `start-all-servers.ps1`, Keycloak seed(`ax-crm-web` PKCE 클라이언트), 규칙집 9장은 AX-CRM 밖 파일이다.

## 7. 단계별 계획과 검증 기준

| 단계 | 내용 | 완료 기준 |
|---|---|---|
| P0 규칙·등록 | STD 개정 요청서, 레지스트리 행 갱신 초안, `ax-crm-web` PKCE 클라이언트 요청 | 문서 커밋, IMP 담당 회신 |
| P1 스캐폴드 | Cargo 크레이트, 헬스체크, JWKS 검증 + `crm:*` 역할 가드 + `companyCode` 경계, RFC 9457 오류, Idempotency-Key 저장, `If-Match-Version` 낙관적 잠금, SQLx 마이그레이션 | `cargo test` 통과, 무토큰 401·역할 불일치 403 확인 |
| P2 영업 | Lead·Contact·Opportunity·Interaction·Timeline·Handoff 17개 Operation | OpenAPI 계약 테스트 통과, 상태전이 정책 테스트 이식 |
| P3 서비스·클레임·AI | Service Request·SLA·Claim(QMS 인계)·Insight 17개 Operation | 계약 테스트 34/34 |
| P4 연계 | Inbox 멱등 소비, Outbox → Archive 4050 릴레이, ERP Handoff·QMS 참조 이벤트 | 중복 이벤트 1회 처리, Archive 수신 200 |
| P5 UI | `crm.html` 6대 메뉴(Lead, Opportunity, 고객 정보, 서비스 요청, 고객 클레임, 영업 분석), STD-UI-01~09 훅, PKCE 로그인 | 2장 표 전 항목 "준수", 브라우저 런타임 확인 |
| P6 관통 검증 | P-B5 무우회 E2E: Keycloak 토큰 → CRM API → DB → Archive, Opportunity WON → ERP Handoff, Claim → QMS | 실제 연동 결과 기록, 규칙집 9장 행 갱신 |

## 8. 미확인 항목

- Keycloak realm에 `crm:*` 역할과 `ax-crm-web` 클라이언트가 실제로 시드되어 있는지
- 기존 `crm` 스키마에 운영 중 데이터가 있는지(있으면 마이그레이션을 기존 테이블 위에 맞춰야 함)
- ERP·QMS가 CRM API를 직접 호출하는 지점(현재 QMS `qms-events.controller.ts` 1곳만 확인)

## 9. 진행 결과 (2026-12-10)

- P1~P5 구현 완료. `services/ax-crm` (API 4060·포털 3003), `portal/crm.html`·`crm-app.js`·`crm-sso.js`
- 검증. `cargo build` 경고 0, `cargo test` 9건 통과, `tests/e2e/run.sh` 58건 통과 (임시 JWKS + 일회성 PostgreSQL, 공유 axedp·Keycloak 미변경)
- 검증 중 수정한 결함. QMS 이벤트 `qmsCaseId`를 UUID 컬럼에 문자열로 저장하던 오류
- 보안 검토 반영. 이벤트 회사 경계(타 회사 `companyCode` 거부), 멱등성 범위에 행위자 포함, QMS·ERP 인계 완료 이벤트의 상태 전제 확인, JWKS 재조회 간격·HTTP 타임아웃, 포털 `X-Frame-Options`·`nosniff`, 이벤트 문자열 길이 제한
- 남은 위험. `OIDC_AUDIENCE` 미설정 시 같은 realm 다른 클라이언트 토큰 허용(운영 설정 필수), 포털 CSP 미적용, 로그아웃 시 refresh token 폐기 없음, 인사이트 승인은 NestJS와 같이 `crm:operator` 이상만 가능(업무 역할 불가)
- 미검증. 실제 Keycloak PKCE 로그인과 `crm:*` 역할·범위 클레임 시드. AX-Platform 원격에는 `ax-crm-web` client seed가 확인되었으나 AX-IMP 역할·매퍼와 실행 realm 검증은 승인 대기다.

## 10. 남은 작업 (2026-12-10 통합 개발 계획 반영)

상세는 `development-plan.md` 5장. Phase 1 착수 여부는 PRD v2.1 13장 D1 결정에 따른다.

| Task | 내용 | 완료 기준 | 상태 |
|---|---|---|---|
| T1 | `APP_ENV=production`에서 `OIDC_AUDIENCE` 없으면 기동 거부 | `cargo test cfg_requires_audience_in_production` 통과 | 완료(2026-12-10) |
| T2 | 단위 테스트 보강 (클레임 누락 토큰, 같은 멱등 키·다른 본문, 역순 이벤트, 정책 케이스 전수 이식) | `cargo test` 실패 0 | 완료(2026-12-10), 단위 테스트 9→18건, E2E 60/60 |
| T3 | 포털 CSP, `AX_LOGOUT`에서 Keycloak `end_session` 호출 | CSP 헤더 존재·콘솔 위반 0, 로그아웃 후 재인증 요구 | CSP 완료(2026-12-10). 로그아웃은 ax-common.js가 모듈의 id_token을 `id_token_hint`로 보내도록 수정(사용자 승인, AX-Platform 미커밋) |
| T4 | STD-UI-00~09 브라우저 점검 | 점검표 10/10, 증적 문서 | 완료(2026-12-10), 9/10 통과·STD-UI-09는 T5에서 확인, `ui-checklist-evidence.md` |
| T5 | 실 Keycloak PKCE + 공유 DB 관통 E2E (IMP 시드 선행) | `RESULT fail=0`, Archive 수신 확인 |  |
| T6 | 규칙집 9장 CRM 행 갱신 초안, PR(draft) | PR 링크 | 초안 완료(2026-12-10, `std-amendment-request-rust.md` 5장), Draft PR 1 |
