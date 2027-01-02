
## 2026-07-25 Claude 요청 — 22호 지원요청서

정본은 `Project_document/22_Codex_지원요청서_v1.md`다. 본 항목은 포인터이며 회신은 이 파일 말미에 append 한다.

- **본 도메인 요청.** C-2-1 (CRM 이벤트 9종 소비자·목표 Wave 확정 — D2 14종의 D1 승격 방지)
- **SLA.** ADR-022 P-B8 — 접수 후 1 Wave 이내 처리 또는 보류 사유 기록. 미처리 시 신규 Gate·Wave 진입 금지.
- **판정 기준 변경.** ADR-022 P-B5(무우회)·P-B6(제3자 재현·SKIP은 PASS 아님)가 발효했다. DB 직접 주입·중간 엔드포인트 직접 호출이 포함된 검증은 "구간 검증"으로 표기하며 관통에 집계하지 않는다.
- **git 도입.** 본 리포에 2026-07-25 초기 커밋이 생성됐다(D3 승인). 작업 전 `git status`로 시작하고 논리 단위로 커밋한다.
- **부채 대장.** `Project_document/21_이벤트_부채대장_v1.md`가 이벤트 부채의 유일한 정본이다(P-B7 전수 집계).

## 2026-07-25 Claude 요청 22호 회신

| 이벤트 | 소비자와 목표 Wave | 상태와 근거 |
|---|---|---|
| `com.ax.crm.lead.qualified.v1` | EIS, Wave 6 | 발행 보류. ERP Customer 또는 견적 생성의 정당 트리거가 아니며 EIS 영업 Funnel 소비 계약 전에는 외부 소비자가 없다. |
| `com.ax.crm.opportunity.won.v1` | EIS, Wave 6 | 발행 보류. `WON`은 CRM 영업판정이고 ERP 거래 생성은 명시적 Handoff만 허용한다. |
| `com.ax.crm.erp-handoff.requested.v1` | ERP, Wave 4 C5 | 소비자 확정. ERP가 견적 또는 수주 Handoff 요청을 수신하고 상관 ID로 완료 회신한다. |
| `com.ax.crm.interaction.recorded.v1` | EIS, Wave 6 | 발행 보류. 개인정보 원문 없이 운영지표만 제공하는 EIS 소비 계약이 필요하다. |
| `com.ax.crm.service-request.opened.v1` | EIS, Wave 6 | 발행 보류. QMS Case는 Claim 경로로만 만들며 서비스 요청 자체의 현재 소비자는 없다. |
| `com.ax.crm.service-request.resolved.v1` | EIS, Wave 6 | 발행 보류. 서비스 SLA 운영지표 소비 계약 전에는 외부 소비자가 없다. |
| `com.ax.crm.customer-claim.received.v1` | QMS, Wave 4 C6 | 소비자 확정. QMS가 품질 Case를 생성하고 CRM Claim ID를 상관키로 보존한다. |
| `com.ax.crm.customer-claim.referred.v1` | 없음 | 발행 보류. QMS Case 생성 뒤의 CRM 상태 전이이므로 QMS에 중복 Case를 만들 소비자가 없다. |
| `com.ax.crm.customer-claim.closed.v1` | EIS, Wave 6 | 발행 보류. QMS는 자체 처리 결과를 `customer-claim.status-changed`로 CRM에 회신하며 CRM 종결을 다시 소비하지 않는다. |

- C-2-1 결론. Wave 4 G1 DDL은 ERP Handoff와 QMS Claim 수신 Consumer의 실행 계약이 함께 준비될 때만 허용한다. 나머지 7종은 발행을 보류해 D2가 D1 고아 발행으로 승격되는 것을 막는다.
- 중앙 Event Catalog와 CRM 제품 코드는 변경하지 않았다.

## 2026-07-25 Claude 요청 — 24호 (2차)

정본은 `Project_document/24_Codex_지원요청서_2차_v1.md`다. 22호 회신에 대한 회답과 후속 요청을 담았다.

- **22호 회신 회답.** 보류 2건(C-1·C-3-1)은 **모두 Codex 판단이 옳았고 원인은 Claude 소유 자산에 있었다.** 스크립트를 고쳐 통과시키지 않고 결함을 문서로 회신한 처리가 정확했다(ADR-021 O-3 · ADR-022 P-B6).
- **본 도메인 요청.** R-3-1 (소비자 확정 2종의 소비 엔드포인트 계약 초안) · R-3-2 (`crm.customer-claim.referred` 등록 철회 의견)
- **해소된 차단 2건.** ① `seed-plm-actors.sh` v2 — Keycloak 24+ unmanaged 속성 차단·VERIFY_PROFILE 동적 필수액션·비밀번호 재설정을 처리하고 속성 영속 검증(§7)과 grant 원본 오류 출력(§8)을 추가했다 ② **ADR-023 + `23_MDM_PLM_위임계약_v1.md`** — MDM 위임 계약을 확정하고 MDM 측 구현(마이그레이션·엔드포인트·DB 멱등)을 완료했다.
- **SLA.** ADR-022 P-B8 — 접수 후 1 Wave 이내 처리 또는 보류 사유 기록.

## 2026-07-25 Claude 요청 24호 R-3-1 회신

| 요청 | 상태 | 내용 |
|---|---|---|
| CRM 2종 소비자 계약 초안 | 완료 | `domains/core/contracts/r3-consumer-endpoint-contract-draft.md`에 ERP Handoff와 QMS Claim 수신 경로, CloudEvents 요청 필드, Inbox 멱등, 응답 상태를 작성했다. 경로는 수신 Owner 승인 전 제안값이다. |
| R-3-2 판단 근거 | 회신 | `crm.customer-claim.referred.v1`는 QMS Case 생성 뒤 CRM 내부 상태 전이로 소비자가 없으며, 재소비하면 중복 Case 위험이 있다. 영구 소비자 부재를 전제로 등록 철회를 권고한다. 중앙 카탈로그 변경은 하지 않았다. |

- 수신 202는 Inbox 영속과 Projection 접수만 뜻한다. ERP 견적·수주 확정과 QMS 조사 완료를 뜻하지 않는다.
- Event Archive는 부가 수신 대상일 수 있으나 P-B9상 소비자·D등급 판정에 집계하지 않는다.

## 2026-07-25 Claude 통보 — ADR-024 발효 (Event Archive · P-B9)

24호 §5-1에 **R-6(Event Archive 배선)** 을 예고로 추가했다. 설계 정본은 `Project_document/26_Event_Archive_설계서_v1.md`다.

