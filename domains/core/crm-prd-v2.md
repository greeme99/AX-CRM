# AX-CRM 개발 계획 PRD v2.3 (PRM 통합 범위 보완, D1~D7 확정)

- 작성일: 2026-12-12 (v2.1: 통합 개발 계획 반영, v2.2: D1~D7 확정 결정 반영, v2.3: PRM 통합 범위 보완)
- 근거: 사용자 제공 `CRM 솔루션 개발 참조.md`, AX-EP-STD-001 v1.4, EDP-SPEC-028, 승인된 Rust 전환 계획(`rust-migration-plan.md`)
- 실행 계획: `development-plan.md` (Phase 0 마무리 작업 T1~T6, 7단계 산출물 매핑, 결정 트리)
- 상태: 결정 D1~D7 2026-12-10 확정(13장). Phase 0 마무리 진행 중(T1~T3 완료, T4~T6 남음). 비차단 미결은 Q5 하나
- 용어: PRD(제품 요구사항 문서), RBAC(역할 기반 접근 제어), S&OP(판매·운영 계획), MDM(기준정보 관리), SCM(공급망 관리), i18n(다국어 처리)

## 1. 한 줄 요약

참조 문서의 5대 설계 포인트는 **현재 Rust 구현 위에 단계적으로 추가**할 수 있다. 다만 두 가지는 AX-EP 공통규칙과 충돌하므로 그대로 따르지 않는다. 거래처 마스터는 ERP·MDM이 소유하므로 CRM은 계층을 "겹쳐 보기(overlay)"로만 관리하고, UI는 shadcn/ui 대신 AX-EP 표준(`mother-portal.css` + `ax-common.js`)으로 고정한다.

## 2. 문제 정의

현재 AX-CRM은 영업기회를 **단일 파이프라인**(DISCOVERY→PROPOSAL→NEGOTIATION→WON/LOST)과 **회사 단위 경계**(`company_code`)로만 관리한다. 대기업 부품 수주형(샘플→승인원→초도양산→본수주), 리셀러 채널형, 정부 조달형은 단계가 서로 달라 한 파이프라인에 억지로 넣으면 단계별 필수 정보가 누락되고 파이프라인 합계가 왜곡된다. 또 6개 해외 판매거점·사업부가 같은 회사코드 안에서 서로의 데이터를 볼 수 있어 보안 위험이 있고, 금액이 단일 통화라 전사 파이프라인을 기준 통화로 합산할 수 없다.

## 3. 목표 (측정 가능한 결과)

| # | 목표 | 측정 방법 |
|---|---|---|
| G1 | 파이프라인 유형별 단계·필수 입력이 서버에서 강제된다 | 유형별 단계 전이·필수 필드 누락 거부 테스트 100% 통과 |
| G2 | 거점·사업부 경계 밖 데이터가 API에서 노출되지 않는다 | 교차 거점 조회·수정 침투 테스트 누출 0건 |
| G3 | 전사 파이프라인을 기준 통화로 합산할 수 있다 | 현지 통화 금액 × 환율 = 기준 금액 검증, 대시보드 합계 일치 |
| G4 | CRM이 ERP 기능(재고·회계·생산)을 소유하지 않는다 | 신규 테이블 중 ERP 원천 데이터는 전부 읽기 전용 Projection |
| G5 | 모든 화면이 AX-EP UI 공통규칙을 지킨다 | STD-UI-00~09 점검표 10/10 |

## 4. 하지 않을 것 (Non-Goals)