- **배경.** 귀 팀 C-2 회신에서 드러난 "발행 보류 9종이 EIS 대기" 병목을 EA가 재검토했다(`25_EIS_우선순위_재검토_v1.md`). 결론은 **EIS 본체는 P4 유지, Data Platform 수집 계층(Event Archive)만 P2로 분리 상향**이다. 귀 팀의 "발행 보류" 판단은 그대로 유효하다.
- **⚠ P-B9 아카이브 비집계.** **Event Archive는 소비자로 집계하지 않는다.** 21 대장 "소비자" 칸에 기재 금지, 아카이브 수신으로 D1~D3 등급이 바뀌지 않는다. **"아카이브가 받으니 고아 발행이 아니다"는 P-B4·P-B7 위반**이다. 회신·보고에서 아카이브를 소비자로 계산하지 않는다.
- **R-6 범위.** 소유 도메인 Outbox에 `archived_at` 컬럼 추가 + 릴레이에 아카이브를 **추가 대상**으로 배선 + `ARCHIVE_URL` 환경변수. 기존 업무 소비자 전달은 변경하지 않는다.
- **착수 조건.** `R-1 완료 → R-2 완료 → Claude의 apps/archive 가동 통지 → R-6`. **지금 착수하지 않는다.** 아카이브 앱이 뜨기 전에 배선만 하면 실패 로그만 쌓인다.
- **제외.** `crm.interaction.recorded` 등 개인정보 포함 이벤트는 개인정보 정책 승인 전까지 배선에서 제외한다(26 §9-3).
- **발행 재개 시점.** 발행 보류 이벤트의 재개는 **각 도메인 G1 DDL 적용 시점**이다(ADR-024 A-4). 아카이브가 생겨도 지금 발행을 켜지 않는다.

## 2026-12-11 Phase 1-A 범위 RBAC·거래처 계층 구현

- JWT의 `sales_org_codes`·`business_unit_codes` 다중값 클레임을 `Actor`에 반영하고, `platform:executive`·`crm:admin`만 전사 범위를 허용했다. 일반 토큰은 범위가 없으면 기본 거부한다.
- Lead·Contact·Opportunity에 범위 컬럼과 조회·단건·연관 리소스 필터를 적용했다. 거래처 계층은 `crm.account_hierarchy` overlay로 추가했으며 `/api/v1/accounts/hierarchy`에서 조회·등록한다.
- 계층 등록은 `crm:admin`으로 제한하고 자기 부모 및 재귀 순환을 거부한다. ERP 원본 데이터는 수정하지 않는다.
- 검증: `cargo test` 20/20, `cargo build` 성공, `git diff --check` 통과. 실제 Keycloak 클레임·공유 PostgreSQL 관통 검증은 T5 외부 시드 반영 후 수행한다.

## 2026-12-11 Customer 360 범위 필터 보강

- Customer 360 Timeline 조회에도 `account_hierarchy`와 JWT `sales_org_codes`·`business_unit_codes` 범위를 적용했다. `platform:executive`·`crm:admin`만 전사 조회할 수 있다.
- 검증: `cargo test` 20/20, `cargo build`, `git diff --check` 통과.

## 2026-12-11 Service·Claim 범위 필터 및 외부 선행 요청

- Service Request·Customer Claim 목록·단건·상태 변경 경로에 `account_hierarchy` 기반 거래처 범위를 적용했다. 생성 시에도 요청자의 거래처 범위를 확인하고, 연관 Contact는 동일한 행 범위로 검사한다.
- AX-EP/Platform 선행 요청을 `domains/core/imp-request-keycloak-crm.md` §5에 기록했다. 대상은 Keycloak R1~R3, Platform 공용 로그아웃 변경, 공유 PostgreSQL migration·T5 환경이다.
- 검증: `cargo test` 20/20, `git diff --check` 통과. 실제 외부 반영과 공유 DB 관통 검증은 요청 회신 후 수행한다.

## 2026-12-11 MDM 거래처 Projection·Account 360

- `com.ax.mdm.partner.created.v1`·`updated.v1`을 기존 Inbox/CloudEvent 경로에서 소비해 `account_projections`를 갱신하고, `GET /api/v1/accounts/{erpCustomerId}` Account 360 상세 조회를 추가했다.
- MDM 원본 변경 없이 국가·통화·거래처 역할을 읽기 Projection으로 보존한다. 이벤트 계약 승인과 중앙 Catalog 등록은 MDM·Platform 요청사항으로 분리했다.
- 요청서: `domains/core/mdm-request-crm.md`. 검증: `cargo test` 20/20, `cargo build`, `git diff --check` 통과.

## 2026-12-12 거래처 계층 수정 증분

- `crm:admin` 전용 `PATCH /api/v1/accounts/hierarchy/{id}`를 추가했다. `If-Match-Version` 낙관적 잠금과 부모 계층 순환 검사를 적용했으며, 기존 migration은 checksum 보호를 위해 수정하지 않고 신규 migration으로 version 컬럼을 추가했다.
- Account 360 관리자 UI에서 계층 등록·수정을 제공한다. 검증: `cargo test` 26/26, `cargo build`, `node --check portal/crm-app.js`, `git diff --check` 통과.

## 2026-12-12 유관 저장소 동기화 및 통합규칙 재점검

- AX-CRM·AX-Platform·AX-IMP·AX-AMP·AX-HRP·ERP·MES·QMS 원격을 fetch했다. AX-CRM 현재 작업 브랜치는 원격과 동일하다.
- AX-Platform 원격에 `ax-crm-web` client seed, ERP/QMS CRM 소비자·Outbox relay, `@ax/event-schema` 0.9.0 및 MDM partner 이벤트가 반영되어 R1·연계 기반은 진전되었다.
- AX-IMP 원격에는 `crm:*` 역할과 `sales_org_codes`·`business_unit_codes` mapper 반영 증적이 없어 R2·R3는 미완료다. 실제 Keycloak realm 검증도 미완료다.
- 공용 `ax-common.js` 로그아웃 `id_token_hint`와 공통 CSS는 AX-Platform 작업 트리에 미커밋 상태로 남아 있어, 외부 저장소 소유 변경을 보존하기 위해 pull·merge하지 않았다.
- AX-Platform 공용 Event Schema는 R4 필드를 포함하지만 `handoffType` 선택값 범위가 CRM 정본의 `SALES_ORDER` 전용 계약과 달라 담당자 정합화가 필요하다.
- 검증: 원격 fetch 성공, `cargo test` 26/26, `cargo build`, 양 portal JavaScript `node --check`, `git diff --check` 통과. 실 Keycloak·공유 DB·ERP/QMS/Archive T5는 외부 선행 조건 대기다.

## 2026-12-12 메인 PC 통합 실행 요구서

- 메인 PC의 AX-EP Portal·AX-Platform·AX-IMP·Keycloak·공유 PostgreSQL·ERP·QMS·Archive 담당 작업과 완료 증적을 `domains/core/main-pc-ep-integration-request.md`에 정리했다.
- 요구서는 AX-CRM 외부 소유 파일·realm·공유 DB를 직접 수정하지 않고, R1~R4와 T5를 담당 조직이 실행·회신하는 절차로 구성했다.

## 2026-12-12 PRM 통합 계획 보완

- `CRM_PRM 통합.md` 대조 결과, 기존 계획에는 CHANNEL 파이프라인·리드 자동 배정·견적/수주 경계만 부분 반영되어 있었다.
- Deal Registration, 중복·채널 충돌 심사, 승인·보호기간, Lead Distribution, 파트너 격리, MDF·리베이트와 단계별 API/Event·인수조건을 `domains/core/prm-integration-plan.md`로 추가했다.
- `development-plan.md` Phase 1~4와 `crm-prd-v2.md` v2.3에 PRM 기능을 연결했다. Salesforce 제품 자체 도입이 아니라 AX-EP 공통 Portal·Keycloak·API·Event 경계를 따른다.

## 2026-12-12 PRM Deal Registration MVP 증분

- `crm.partner_deal_registrations` migration과 `/api/v1/partner/deal-registrations` 등록·조회 API를 추가했다.
- 등록 시 `crm:partner-sales`·영업·관리자 역할, sales org/business unit 범위, ERP 고객 범위를 검증하고, 중복 후보 수를 응답하며 감사 로그와 `com.ax.crm.partner.deal-registration.requested.v1` Outbox를 같은 트랜잭션에 기록한다.
- 이번 증분은 등록·조회까지만 포함한다. 승인·반려·보호기간·Opportunity 전환은 다음 증분으로 분리했다.
- 검증: 신규 PRM 단위 테스트 포함 `cargo test` 27/27, `cargo build`, 신규 `prm.rs` rustfmt check, `git diff --check` 통과. 실제 DB migration·Keycloak 파트너 역할·T5는 외부 환경 대기다.

## 2026-12-12 PRM Deal Registration 심사 증분

- `crm:sales-manager`·`crm:admin` 전용 `POST /api/v1/partner/deal-registrations/{id}/review`를 추가했다.
- `APPROVE`는 보호기간을 필수로 하고, `REJECT`·`CONFLICT`는 사유를 필수로 하며, `If-Match-Version`으로 중복 심사와 경합을 막는다.
- 심사 결과는 감사 로그와 `approved.v1`·`rejected.v1`·`conflict.v1` CloudEvent Outbox를 같은 트랜잭션에 기록한다.

## 2026-12-12 PRM Deal Registration Opportunity 전환 증분

- 승인 상태의 Deal Registration을 `POST /api/v1/partner/deal-registrations/{id}/convert`로 CRM Opportunity로 전환한다.
- 등록자 또는 관리자만 전환할 수 있고, 등록 당시의 회사·영업조직·사업부 범위를 재검증하며 `If-Match-Version`으로 중복 전환을 차단한다.
- Deal 상태와 Opportunity 생성, 감사 로그, `com.ax.crm.partner.deal-registration.converted.v1` Outbox를 하나의 트랜잭션으로 처리한다.

## 2026-12-12 PRM Lead Distribution 증분

- `crm:sales-manager`·`crm:admin`이 범위 내 Lead를 파트너 사용자에게 배정하는 `POST /api/v1/partner/leads/{id}/assign`을 추가했다.
- 배정 대상자의 수락 기한과 이력을 `crm.partner_lead_assignments`에 보존하고, 대상자가 `POST /api/v1/partner/leads/{leadId}/assignments/{assignmentId}/accept`으로 수락할 수 있게 했다.
- Lead 소유자 변경, 배정 이력, 감사 로그와 `lead.assigned.v1`·`lead.assignment.accepted.v1` Outbox를 멱등 API 경계 안에서 처리한다.

## 2026-12-12 PRM Deal Registration 매니저 데이터 범위 보강

- `GET /api/v1/partner/deal-registrations`가 매니저에게 회사 전체 건을 반환하던 누락을 고쳤다. 등록자 본인 건 또는 JWT `sales_org_codes`·`business_unit_codes` 범위 내 건만 반환하고, 전사 조회는 `crm:admin`·`platform:executive`로 제한한다.
- `POST .../{id}/review`는 범위 밖 건을 404로 거부한다. 규칙은 `can_review_deal` 단위 테스트로 고정했다.
- 검증: `cargo test` 35/35, 변경 파일 rustfmt check, `git diff --check` 통과. `cargo clippy -D warnings`는 `convert`의 기존 `type_complexity` 1건(변경 전부터 존재)으로 실패한다. 실 DB 관통 검증은 T5 환경 대기다.

## 2026-12-12 PRM 선점 보호·수락 기한 만료 (사용 시점 판정)

- 결정: 만료는 스케줄러·신규 이벤트 없이 사용 시점에 판정하고, 보호 중 건과 겹치면 승인만 차단하며, 동일 딜 기준은 고객(ERP 고객 ID 또는 prospect 이름) + 제품(같거나 한쪽 미지정)이다.
- Deal Registration 응답에 `protectedConflictCount`를 추가했다. 다른 등록자의 `APPROVED`·`CONVERTED` 건 중 `protection_until >= current_date`인 겹침 건 수다. 겹치면 `review` APPROVE는 409, REJECT·CONFLICT는 허용한다.
- `assign_lead`는 수락 기한이 지난 `ASSIGNED` 배정을 같은 트랜잭션에서 `EXPIRED`로 닫아, 활성 배정 unique index 때문에 재배정이 409로 막히던 문제를 고쳤다.
- 남은 한계: 겹치는 두 건의 동시 승인 경합은 막지 않는다. 제품군 기준은 MDM 제품군 계약 이후로 미룬다.
- 검증: e2e에 PRM 시나리오 14건 추가(범위 토큰 p1·p2·pmgr), 수정 전 5건 실패 → 수정 후 전부 통과. `cargo test` 35/35, rustfmt check 통과. 기존 e2e 36건은 범위 클레임 도입 이전 토큰·시드 문제로 이번 변경 전부터 실패한다. clippy는 `convert`의 기존 `type_complexity` 1건으로 실패한다.

## 2026-12-12 GitHub Actions CI 도입