| 항목 | 이유 |
|---|---|
| CRM 안의 거래처·품목 마스터 원본 관리 | MDM·ERP가 기준정보 소유자다. CRM은 이벤트로 받은 Projection만 쓴다 |
| 재고·회계·채권 원장, 생산 지시 | ERP·MES 영역. CRM은 실적을 읽기 전용으로 보여 주기만 한다 |
| 수요예측(Demand Forecast)·S&OP 확정 | SCM 소유(`com.ax.scm.demand-forecast.published.v1`, `sop.approved.v1`). CRM은 영업 물량 전망을 SCM에 입력으로 보낸다 |
| shadcn/ui 등 별도 UI 라이브러리 도입 | STD-UI-07이 `ax-common.js` 한 줄 로드와 공통 CSS를 강제한다 |
| Salesforce Experience Cloud 자체 도입 | AX-EP 공통 Portal·Keycloak·외부 사용자 정책과 별도 제품을 중복 도입하지 않는다. PRM 기능은 `prm-integration-plan.md`에 따라 단계적으로 구현한다 |

## 5. 참조 문서 → AX-CRM 적용 판정

| 참조 포인트 | 현재 상태 | 적용 방식 | 공통규칙 영향 |
|---|---|---|---|
| ① 멀티 파이프라인 | 단일 단계 enum | `pipeline_type` + 파이프라인 정의 테이블(단계·순서·필수 필드). 기존 데이터는 `STANDARD` 유형으로 이관 | OpenAPI 필드 추가(하위 호환), `opportunity.won.v1`에 `pipelineType` 선택 필드 추가 → IMP 등록 요청 |
| ② 계층형 거래처 + RBAC | `company_code` 경계, 계층 없음 | ERP·MDM에 부모 거래처가 없으므로 CRM 로컬 `account_hierarchy`(erp_customer_id 기준 overlay). 데이터 범위는 Keycloak 다중값 속성에서 온 JWT 클레임 `sales_org_codes`·`business_unit_codes`로 행 단위 필터(13장 D3·D5) | Keycloak 사용자 속성·매퍼 추가 → IMP 요청 필요 |
| ③ ERP 경계 | 고객 Projection, 수주·출하·인보이스 타임라인 | 현행 원칙 유지. MDM 품목·파트너 이벤트 Projection 추가. 채권(미수금)은 ERP 이벤트가 없어 보류 | MDM 이벤트 구독 등록, ERP 채권 이벤트는 ERP 담당과 협의 |
| ④ 다국어·다통화 | 한국어 하드코딩, 단일 통화 | UI 문자열을 `portal/i18n/{ko,en,zh,es,vi,th,pt}.json`으로 분리. 금액은 현지 통화 + 기준 통화 금액 + 적용 환율·환율일 동시 저장 | 환율 원천 이벤트 없음 → CRM 관리자 일자별 환율 입력표, 기준 통화 KRW(13장 D4) |
| ⑤ 단계별 개발 + UI 고정 | Phase 0 진행 중 | 아래 7장 4단계로 분할 | UI는 AX-EP 표준으로 고정 |

## 6. 사용자 스토리

**영업 담당자 (crm:sales-representative)**
- 대기업 부품 영업 담당으로서, 샘플 제출·승인원·초도양산 단계를 따로 관리하고 싶다. 그래야 본수주 전에 어느 관문에서 막혔는지 보인다.
- 해외 거점 담당으로서, 현지 통화(USD, VND 등)로 금액을 입력하고 싶다. 그래야 환산 실수 없이 견적을 낸다.
- 담당자로서, 내 거점 거래처와 영업기회만 보고 싶다. 다른 거점 데이터가 보이면 안 된다.
- 담당자로서, 칸반 보드에서 카드를 옮겨 단계를 바꾸고 싶다. 필수 정보가 빠졌으면 이유를 바로 보고 싶다.

**영업 관리자 (crm:sales-manager)**
- 관리자로서, 본사-해외법인-사업부 계층으로 거래처 실적을 묶어 보고 싶다.
- 관리자로서, 품목별 견적 버전 이력과 월별 예상 물량을 승인해 SCM에 보내고 싶다.

**경영진 (`platform:executive` 역할 = 전사 범위)**
- 경영진으로서, 전 거점 파이프라인을 기준 통화로 합산한 대시보드를 보고 싶다.