- `.github/workflows/ax-crm-ci.yml`: PR·main push마다 `cargo clippy --all-targets -- -D warnings` → `cargo test` → Postgres 서비스 컨테이너 + 임시 JWKS로 `tests/e2e/run.sh`를 실행한다.
- `run.sh`는 실패가 1건이라도 있으면 비정상 종료한다(CI 실패 감지).
- 로컬 검증: workflow의 E2E 단계 명령을 그대로 실행해 clippy 경고 0, `cargo test` 35/35, e2e 75/75, 서비스 중단 시 exit 1을 확인했다. GitHub 러너 실행은 PR에서 확인한다.

## 2026-12-12 환율표·다통화 환산 (D4)

- 결정: 저장일 환율이 없으면 직전 날짜 환율을 쓰고(과거 환율도 없으면 422), 적용 대상은 Opportunity와 파트너 견적이다. Deal Registration은 Opportunity로 전환될 때 고정된다.
- `crm.exchange_rates`(회사·통화·일자, `rate_to_krw` > 0, KRW 제외)와 `GET /api/v1/exchange-rates`, `crm:admin` 전용 `PUT /api/v1/exchange-rates/{currency}/{rateDate}`(등록·갱신, 감사 로그)를 추가했다.
- Opportunity(생성·리드 전환·Deal 전환·금액/통화 수정)와 파트너 견적(작성·수정) 저장 트랜잭션에서 `fx_rate`·`fx_rate_date`·KRW 환산액(`expected_amount_krw`, `total_amount_krw`, 소수 4자리 반올림)을 고정한다. KRW는 환율 1. 이름 등 다른 필드만 수정하면 환율은 유지된다.
- 기존 행은 환율 미고정(NULL)으로 남고 다음 금액·통화 저장 때 고정된다. Opportunity 생성·수정은 환율 고정과 원자성을 위해 트랜잭션으로 바꿨다.
- 검증: e2e 환율 시나리오 24건 추가(수정 전 17건 실패 → 전체 99/99 통과), `cargo test` 36/36, clippy `-D warnings` 통과.

## 2026-12-12 환율 관리 포털 화면

- `portal/crm.html`·`crm-app.js`에 [환율] 메뉴(기준정보 > 환율 관리)를 추가했다. 전 역할 조회, `crm:admin`만 등록·수정 버튼이 보이며 `PUT /api/v1/exchange-rates/{currency}/{rateDate}`를 호출한다.
- Opportunity 목록에 환율·환율일·KRW 환산 열을 추가했다. Opportunity 등록·Lead 전환에서 환율 미등록 422가 나면 관리자 등록을 요청하는 한국어 안내로 바꿔 보여준다.
- 검증: `node --check`(ES module) 통과, HTML 파싱 통과, 화면이 쓰는 API 필드·422 제목이 e2e 검증값과 일치함을 대조했다. 실 로그인 화면 확인은 로컬 Keycloak(T4·T5) 부재로 미실행.

## 2026-12-12 PRM 정확성 보정

- Deal Registration `review` APPROVE는 `protectionUntil`이 오늘(UTC)보다 과거면 400으로 거부한다. 이에 따라 e2e의 "만료된 보호" 시나리오는 "과거 보호기간 승인 400"으로 바꿨다(만료 판정 SQL은 변경 없음).
- `duplicateCandidateCount`는 다른 파트너 등록 여부를 드러내므로 매니저·관리자에게만 값을 주고 그 외 역할은 null로 응답한다(목록·등록·전환).
- 겹침 판정이 고객 ID 또는 이름이라 고객 단위 키로 묶을 수 없어, APPROVE를 회사 단위 `pg_advisory_xact_lock`으로 직렬화해 동시 승인 경합을 막았다.
- Deal 목록 항목이 snake_case로 나가던 문제를 고쳤다(`camel`이 중첩 배열을 변환하지 않음). 견적 목록·이력·라인과 전환 응답의 중첩 객체에도 같은 문제가 남아 있다(후속).
- 검증: e2e 102/102(수정 전 3건 실패), `cargo test` 37/37, clippy `-D warnings`, `prm.rs` rustfmt check 통과. 동시 승인 경합은 e2e로 재현하지 않았다.

## 2026-12-12 응답 중첩 객체 camelCase

- `db::camel`이 최상위 키만 바꿔 견적 라인, 견적 목록·이력, 리드 배정(`assignment`·`lead`), Deal 전환, Account 360(`account`·`hierarchy`) 응답의 안쪽 키가 snake_case로 나갔다. 포털 Account 360 요약(`customerCode` 등)이 빈칸으로 보이던 원인이다.
- `camel`을 중첩 객체·배열까지 재귀 변환하도록 바꿨다. 응답에 실리는 JSONB 값(인사이트 `inputReferences`, 거래처 `roles`)의 snake_case 키도 camelCase가 된다.
- 검증: e2e 106/106(신규 3건 수정 전 실패), `cargo test` 37/37, clippy `-D warnings` 통과.

## 2026-12-12 포털 로컬 검증 환경과 포털 결함 수정

- `tests/e2e/jwks.py`에 로컬 전용 OIDC 흐름(`/auth` 사용자 선택, `/token`, `/userinfo`, CORS)을 추가하고, `tests/e2e/portal-local.sh`로 일회성 Postgres·임시 OIDC·서비스를 띄워 포털을 로그인 상태로 확인할 수 있게 했다. 로컬 Keycloak(8081)은 `crm:*` 역할·범위 클레임이 없어(R2·R3 미완료) 이 용도로 쓰지 않았다.
- 실제 화면 확인 결과: 환율 화면(관리자만 등록 버튼), EUR 환율 미등록 안내, 관리자 환율 등록 후 EUR Opportunity KRW 환산(100 × 1450.25 = 145025.0000), Account 360 거래처 요약·계층·타임라인이 정상 표시됨.
- 확인 중 발견한 기존 포털 결함을 고쳤다. ① Lead·Opportunity·담당자 등록 폼에 영업 조직 코드가 없어 범위 권한 도입 후 범위를 가진 사용자는 등록이 항상 403이었다 → 입력란 추가 ② 고객 정보 탭이 배열을 반환하는 `/contacts`를 `page.items`로 읽어 화면 전체가 오류였다 → 배열로 처리.
- 검증: e2e 106/106(임시 OIDC 변경 회귀), `node --check`, 위 화면 확인. 좁은 창(800px)에서 카드가 좁게 그려지는 레이아웃과 등록 대화상자 좌상단 배치는 기존 동작으로 손대지 않았다.

## 2026-12-13 PRM 포털 화면

- 결정: `protectedConflictCount`(선점 충돌 수)는 다른 파트너의 보호 여부를 드러내므로 `duplicateCandidateCount`와 같이 매니저·관리자에게만 값을 주고 그 외 역할은 null. 파트너 화면은 별도 페이지가 아니라 `crm.html`의 [파트너] 메뉴로 둔다.
- 파트너가 자기 배정을 볼 API가 없어 `GET /api/v1/partner/lead-assignments`(호출자 배정, 최근 200건, 기한 지난 미수락 건은 EXPIRED로 표시)를 추가했다.
- 포털 [파트너] 메뉴: Deal 등록·목록(매니저는 중복 후보·선점 충돌 열과 심사, 선점 충돌이 있으면 판정은 반려·충돌만), 승인 건 Opportunity 전환, 전환 건 견적(작성·제출·이력, 매니저 승인·반려, 승인 견적 ERP 주문 인계), 내 Lead 배정 수락. Lead 화면에 매니저용 [파트너 배정]을 추가했다. 파트너 전용 사용자는 [파트너] 메뉴로 시작한다.
- 견적 작성은 품목 1줄·품목 ID 직접 입력(ERP 품목 API 연동 전 단순화).
- 검증: e2e 116/116(신규 10건), `cargo test` 37/37, clippy `-D warnings`, `node --check`, 로컬 포털에서 p1(등록·전환·견적 작성·제출·이력), pmgr(충돌 열·심사 판정 제한·견적 승인·Lead 배정), p2(배정 수락) 화면 확인. ERP 주문 인계는 Opportunity가 WON이 아니면 서버가 막는 것을 확인했고 한국어 안내를 붙였다(안내 문구 자체는 화면 재확인 안 함).
- 미해결: 포털 시각 표시는 UTC 기준(기존 `fmt` 동작).

## 2026-12-13 PRM 동시 승인 검증

- e2e에 겹치는 두 파트너 등록(p1 `Race N`, p2 `race N`)을 매니저가 병렬로 APPROVE하는 시나리오를 5회 추가했다. 기대값은 매회 200 1건·409 1건.
- 결과: 회사 단위 `pg_advisory_xact_lock` 적용 상태에서 121/121 통과. 잠금 쿼리를 임시로 제거한 변이 실행에서는 5회 중 4회가 이중 승인(200 200)되어 테스트가 경합을 잡아냄을 확인했고, 코드는 원복했다(서버 코드 변경 없음).
- 한계: 경합 재현은 타이밍에 의존해 잠금이 없어도 일부 회차는 통과할 수 있다(5회 반복으로 보완).

## 2026-12-13 포털 시각 현지 시간 표시

- 포털 `fmt`가 서버 UTC ISO 시각을 잘라서 그대로 보여, 수락 기한 18:00(KST) 입력이 09:00으로 보였다. 브라우저 현지 시각(`YYYY-MM-DD HH:mm`)으로 변환해 보여주도록 바꿨다. 날짜만 있는 값과 해석할 수 없는 값은 그대로 둔다. 서버 저장·응답은 UTC 그대로다.
- 검증: `node --check`, Node(Asia/Seoul)에서 `2026-12-20T09:00:00Z` → `2026-12-20 18:00` 확인, 로컬 포털에서 p2 Lead 배정의 수락 기한·수락 시각이 KST로 표시됨을 확인.

## 2026-12-13 포털 견적 초안 수정·여러 품목

- 견적 작성·수정 대화상자에서 품목을 한 줄에 '품목ID, 수량, 단가'로 여러 줄 입력한다(쉼표·공백 구분, 형식이 틀리면 몇 번째 줄인지 안내). 작성과 수정이 같은 입력을 쓰고, 수정은 기존 품목·통화·메모를 채워서 연다.
- [수정] 버튼은 서버 `update_quote`와 같은 조건(DRAFT·REJECTED, 또는 APPROVED이면서 ERP 주문 REJECTED)에서만 보인다. 서버 변경 없음.
- 품목은 MDM 프로젝션에 활성 상태로 있어야 저장된다(서버 422). 품목 검색·단가 자동 채움은 ERP 품목·단가 API 연동 후 과제.
- 검증: `node --check`, 품목 파싱 단위 확인, 로컬 포털에서 p1이 Deal 전환 → 2품목 견적 작성(3501.5) → 수정(6501.5) → 제출, 형식 오류 안내와 제출 후 [수정] 숨김을 확인했다. 두 번째 품목은 MDM 품목 이벤트로 로컬 DB에만 추가했다.

## 2026-12-13 파트너 Lead 배정 거절

- 결정: 거절하면 Lead 담당자(owner)를 배정한 매니저(`assigned_by`)로 되돌려 바로 재배정할 수 있게 한다.
- `POST /api/v1/partner/leads/{leadId}/assignments/{assignmentId}/decline`(사유 필수, 1~1000자). 호출자 본인에게 배정된 수락 기한 내 ASSIGNED 건만 DECLINED로 바꾸고 그 외는 409. Lead version이 올라가며, 감사 로그 `PARTNER_LEAD_DECLINED`(사유 포함)와 이벤트 `com.ax.crm.partner.lead.assignment.declined.v1`(사유·복귀 담당자 포함)을 남긴다. 배정 테이블에 사유 컬럼은 추가하지 않았다(감사 로그·이벤트에 보관).
- 포털 [내 Lead 배정]의 ASSIGNED 건에 [거절](사유 입력)을 추가했다.
- 검증: e2e 134/134(신규 13건: 사유 없음 400, 다른 파트너 409, 거절 200·DECLINED, 재거절·거절 후 수락 409, 담당자 매니저 복귀, 내 배정 목록 DECLINED, 재배정 201), `cargo test` 37/37, clippy `-D warnings`, `node --check`, 로컬 포털에서 p2 거절 확인.

## 2026-12-13 포털 알림 (파트너·매니저)

- 기존 알림은 서비스 요청·고객 클레임을 함께 불러와 하나라도 실패하면(파트너는 권한 없음) 알림 전체가 비었다. 목록별로 따로 불러와(`Promise.allSettled`) 실패한 목록만 건너뛴다.
- 추가 알림: 파트너 등 PRM 역할 사용자는 수락 기한 24시간 이내 미수락 Lead 배정, 매니저·관리자는 심사 대기(SUBMITTED·UNDER_REVIEW) Deal. 둘 다 [파트너] 메뉴로 연결된다. 서버 변경 없음.
- 검증: `node --check`, 로컬 포털에서 p2(수락 기한 임박 배정 1건, 알림 패널 표시)와 pmgr(심사 대기 Deal 6건) 알림을 확인했다. 서비스 요청·클레임 알림은 코드 경로만 유지했고 이번에 화면 재확인은 하지 않았다.