**예외 상황**
- 환율이 없는 날짜의 금액 저장 요청은 거부되고 사유가 보인다.
- 범위 클레임이 없는 토큰은 전사 조회가 아니라 기본 거부로 처리된다. 목록은 빈 결과, 단건은 404 (13장 D5).

## 7. 단계별 개발 계획

### Phase 0. Rust 기반 전환 (기 승인, 마무리 단계)
- 완료: Rust 서비스(인증·인가 분리, Problem 응답, 멱등성, Outbox, 34개 API, 이벤트 수신·Archive 중계), 포털 UI(`portal/crm.html`·`crm-app.js`·`crm-sso.js`), 1차 보안 검토 반영, T1 운영 모드 `OIDC_AUDIENCE` 강제, T2 단위 테스트 보강, T3 포털 CSP. `cargo test` 18건·API E2E 60건 통과(임시 JWKS + 일회성 DB)
- 남음 (`development-plan.md` 5장): T4 STD-UI 브라우저 점검, T5 실 Keycloak PKCE·공유 DB 관통 E2E, T6 PR. 로그아웃 시 `id_token_hint` 전달은 `ax-common.js` 소관이라 별도 협의
- 외부 선행 조건: IMP 요청서(`imp-request-keycloak-crm.md`) R1 `ax-crm-web` PKCE 클라이언트·R2 `crm:*` 역할 시드 (T5 전)
- 완료 조건 (D1·D6): Keycloak에 `crm:*` 역할·CRM 클라이언트 등록, 로컬 공유 Postgres+Keycloak에서 PKCE 로그인·34 API·401/403 E2E fail 0, ERP·QMS 연동은 Outbox/Inbox 기록까지 확인, OpenAPI 34 ops 응답 동등, STD-UI 점검표 10/10

### Phase 1. 거래처·담당자 + 데이터 범위 RBAC
- `account_hierarchy` (erp_customer_id, parent_erp_customer_id, level: GROUP/HQ/SUBSIDIARY/DIVISION/PLANT, country_code)
- MDM `partner.created/updated.v1` Projection (국가·통화·역할)
- 데이터 범위: 영업기회·리드·거래처에 `sales_org_code`, `business_unit_code` 컬럼. 토큰 클레임 `sales_org_codes`·`business_unit_codes` 배열에 포함된 행만 조회·수정. 전사 범위는 역할(`platform:executive`·`crm:admin`)로만 부여하고 `*` 같은 와일드카드 클레임은 쓰지 않는다. 범위 클레임이 없으면 기본 거부(목록 빈 결과, 단건 404), `company_code` 경계는 항상 적용
- Account 360 화면(계층 트리 + 타임라인 + 담당자)
- i18n 리소스 구조 도입 (ko·en 우선)
- 검증: 교차 거점 침투 테스트, 계층 순환 참조 거부 테스트

### Phase 2. 멀티 파이프라인·영업활동
- `pipeline_definitions`(type, stage_code, seq, required_fields JSON, win/lost 여부), 초기 4종: STANDARD, OEM_PART, CHANNEL, PROCUREMENT
- 단계 전이 정책을 정의 테이블 기반으로 일반화 (`policy.rs` 확장)
- 칸반 보드 UI, 영업일보(일자별 Interaction 집계)
- 리드 자동 배정 규칙(국가·제품군 → 담당 거점) — P1
- PRM MVP: 파트너 Deal Registration, 본사 중복·채널 충돌 심사, 승인·보호기간, Lead Distribution, Opportunity 전환
- 검증: 유형별 전이·필수 필드 테스트, 기존 STANDARD 데이터 무손실 이관