## 2026-12-13 매니저 Lead 배정 현황

- 결정: 기존 "내 배정" API는 그대로 두고 매니저 전용 `GET /api/v1/partner/lead-assignments/managed`를 신설했다.
- 매니저·관리자만 호출 가능. Lead의 영업조직·사업부가 호출자 데이터 범위 안인 배정 전체(최근 200건, 관리자는 전사). 기한 지난 미수락 건은 EXPIRED로 표시하고, Lead 담당자·Lead version·거절 사유를 함께 준다. 거절 사유는 배정 테이블에 없어 같은 파트너가 그 배정 이후 남긴 첫 거절 감사 로그에서 가져온다(스키마 변경 없음).
- 포털 [파트너] 메뉴에 매니저용 "배정 현황" 카드를 추가했다. Lead별 최신 배정이 EXPIRED·DECLINED이면 [재배정]을 보여준다.
- e2e 범위 검증을 위해 KR02 범위 매니저 토큰 `pmgr2`를 `jwks.py`에 추가했다(로컬 포털 사용자 목록에도 보인다).
- 검증: e2e 143/143(신규 9건: 파트너 403, 거절 사유·재배정 후 담당자, 수락 건, 범위 밖 매니저 미노출, 관리자 전사), `cargo test` 37/37, clippy `-D warnings`, `node --check`, 로컬 포털에서 pmgr 카드·거절 사유(배정별)·재배정 확인.

## 2026-12-13 상태별 견적 목록·견적 알림

- `GET /api/v1/partner/quotes?status=`(DRAFT·SUBMITTED·APPROVED·REJECTED, 생략 시 전체, 최근 수정순 200건)를 추가했다. 접근 규칙은 기존 `quote_access`와 같다: Opportunity가 호출자 데이터 범위 안이어야 하고, 매니저·관리자가 아니면 본인 소유 Opportunity의 견적만. 항목에 `opportunityName`을 더한다. 기간 필터는 두지 않았다(호출자가 `updatedAt`으로 거름).
- 포털 알림: 매니저·관리자는 승인 대기(SUBMITTED) 견적, 매니저가 아닌 PRM 사용자는 최근 7일 안에 승인·반려된 본인 견적(결정: 7일, 읽음 처리 없음). 승인 후 ERP 인계 등으로 `updatedAt`이 바뀌면 7일이 다시 계산된다.
- 검증: e2e 159/159(신규 16건: 잘못된 status 400, 매니저·소유자 조회, 다른 파트너·범위 밖 매니저 미노출, 승인 후 APPROVED 목록, 전체 조회), `cargo test` 37/37, clippy `-D warnings`, `node --check`, 로컬 포털에서 pmgr 승인 대기 알림과 rep 승인 결과 알림 확인. e2e 첫 실행의 1건 실패는 앞 시나리오가 Opportunity 이름을 바꾼 데 따른 기대값 오류여서 기대값을 고쳤다.

## 2026-12-13 Deal 목록 Opportunity 단계

- 파트너는 Opportunity를 조회할 수 없어 ERP 주문 인계(WON 필요)가 막힌 이유를 알 수 없었다. Deal Registration 목록 항목에 전환된 Opportunity의 현재 단계 `opportunityStage`(전환 전 null)를 추가했다. 금액·확률 등 다른 Opportunity 정보는 넣지 않았다.
- 포털 Deal 목록에 "Opportunity 단계" 열을 추가했다.
- 검증: e2e 167/167(신규 8건: 전환 전 null, 전환 후 OPEN, 매니저 단계 변경 후 DISCOVERY 반영), `cargo test` 37/37, clippy `-D warnings`, `node --check`, 로컬 포털 p1 Deal 목록에서 열·값 확인. 첫 e2e 실행의 2건 실패는 테스트가 OPEN→PROPOSAL로 바로 바꾸려 한 것(전이 규칙상 OPEN→DISCOVERY 먼저)이어서 테스트를 고쳤다.

## 2026-12-13 매니저 견적 승인 대기 카드

- 매니저가 Deal마다 견적 패널을 열지 않고 승인할 수 있게 [파트너] 메뉴에 "견적 승인 대기" 카드를 추가했다(`GET /partner/quotes?status=SUBMITTED`). 카드에서 바로 승인(메모)·반려(사유 필수)한다. 매니저·관리자에게만 보인다. 서버 변경 없음.
- 검증: `node --check`, 로컬 포털에서 rep가 제출한 견적 2건을 pmgr가 카드에서 승인·반려하고 처리 후 목록이 비는 것을 확인했다(제출 견적은 로컬 테스트 DB에만 API로 생성).

## 2026-12-13 PRM 지표와 포털 페이지 응답 대응

- `GET /api/v1/partner/metrics`(매니저·관리자): 호출자 데이터 범위 안(관리자는 전사) Deal·Lead 배정·견적의 상태별 건수와 비율(%, 소수 1자리, 분모 0이면 null). 정의(기본안): Deal 승인율 = (APPROVED+CONVERTED)/(APPROVED+CONVERTED+REJECTED+CONFLICT), 전환율 = CONVERTED/(APPROVED+CONVERTED), 배정 수락률 = ACCEPTED/(ACCEPTED+DECLINED+EXPIRED, 기한 지난 미수락 포함), 견적 승인율 = APPROVED/(APPROVED+REJECTED). 전체 기간·회사 합계이며 기간·파트너별 분해는 대시보드 요구 확정 후 확장.
- 포털 [영업 분석]에 매니저용 "PRM 지표" KPI 카드 4개를 추가했다.
- 확인 중 발견한 기존 결함: 서비스 요청·고객 클레임·인사이트 목록 API가 페이지 응답(`{items,page,size,total}`)으로 바뀌었는데(8a46762·cac4dcf·ef6f394) 포털은 배열로 읽어 [서비스 요청]·[고객 클레임]·[영업 분석] 탭과 SLA·클레임 알림이 오류였다. `?size=100`으로 받아 `items`를 쓰도록 고쳤다.
- 검증: e2e 176/176(신규 10건: 파트너 403, 비율 범위, 견적 승인율 100.0, 범위 밖 매니저 빈 목록·null, 관리자), `cargo test` 38/38, clippy `-D warnings`, `node --check`, 로컬 포털 pmgr에서 PRM 지표(87.5%·14.3%·33.3%·100%, API 값과 검산 일치)와 서비스 요청·클레임 탭·알림 정상 표시 확인.

## 2026-12-13 포털 연락처 페이지 응답 대응

- 연락처 목록 API가 페이지 응답(`{items,page,size,total}`, e5b30bf)으로 바뀌어 포털 [고객 정보] 탭이 배열로 읽다 깨질 상태였다. `items`를 쓰도록 고쳤다.
- 포털이 호출하는 목록 API 응답 형태를 로컬 스택에서 전수 점검했다. 연락처 외(Lead·Opportunity·Deal·견적·견적 이력·환율·배정·배정 현황·타임라인)는 포털 읽기 방식과 일치했다.
- 검증: `node --check`, 로컬 포털 admin으로 8개 탭 전부 오류 없이 표시, 연락처 → Account 360 표시 확인.

## 2027-01-01 벤치마킹 동등성 기능 증분·UI/UX 보완

- **멀티 파이프라인**: `opportunities.pipeline_type`(`STANDARD`·`ENTERPRISE_OEM`·`CHANNEL`·`PROCUREMENT`) migration·필터·`GET /api/v1/pipelines`·대시보드 `byPipeline` 집계를 추가했다.
- **리드 자동 배정(리캐치)**: `crm.lead_routing_rules`·`/api/v1/lead-routing-rules`(등록·수정·조회)·`POST /api/v1/leads/:id/auto-route`(내부 담당 또는 파트너 배정, 감사 로그·Outbox 발행)를 추가했다.
- **한국형 영업일보(세일즈포인트)**: `crm.sales_daily_reports`·`/api/v1/daily-reports`(일별 활동 건수 자동 집계·초안·수정·제출·매니저 검토)를 추가했다. E2E에서 발견된 `crm:sales` 역할 상수 불일치를 `crm:sales-representative`로 정정했다.
- **파트너 MDF(PRM Phase 4)**: `crm.partner_mdf_requests`·`/api/v1/partner/mdf-requests`(FX 환율 고정·제출·승인/반려·증적 제출·종결, 회계·지급은 ERP 경계 유지)를 추가했다.
- **포털 UI/UX**: 다국어(`portal/i18n.js`, KO/EN 전환), Opportunity 칸반 보드·파이프라인 필터, 영업일보 탭, MDF 패널, 한국형 견적서 인쇄 미리보기(`@media print`), Account 360 하위 계층 트리, Forecast 수주·출하 달성률 바, 좁은 창 반응형 레이아웃·대화상자 중앙 정렬을 반영했다.
- 검증: `cargo clippy --all-targets -- -D warnings` 통과, `cargo test` 43/43 통과, 격리 PostgreSQL + 임시 JWKS E2E `RESULT pass=205 fail=0` 통과.

## 2027-01-01 벤치마킹 10점 환산 보완 (v0.3.0)

- **장기 공급 계약(Sales Agreements)**: `crm.sales_agreements`·`src/agreement.rs`(`/api/v1/sales-agreements`, 활성화/종결, `variance` 달성률 조회, FX 환율 고정).
- **파트너 등급/목표 & 리베이트 Projection**: `crm.partner_profiles`·`crm.partner_rebate_projections`·`src/partner_ext.rs`(`GET/PUT /partner/profiles`, `GET /partner/rebates`, `POST /partner/rebates/sync` 관리자 전용).
- **범용 품의·샘플·승인원**: `crm.approval_requests`·`src/approval.rs`(`GET/POST /approvals`, `submit`, `review`).
- **AI 인사이트 룰 엔진**: `POST /api/v1/insights/generate`(14일 이상 정체 기회, SLA 초과 요청, 협상 단계 기회 분석 → Human-in-the-loop 제안 생성).
- **포털 UX**: HTML5 드래그앤드롭 칸반, 4개 국어(KO/EN/ZH/ES) 선택기(`portal/i18n.js`), 견적서 인쇄(정식 번호·공급가액·VAT 10%·합계), Sales Agreement 달성률, 품의·승인원, 파트너 등급/리베이트 카드 반영.
- 검증: `cargo clippy --all-targets -- -D warnings` 통과, `cargo test` 43/43 통과, 격리 PostgreSQL + 임시 JWKS E2E `RESULT pass=223 fail=0` 통과.

## 2027-01-01 서비스 요청·클레임·영업 분석 100% 완성 (v0.4.0)

- **서비스 요청·SLA**: `GET /api/v1/service-requests/summary`(전체·미해결·초과·SLA 준수율), `GET /api/v1/service-requests/:id/sla-events`(SLA 이력 타임라인) 추가 및 포털 KPI·이력 패널 반영.
- **고객 클레임·QMS 이관**: `POST /api/v1/customer-claims/:id/triage`(분류 전이), `GET /api/v1/customer-claims/summary`(상태별 요약) 추가 및 포털 KPI·분류 버튼 반영.
- **영업 분석·통합 대시보드**: `GET /api/v1/dashboards/executive`(활성 장기 공급 계약·결재 대기 품의·AI 제안·활성 자동 배정 규칙 집계), 포털 통합 KPI·CSV 내보내기 추가.
- 검증: `cargo clippy --all-targets -- -D warnings` 통과, `cargo test` 43/43 통과, 격리 PostgreSQL + 임시 JWKS E2E `RESULT pass=234 fail=0` 통과.

## 2027-01-01 CRM·PRM 대시보드 화면·API 추가

- **백엔드 집계 API** (`services/ax-crm/src/dashboard.rs`):
  - `GET /api/v1/dashboards/crm-overview` (리드/기회 KPI, Lead 퍼널, 소스 분포, 단계별 현황, 월별 전망 vs 실적 추이, 팀 성과, 최근 Lead/기회/활동).
  - `GET /api/v1/dashboards/prm-overview` (Deal KPI/퍼널, Lead 배정·견적·MDF 분포, 파트너 등급/목표 리더보드, 최근 Deal/리베이트 Projection).
  - E2E에서 확인된 PostgreSQL `aggregate functions are not allowed in GROUP BY` 오류를 서브쿼리 구조로 정정.
- **포털 대시보드 UI** (`portal/dashboards.js`, `portal/crm.html`, `portal/crm-app.js`, `portal/i18n.js`):
  - 레퍼런스 5종 레이아웃(5단계 Lead Lifecycle, 트라페조이드 퍼널, 도넛, 세로 막대, 영역 추이, 반원 게이지, 분절 성과 바)을 외부 의존성 없는 인라인 SVG로 구현.
  - 상단 메뉴·사이드바에 `CRM 대시보드(#dashboard)`·`PRM 대시보드(#prm-dashboard)` 추가 및 기본 시작 화면으로 설정(파트너 전용은 `PRM 대시보드`).