### Phase 3. 품목별 견적·물량 전망
- `quotes`(버전, 상태 DRAFT/SUBMITTED/APPROVED/SUPERSEDED), `quote_lines`(MDM 품목, 수량, 단가, 현지 통화)
- 다통화: `amount_local`, `currency`, `amount_base`, `base_currency`, `fx_rate`, `fx_date`
- `sales_forecasts`(거래처 × 품목 × 월 × 수량), 승인 시 `com.ax.crm.sales-forecast.submitted.v1` 발행 → SCM 수요예측 입력
- 견적은 CRM이 초안·버전·승인·공식 견적번호 채번까지 소유한다. ERP로는 견적을 넘기지 않고, 수주 확정 시 `erp-handoff.requested.v1`(`handoffType=SALES_ORDER`)만 인계한다 (13장 D2)
- PRM 주문 요청: 파트너는 승인된 표준 품목·단가로 Quote 초안을 만들고, CRM 승인 후에만 ERP 수주 Handoff를 요청한다. 재고·여신·세금·복잡한 할인 계산은 ERP 소유다.
- 검증: 환산 정확도, 버전 불변성(승인 후 수정 불가), SCM 이벤트 계약 테스트

### Phase 4. ERP 실적 연동·경영진 대시보드
- 출하·매출·인보이스 실적 Projection 확대 (채권은 ERP 이벤트 확보 시)
- 경영진 대시보드: 기준 통화 파이프라인, 유형별 단계 전환율, 전망 대비 실적
- PRM 고도화: 파트너별 목표·Deal 전환율·Lead 수락률·MDF 집행·리베이트 결과를 ERP 실적 Projection과 함께 제공한다. 지급 전표와 리베이트 원장은 ERP가 소유한다.
- 검증: Projection 멱등성, 대시보드 합계 = 원장 합계

### PRM 통합 계획

세부 데이터 소유권, 후보 API·Event, 외부 사용자 보안, 단계별 인수조건은 `domains/core/prm-integration-plan.md`를 따른다. Salesforce의 Sales Cloud·Experience Cloud는 참조 제품일 뿐 AX-EP 표준 구현으로 확정하지 않는다.

## 8. 요구사항 우선순위

| 우선순위 | 요구사항 | 인수 조건 |
|---|---|---|
| P0 | 데이터 범위 RBAC (API 레벨) | 범위 밖 ID 직접 조회 시 404, 목록에 미노출, 감사 로그 기록 |
| P0 | 파이프라인 유형별 단계·필수 필드 강제 | 필수 필드 누락 전이는 400 Problem, 미정의 단계는 409 |
| P0 | 현지·기준 통화 동시 저장 | 환율 없으면 422, 저장 후 기준 금액 재계산 없음(이력 보존) |
| P0 | ERP·MDM 원천 데이터 읽기 전용 | CRM API에 해당 쓰기 엔드포인트 없음 |
| P1 | 칸반·영업일보·리드 자동 배정 | 배정 규칙 미일치 시 큐 대기 |
| P1 | i18n 7개 언어 | 하드코딩 문자열 0건 (점검 스크립트) |
| P2 | 파트너 포털, 품의 결재 연동, 장기 공급계약(Sales Agreement) | 설계만 반영, 구현 제외 |

## 9. 인터페이스 경계 (유관 모듈)

| 상대 | 방향 | 수단 | 상태 |
|---|---|---|---|
| ERP | ERP→CRM | 고객·수주·출하·인보이스·인계완료 이벤트 | 구현됨 |
| ERP | CRM→ERP | `erp-handoff.requested.v1` (`handoffType=SALES_ORDER`만, QUOTATION 인계 폐지) | 구현됨, 공용 event-schema `handoffType` 추가는 IMP 요청 R4 |
| MDM | MDM→CRM | `item.*`, `partner.*` 이벤트 | Phase 1·3 신규 구독 |
| SCM | CRM→SCM | `sales-forecast.submitted.v1` | Phase 3 신규, IMP 등록 필요 |
| QMS | 양방향 | 클레임 이관·상태 변경 | 구현됨 |
| Keycloak | — | `sales_org_codes`, `business_unit_codes` 클레임, `crm:*` 역할, `ax-crm-web` 클라이언트 | Phase 0·1, IMP 요청서 `imp-request-keycloak-crm.md` R1~R3 |