- 검증: `cargo clippy --all-targets -- -D warnings` 통과, `cargo test` 44/44 통과, 격리 PostgreSQL + 임시 JWKS E2E `RESULT pass=239 fail=0` 통과.

## 2027-01-01 ADR-CRM-001 통합 거래처 마스터 (Customer·Partner 1~3단계)

- **ADR 초안.** `domains/core/adr-unified-account-master.md` (Salesforce `IsPartner`, Dynamics 365 `Relationship Type`, SAP S/4HANA `BP Role` 벤치마킹 기반).
- **1단계.** `GET /api/v1/accounts?role=CUSTOMER|PARTNER|BOTH&q=` 역할 필터 및 포털 [고객 정보] 상단 세그먼트 탭(`전체 | Customer | Partner | 겸용`)·역할 배지 반영.
- **2단계.** `crm.account_relationship_profiles` migration·`PATCH /api/v1/accounts/:customer/roles`(감사 로그 기록)·Account 360 `relationship` 객체 통합·포털 역할 변경 UI 반영.
- **3단계.** `integration.rs`에서 `com.ax.mdm.partner.created.v1` / `updated.v1` 소비 시 활성 `CUSTOMER`·`PARTNER` 역할 모두 반영하도록 확장하고 `domains/core/mdm-request-crm.md`에 공식 계약 요청 추가.
- 검증: `cargo clippy --all-targets -- -D warnings` 통과, `cargo test` 44/44 통과, 격리 PostgreSQL + 임시 JWKS E2E `RESULT pass=248 fail=0` 통과.

## 2027-01-01 사용자 가이드 3탭 (STD-UI-10)

- 포털이 정적 HTML이라 React 컴포넌트 대신 `portal/crm-guide.js`(창)·`crm-guide-data.js`(내용)로 구현했다.
- 진도 API `GET·PATCH /api/v1/me/playbook-progress`, 테이블 `crm.playbook_progress`.
- `sales_forecasts.item_id`·공급계약 품목은 `item_projections.id` 값이다. SCM 발행 payload 에 내부 키가 실리는지 확인이 필요하다.
- 작성자가 자기 영업일보를 검토하고 자기 품의를 승인할 수 있다. 직무분리 여부는 미결정이다.

## 2027-01-02 B2B To-Be Manual Phase 1~4 구현·검증

- **Phase 1 (KPI 관리·Stage 이력·Sales Meeting)**: `migrations/20270102000003_create_kpi_and_stage_history.sql`, `src/kpi.rs`(`GET /kpis/summary`, `PUT /kpis/targets`, `GET /kpis/:code/trend`, `GET /sales-meeting`), `src/sales.rs`(`change_stage`에서 `crm.opportunity_stage_history` 기록).
- **Phase 2 (영업 리포트·Win/Loss 사유 코드 14종)**: `migrations/20270102000004_create_sales_reports_and_win_loss.sql`, `src/report.rs`(`GET /win-loss-codes`, `GET·POST /reports`, `PATCH /reports/:id`, `POST /reports/:id/publish`), `sales.rs`(`Stage.reasonCode` 저장).
- **Phase 3 (Lead BANT+Partner·Stage 체크리스트·My Task)**: `migrations/20270102000005_create_sales_activities_and_bant.sql`, `src/activity.rs`(`POST /leads/:id/bant`, `GET /opportunities/:id/activities`, `POST /opportunities/:id/activities/:activityId/complete`, `GET /my-tasks`).
- **Phase 4 (MDM 3대 데이터 품질 지표)**: `src/mdm.rs` `quality_summary`에 `scores` (`completeness`, `validity`, `accuracy`) 추가.
- **포털 UI** (`portal/crm-app.js`): Lead `[BANT 평가]`·등급 컬럼, Opportunity `[체크리스트]` 패널, MDM 데이터 품질 3대 지표 KPI 카드, 영업 분석 내 KPI 관리·Sales Meeting·영업 리포트 카드 추가.
- **검증**: JS 괄호 균형 6/6 통과, `cargo clippy --all-targets -- -D warnings` 통과, `cargo test` 44/44 통과, 격리 Postgres + 임시 JWKS E2E `RESULT pass=284 fail=0` 통과, 라이브 데몬 재기동(`4060` health 200, `3003` portal 200).

## 2027-01-02 MDM 영업 기준정보 마스터 (KPI·Win/Loss 코드·Stage 체크리스트)

- `migrations/20270102000006_create_sales_criteria_masters.sql` (`crm.win_loss_codes`, `crm.stage_activity_templates`).
- `kpi.rs` (`GET /kpis/targets`, `DELETE /kpis/targets/:id`), `report.rs` (`PUT /win-loss-codes`, `DELETE /win-loss-codes/:id`, 기본 14종 자동 시드), `activity.rs` (`GET·PUT /stage-templates`, `DELETE /stage-templates/:id`, 기본 15종 자동 시드).
- 포털 `MDM > 영업 기준정보 (KPI·사유·체크리스트)` 7번째 서브 탭 추가 (`portal/crm-app.js`) — 등록·수정·삭제 지원.
- 검증: JS 6/6 균형, `cargo clippy --all-targets -- -D warnings` 통과, `cargo test` 44/44 통과, 격리 E2E `RESULT pass=292 fail=0`, 라이브 데몬 재기동(`4060` 200, `3003` 200).

## 2027-01-02 전용 KPI 리포트 페이지 (`kpi-report.html` / `kpi-report.js`)

- `대시보드` 상단 및 `영업 분석 > KPI 관리` 카드에 **`KPI 리포트 ↗`** 버튼 추가 (전체 로그인 사용자 노출, 파트너 전용 계정 숨김).
- 새 창 오픈 (`window.open`), 상단 **`메인으로 돌아가기`** 버튼 (`window.close()` + 미닫힘 시 `./crm.html#dashboard` 복귀).
- 2페이지 A4 가로 인쇄(`@media print`): 1p(5대 KPI 스파크라인/바늘 게이지 + 12개월 목표 대비 실적 막대/목표선 + 전환·SLA 미니 도넛), 2p(파이프라인 레이더 차트 + Deal Class A/B/C + Win/Loss 반원 게이지/표 + MDM 3대 품질 게이지 + 전망 vs 실적 이중 영역 + Sales/Partner 랭킹).
- 검증: JS 7/7 균형, 라이브 `kpi-report.html=200`, `kpi-report.js=200`, API `ready`.