## 10. 성공 지표

- 선행: 유형별 파이프라인 사용률(신규 기회 중 STANDARD 외 유형 비율 60% 이상, 도입 1개월), 필수 필드 누락 거부율 감소 추세, 칸반 단계 변경 건수
- 후행: 기준 통화 대시보드 합계와 ERP 수주 실적 간 차이 원인 추적 가능 비율 100%, 거점 간 데이터 노출 사고 0건, 영업 전망 → SCM 반영 리드타임 단축

## 11. 플러그인 사용 현황

- dev-project-planning: Phase 0~4를 7단계 산출물(SRS~테스트 보고서)에 매핑 (`development-plan.md` 3장)
- dev-plan-doc-creation: 결정 트리·확인 게이트 적용, 13장 Round 1·2 구성
- superpowers:writing-plans: Phase 0 마무리 작업 T1~T6와 검증 명령 작성 (`development-plan.md` 5장)
- write-spec: 이 문서 구조(PRD)에 적용
- show-me-the-prd, Context7: 이 PC 세션에 설치·연결되어 있지 않아 사용하지 못했다. Context7이 연결되면 Phase별 착수 시 axum·sqlx 최신 문서 확인에 쓴다

## 12. 위험

- Keycloak·이벤트 스키마 변경은 IMP 담당 소관이라 일정이 외부 승인에 묶인다
- 계층 overlay는 ERP 고객 마스터와 어긋날 수 있다 (ERP에서 고객 비활성화 시 overlay 정리 규칙 필요)
- D2에 따라 공용 event-schema에 `handoffType` 필드가 추가되어야 한다(IMP 요청 R4). 반영 전까지 ERP는 CRM 제안 계약(`crm-event-proposals.yaml`) 기준으로 수신한다

## 13. 확정 결정 (2026-12-10)

| # | 주제 | 확정 내용 |
|---|---|---|
| D1 | 진행 순서 | Phase 0(Rust 전환) 선완료 후 Phase 1. 완료 조건에 Keycloak `crm:*` 역할·CRM 클라이언트(`ax-crm-web`) 등록 포함 |
| D2 | 견적 소유권 | CRM이 견적 초안·버전·승인·공식 견적번호까지 소유. ERP에는 `SALES_ORDER`만 인계하고 QUOTATION 인계는 폐지. 공용 event-schema에 `handoffType` 추가를 IMP에 요청 |
| D3 | 거점·사업부 권한 | Keycloak 다중값 사용자 속성 `sales_org_codes`·`business_unit_codes`(기존 `plant_codes` 매퍼 방식). 전사 범위는 `platform:executive`·`crm:admin` 역할, `*` 클레임은 쓰지 않음 |
| D4 | 통화·환율 | 기준 통화 KRW(보조 USD). CRM 관리자가 일자별 환율 입력표를 관리하고, 저장 시 환율·환율일을 고정 |
| D5 | 범위 클레임 없는 토큰 | 기본 거부. 목록은 빈 결과, 단건은 404. `company_code` 경계는 항상 적용 |
| D6 | Phase 0 E2E 범위 | 로컬 공유 Postgres+Keycloak에서 PKCE 로그인·34 API·401/403 검증. ERP·QMS는 Outbox/Inbox 기록까지 |
| D7 | IMP 요청 방식 | 요청서는 Claude가 초안, 사용자 검토 후 IMP 담당에 전달. realm 파일은 AX-CRM이 직접 수정하지 않음 |

### 비차단 미결

| # | 질문 | 권장안 | 답할 사람 |
|---|---|---|---|
| Q5 | 4종 파이프라인 단계 정의 확정 | 참조 문서 단계를 초기값으로 사용, 운영 중 관리자 조정 | 영업 현업 |
