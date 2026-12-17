# CONTEXT NOTES (core)

작업 중 결정과 근거를 append한다. (전역 CLAUDE.md §7)

## 2026-07-19

- 사용자가 「AX-Platform 기반 AX-CRM 구축 계획」의 구현을 요청했다.
- 확정 제품 방향은 균형형 CRM, 내부 기록·수신 API, ERP 견적·수주 소유, Backend 우선 2단계, Human-in-the-loop 보조형 AI다.
- CRM은 Lead·Opportunity·Contact·Interaction·Service Request·Customer Claim 접수를 소유한다.
- ERP는 정식 고객·신용·가격·견적·수주·청구 원본을 소유하고 QMS는 품질조사·NCR·CAPA·8D 원본을 소유한다.
- 중앙 ADR에는 CRM G0 승인이 없고 `AX-CRM/domains/core`는 템플릿 상태였다.
- 사용자 승인은 G0 작성 근거로 기록한다. 계획에 명시된 Claude·EA 추인, 개인정보 보존정책, 역할·직무분리, ERP·QMS 계약 승인이 없으므로 G1 제품 코드 착수는 차단한다.
- `project-workflow`와 `ponytail`을 적용해 초기 Microservice, 독립 Web, 외부 채널 Connector와 자동 의사결정 AI를 제외한다.
- G0 Candidate로 Context Map, 데이터 소유권, 상태전이, OpenAPI, Event Proposal, E2E 시나리오, Platform 요청서와 추인 요청서를 작성했다.
- OpenAPI 34개 Operation, 내부 Reference 163개, 쓰기 API 21개 멱등성, CRM 발행 Event 9종 검증이 통과했다.
- Learning Loop 구조 검증이 통과했고 승인 전 `apps/crm`·`apps/crm-web`이 생성되지 않았음을 확인했다.
- `ponytail-review`에서 중복 Event 설명 문서를 제거하고 상세 YAML과 등록 요청서만 유지했다.
- Evaluator 판정은 `Conditional Pass for Ratification`이며 개인정보·역할·ERP·QMS 계약·Claude·EA 승인이 G1 차단 조건이다.
- 사용자가 Claude 토큰 리프레시 대기 기간에 사용자 승인을 전제로 G0~G3 개발을 진행하도록 명시적으로 지시했다.
- 권한 우선순위 1을 근거로 G0 Gate를 `User-Authorized Pass for G0~G3`로 전환했다. Claude·EA 추인과 ERP·QMS Owner 계약은 Governance Debt로 유지한다.
- 개인정보 Hard Delete·Export와 실 외부 전송은 차단하고 Mock·Shadow Adapter까지만 허용한다.
- `AX-Platform/platform/apps/crm`에 NestJS 10·Prisma 6·PostgreSQL `crm` Schema 기반 Backend를 만들었다.
- G1 공통기능은 OIDC·CRM RBAC·회사 경계, RFC 9457, DB 멱등성, 낙관적 Version, AuditLog, Transactional Outbox, Inbox와 Health·Readiness다.
- G2는 Lead·Contact·Opportunity·Interaction, ERP Handoff, Service Request·SLA, Customer Claim·QMS 인계, Customer 360 Projection과 Human-in-the-loop AI Mock을 포함한다.
- ERP·QMS·WMS 소비 Event는 Mock·Shadow에만 사용한다. Outbox Relay는 네트워크를 호출하지 않고 `liveExternalDelivery: false` 증적만 남긴다.
- CRM 타입검사·빌드와 17개 테스트가 통과했다. OpenAPI 34개 Operation·21개 쓰기 멱등성·163개 Reference와 CRM Event 9종 검증도 통과했다.
- 완료 감사에서 ERP Customer 없이도 가능한 Opportunity `WON`과 Event 필수 필드의 불일치를 발견해 `erpCustomerId`를 선택 필드로 정정했다. ERP Handoff에는 계속 필수다.
- Opportunity 예상금액은 Decimal(18,4) 범위의 0 이상 문자열만 허용하도록 DTO와 OpenAPI를 일치시켰다.
- QMS 5개, WMS 23개, PLM 35개 관용 테스트가 통과했고 ERP 타입검사·빌드가 통과했다.
- ERP와 WMS가 기본 Prisma Client 출력 경로를 공유하는 기존 충돌을 발견했다. 각 Owner Client를 순차 생성해 회귀검사를 분리했고, WMS Client를 마지막으로 복원했다. 다른 시스템 소스·Schema·계약은 수정하지 않았다.
- Workspace 의존성 복구는 `pnpm install --ignore-scripts`로 수행했다. 기존 `pnpm-workspace.yaml`의 `allowBuilds` placeholder는 플랫폼 소유이므로 수정하지 않았다.
- `ponytail-review` 결과 삭제할 투기적 추상화나 중복 의존성이 없어 `Lean already. Ship.`으로 판정했다.

## 2026-07-19 [비준 완료 — Claude 주 책임자 + EA] CRM G0 (06 ADR-018)

배포(apps/crm·스키마 crm)·소유권(Lead·Opportunity·Contact·Interaction·Service Request·클레임 접수)·경계(고객마스터/가격/견적/수주/청구=ERP, 품질 판정=QMS) 모두 05 §3.2와 정합해 승인. 06 ADR-018로 Baselined.

**Platform Team 처리 완료.** CRM 발행 9종을 중앙 카탈로그에 등록(`packages/event-schema/src/crm-events.ts`, v0.5.0). CRM이 필요로 한 ERP 회신 2종(`erp.customer.updated.v1`·`erp.crm-handoff.completed.v1`)도 ERP 계약으로 등록 — 발행 구현은 ERP(Claude) backlog.

**[정정 반영 요청]** CRM이 소비 선언한 `com.ax.qms.customer-claim.status-changed.v1`이 QMS 발행 목록에 없었다. QMS 발행 이벤트로 확정·등록했으니 CRM 소비 계약은 그대로 유효하다. 추가 조치 불필요.

**G1 착수 선행조건.** 개인정보 보존·삭제·Export 정책 승인, CRM 역할·직무분리·민감도 정책 승인. 이 2건 승인 전에는 apps/crm 착수 금지.

## 2026-07-21. 승인 후 Pending 정리 착수

- 06 ADR-018의 Claude 주 책임자·EA 비준 완료 기록을 미반영 체크리스트와 G0 승인 문서에 동기화한다.
- 06 ADR-020에 따라 Wave 1 완료 증적 전 Web·G4·실 Adapter 신규 착수는 제외하고 기존 계약과 Backend 회귀검증만 수행한다.
- ADR-018 비준 상태를 `checklist.md`, `g0-approval.md`, `g0-development-plan.md`, `task-plan.md`에 반영했다.
- CRM TypeScript strict, Nest build와 테스트 17건이 통과했다.
- 잔여 Pending은 개인정보·역할 정책, Unified Portal Shell, 실 Adapter·Pilot과 G4이며 Wave 1 완료 및 별도 승인 전 착수하지 않는다.

## 2026-07-26 R-6 Event Archive CRM 착수

- 문서 26 §3.1·§5를 기준선으로 사용한다. Archive는 소비자가 아니므로 CRM Event의 소비자 수·부채 등급·G3 Shadow 범위는 변하지 않는다.
- 기존 `relayShadow`는 업무 전달 증적 경계로 유지한다. Archive 재시도는 별도 배치에서 `archived_at`만 갱신하며 `published_at`·`attempts`를 공유하지 않는다.
- 문서 26 §9.3의 CRM 개인정보 보관 승인 전제는 유지한다. 개발 환경의 전송 검증은 `AUTH_MODE=dual`에 한정하고, 운영 활성화는 개인정보 정책과 도메인 서비스 IAM 계약이 확정된 뒤다.

## 2026-07-26 R-6 Event Archive CRM 정적 검증

- CRM Outbox Prisma에 `archivedAt`을 추가하고, `ArchiveRelay`를 기존 `relayShadow`와 분리해 2초 주기로 실행한다. Archive 전달은 `archived_at`만 갱신한다.
- Archive HTTP 503은 상태를 갱신하지 않고, 200 재시도는 `archivedAt`만 갱신하는 테스트로 고정했다. Shadow의 `publishedAt`·`attempts` 계약은 변경하지 않았다.
- Prisma validate와 CRM build·테스트 19건이 통과했다.
- 개인정보 보관 정책과 CRM 전용 서비스 계정 IAM 기준선이 승인되기 전에는 운영 Archive를 활성화하지 않는다. Archive는 P-B9상 소비자가 아니다.

## 2026-07-26 R-6 Archive IAM 정합화

- Claude가 확정한 `svc-event-archive` 서비스계정 기준에 맞춰 Archive Relay를 client_credentials 토큰과 exp-30s 캐시 방식으로 정합화했다. CRM 포트는 Archive 4050과 충돌해 런타임 기동은 하지 않았다.
- CRM 개인정보 보관 정책 승인 전제는 유지한다.

## 2026-07-29 CRM Web Workbench 착수

- 사용자 승인으로 CRM Web을 별도 작업으로 착수한다. Context의 Web 별도 Gate는 이번 사용자 승인으로 Workbench 범위에 한해 해소한다.
- 범위는 Lead 생성·자격전환, Opportunity의 승인된 전진 Stage 전환과 Service Request·Customer Claim 현황 조회다.
- ERP Handoff, QMS Claim 인계·종결, Contact 개인정보 변경은 제외한다. 외부 원본과 민감 개인정보 경계를 Web에서 확장하지 않는다.
- CRM API가 CORS를 열지 않으므로 Next.js 서버 측 고정 업스트림 프록시를 둔다. Access Token은 브라우저 세션에만 두며 비밀·암호·토큰을 코드나 문서에 기록하지 않는다.
- 중앙 버전 고정 부재에 따라 PLM·WMS Web과 동일한 Next 16.2.10·React 19.2.4·Tailwind 4를 사용한다. 개발 포트는 API 4060과 구분되는 3003으로 둔다.
- 구현: `apps/crm-web`에 Lead·Opportunity Workbench와 `/api/crm/[...path]` 고정 업스트림 프록시를 추가했다. 프록시는 Authorization·Idempotency-Key·If-Match-Version만 전달한다.
- 검증: `pnpm --filter @ax/crm-web typecheck`, `pnpm --filter @ax/crm-web build`가 통과했다. `http://127.0.0.1:3003/`, `/api/crm/health`, `/api/crm/leads?size=1`는 모두 200이다.
- 런타임: 최종 프로덕션 빌드를 포트 3003에서 실행했다. Web은 CRM API 4060의 인증·회사경계·업무 역할 정책을 변경하지 않는다.

## 2026-07-29 MES 룩앤필 정렬 착수

- 사용자가 제공한 MES 화면과 동일한 업무 포털 룩앤필을 PLM·WMS·CRM·QMS Web에 적용하도록 명시 승인했다.

## 2026-07-29 MES 룩앤필 정렬 완료

- CRM Web에 2단 네이비 헤더, CRM 좌측 업무 메뉴, 밝은 캔버스와 상태 KPI 카드 스타일을 적용했다. Lead·Opportunity API와 브라우저 세션 토큰 보관 방식은 변경하지 않았다.
- `pnpm --filter @ax/crm-web typecheck`, 프로덕션 빌드, Learning Loop, 포트 3003 렌더링을 확인했다. Ponytail 검토 결과 신규 의존성·공용 추상화 없이 기존 앱 범위만 바꾼 최소 변경이므로 `Lean already. Ship.`으로 판정했다.
- 이번 CRM 변경은 Web 레이아웃·CSS에 한정한다. API 프록시, Lead·Opportunity 업무, OIDC 토큰 세션 보관, Event·DB·도메인 계약은 변경하지 않는다.

## 2026-12-12 PRM Quote 초안 증분

- 승인된 Opportunity에 파트너가 Quote 초안과 라인 항목을 등록·조회할 수 있도록 `partner_quotes`와 `partner_quote_lines`를 추가했다.
- Quote는 CRM의 초안·버전 경계만 관리한다. 표준가격 계산, 재고·여신 확인, ERP 수주 생성은 ERP 연계 증분으로 분리했다.
- 파트너 사용자는 Opportunity 소유자만 등록할 수 있고, 관리자·영업관리자는 범위 내 Opportunity를 대신 등록할 수 있다. 모든 조회는 회사·JWT 데이터 범위를 적용한다.
- `com.ax.crm.partner.quote.draft.created.v1` Outbox 이벤트와 감사 이력을 기록한다.
- Quote 상태 전환을 `DRAFT → SUBMITTED → APPROVED/REJECTED`로 추가했다. 제출은 Opportunity 소유자 또는 관리자, 검토는 영업관리자·관리자만 가능하며 If-Match-Version을 적용한다.
- 승인·반려는 `com.ax.crm.partner.quote.approved.v1`·`com.ax.crm.partner.quote.rejected.v1` 후보 Event로 기록한다. ERP 수주 Handoff는 승인 Quote 참조 검증을 추가하는 다음 증분으로 남겼다.
- 승인된 Quote에 한해 `/api/v1/partner/quotes/{id}/handoff`로 `SALES_ORDER` Handoff를 요청하도록 연결했다. Opportunity의 `WON`, ERP 고객, 기존 Handoff 상태, If-Match-Version을 함께 검증하고 기존 `com.ax.crm.erp-handoff.requested.v1` Outbox를 재사용한다.
- ERP `com.ax.erp.crm-handoff.completed.v1` 회신 시 Handoff의 `quote_id`를 기준으로 Quote의 `orderStatus`, `erpOrderId`, `orderUpdatedAt`을 Projection한다. 기존 Handoff의 `PENDING` 멱등 조건과 Quote의 `PENDING` 상태 조건을 유지한다.
- ERP 연계 구현 기준과 ERP Owner 확정 요청사항을 `domains/core/erp-prm-support-requirements.md`로 정리했다. 요청 범위는 Sales Order Handoff, Quote 원장 검증, 완료 Event 회신, 멱등성·재처리, 품목·단가·거래처 조회 계약이다.
- ERP Handoff Event에 승인 시점 `quoteSnapshot`(통화·라인의 품목 ID·수량·단가)을 포함했다. ERP는 CRM 재조회 없이 스냅샷을 검증 입력으로 사용하고, 확정 계산은 ERP 원장 기준으로 수행한다.
- Quote 초안 등록 시 회사 범위의 MDM 품목 Projection에서 `ACTIVE` 품목만 허용하고 동일 품목 중복 라인을 거부한다. 표준단가·재고·여신 검증은 ERP 책임으로 남긴다.
- PRM Quote 목록·단건 조회에 Opportunity 소유자 검증을 적용했다. 관리자·영업관리자 외 파트너는 자신의 Opportunity Quote만 조회하며, 범위 내 다른 파트너 데이터는 404로 숨긴다.
- Quote 수정은 `DRAFT`·`REJECTED` 상태에서만 허용하고, 수정 시 라인을 원자적으로 교체해 다시 `DRAFT`로 만든다. 승인·Handoff 진행 Quote는 수정할 수 없으며 If-Match-Version과 품목 Projection 검증을 적용한다.
- Quote 상태·수정·검토·Handoff 감사 이력을 `GET /api/v1/partner/quotes/{id}/history`로 조회할 수 있게 했다. 조회에도 동일한 Opportunity 소유자·회사·데이터 범위 검증을 적용한다.
- ERP Handoff 거절 회신의 `reasonCode`·`reason`을 Quote의 `orderRejectionCode`·`orderRejectionReason`으로 Projection한다. 파트너 재수정과 운영 조치를 위해 Quote 상세에서 조회할 수 있다.
- ERP 주문이 거절된 승인 Quote(`status=APPROVED`, `orderStatus=REJECTED`)도 수정 API를 허용하고 `DRAFT`로 되돌린다. 파트너는 ERP 거절 사유를 확인한 뒤 라인을 수정해 재제출할 수 있다.
- ERP Handoff 완료 회신은 `ACCEPTED`일 때 `externalId`, `REJECTED`일 때 `reason`을 필수로 검증한다. 불완전한 회신은 Projection 전에 400으로 거부한다.
- PRM Quote 수정 계약의 `PATCH /api/v1/partner/quotes/{id}` 경로를 런타임 라우트와 일치시켰다. Quote history 경로에는 조회만 남긴다.
- ERP Handoff 완료 회신 문서도 코드 검증과 정합화했다. `ACCEPTED`의 `externalId`와 `REJECTED`의 `reason`을 조건부 필수로 명시한다.
- 공개 운영 엔드포인트 `GET /api/v1/health`와 `GET /api/v1/health/ready`를 OpenAPI 계약에 추가했다. Readiness의 데이터베이스 장애 응답은 503 Problem으로 명시한다.
- PRM Quote 검토 계약을 승인·반려 `oneOf`로 분리했다. 반려(`REJECT`) 요청의 `reason` 필수 규칙을 런타임 검증과 OpenAPI에 일치시켰다.
- PRM Quote 라인의 수량·단가 계약을 런타임 금액 검증과 일치시켰다. 정수부 1~14자리와 소수부 최대 4자리 형식을 요청·응답에 동일하게 적용한다.
- PRM Quote 수량은 DB 제약(`quantity > 0`)과 동일하게 0·0.0000을 애플리케이션 검증에서 거부한다. 단가 0은 허용한다.
- PRM Quote 응답의 ERP Projection 필드(`orderStatus`, `erpOrderId`, `orderUpdatedAt`, `orderRejectionCode`, `orderRejectionReason`)를 OpenAPI 필수 응답 필드로 명시했다. 값이 없을 수 있는 필드는 nullable로 유지한다.
- PRM Quote 응답의 `lines` 배열에 `minItems: 1`, `maxItems: 50`을 명시해 생성·수정 검증과 동일하게 했다.
- PRM Quote 수량 패턴도 0을 허용하지 않도록 보완해 OpenAPI 형식 검증 단계에서 DB·런타임의 양수 제약을 반영한다.
- ERP Handoff 거절 `reason`은 Quote Projection 컬럼 길이와 동일하게 2,000자까지 수신한다. 일반 이벤트 선택 문자열의 100자 제한은 유지한다.
- ERP Handoff 완료 회신의 조건부 필수 필드는 공백 문자열도 거부한다. `ACCEPTED`의 `externalId`와 `REJECTED`의 `reason` 모두 의미 있는 값이어야 한다.
- ERP Handoff 식별자 응답 계약의 nullable 문자열에도 `minLength: 1`을 적용해 값이 존재할 때 빈 식별자를 허용하지 않는다.
- PRM 입력 계약의 통화 패턴을 `[A-Za-z]{3}`으로 조정했다. 런타임은 대소문자 영문 3자리를 받고 저장·응답 시 대문자로 정규화한다.
- OpenAPI의 `expectedAmount` 패턴에서 YAML 이중 escape를 제거하고 Opportunity 응답에도 추가했다. `123.45` 같은 유효 금액이 계약 정규식에서도 매칭되도록 `[0-9]`·`[.]` 형식으로 통일했다.
- ERP Projection 문자열 필드의 OpenAPI 길이를 DB와 맞췄다. 식별자·거절 코드는 100자, 거절 사유는 2,000자이며 nullable 필드는 값이 있을 때만 길이 제약을 적용한다.
- Lead 전환·Opportunity 생성·수정 입력의 통화 패턴도 공통 `currency()` 정책에 맞춰 `[A-Za-z]{3}`으로 통일했다. 응답 통화는 정규화된 대문자 값을 유지한다.
- Opportunity 응답의 통화 필드에도 `^[A-Z]{3}$` 패턴을 명시해 정규화된 응답 계약을 완성했다.
- PRM Quote 목록에 공통 페이지네이션을 적용했다. `page`·`size`를 받아 최대 100건 단위로 조회하고 `page`·`size`·`total`을 응답한다.
- PRM Quote 감사 이력에도 동일한 페이지네이션을 적용했다. 고정 100건 조회를 제거하고 `page`·`size`·`total`을 응답한다.
- PRM Lead 배정 조회 `GET /api/v1/partner/leads/{leadId}/assignments`를 추가했다. 관리자·영업관리자는 범위 내 전체 배정을 보고, 파트너는 자신의 배정만 페이지 단위로 조회한다.
- PRM Lead 배정은 목록 조회·수락 시점에도 수락 기한이 지난 `ASSIGNED` 행을 `EXPIRED`로 닫는다. 재배정 시 정리하던 기존 규칙과 상태 관찰 시점을 일치시켰다.
- PRM 파트너가 자신의 유효한 Lead 배정을 `POST /api/v1/partner/leads/{leadId}/assignments/{assignmentId}/decline`으로 거절할 수 있게 했다. 거절도 감사 로그와 CloudEvent를 남기며, 만료·타인 배정·이미 처리된 배정은 409로 차단한다.
- PRM Lead 배정 목록에 `status` 필터를 추가했다. `ASSIGNED`·`ACCEPTED`·`DECLINED`·`EXPIRED`만 허용하며 기존 회사·권한·페이지네이션 경계를 유지한다.
- PRM Deal Registration 목록에도 `status` 필터를 추가했다. `SUBMITTED`·`UNDER_REVIEW`·`APPROVED`·`REJECTED`·`CONFLICT`·`CONVERTED`만 허용하며 기존 등록자·매니저 범위를 유지한다.
- PRM Quote 목록에도 `status` 필터를 추가했다. `DRAFT`·`SUBMITTED`·`APPROVED`·`REJECTED`만 허용하며 기존 Opportunity 접근 범위와 페이지네이션을 유지한다.
- PRM Quote 목록에 ERP 주문 상태 `orderStatus` 필터도 추가했다. `NOT_REQUESTED`·`PENDING`·`ACCEPTED`·`REJECTED`만 허용하며 Quote 상태 필터와 함께 조합할 수 있다.
- PRM Quote 감사 이력에 `action` 필터를 추가했다. Quote 생성·수정·제출·승인·거절과 ERP Handoff 요청 동작만 허용하며 기존 Quote 접근 범위와 페이지네이션을 유지한다.
- Service Request 목록에 공통 페이지네이션을 적용했다. 기존 상태·ERP 고객 필터와 데이터 범위를 유지하면서 `items`·`page`·`size`·`total`을 반환하고 고정 100건 제한을 제거했다.
- Customer Claim 목록에도 공통 페이지네이션을 적용했다. 기존 상태·ERP 고객 필터와 데이터 범위를 유지하면서 `items`·`page`·`size`·`total`을 반환하고 고정 100건 제한을 제거했다.
- AI Insight 목록에도 공통 페이지네이션을 적용했다. 기존 상태 필터와 회사 범위를 유지하면서 `items`·`page`·`size`·`total`을 반환하고 고정 100건 제한을 제거했다.
- Interaction 목록에도 공통 페이지네이션을 적용했다. 기존 Contact·ERP 고객 필터와 회사 범위를 유지하면서 `items`·`page`·`size`·`total`을 반환하고 고정 100건 제한을 제거했다.
- Contact 목록 응답에도 페이지 메타데이터를 추가했다. 기존 페이지 범위·ERP 고객 필터·회사 및 데이터 범위를 유지하면서 `ContactPage`의 `items`·`page`·`size`·`total`을 반환한다.
- Customer 360 Timeline 목록에도 공통 페이지네이션을 적용했다. 기존 고객·회사·데이터 범위를 유지하면서 `TimelinePage`의 `items`·`page`·`size`·`total`을 반환하고 고정 200건 제한을 제거했다.
- main의 환율 입력 계약(`ExchangeRateInput.rateToKrw`) 패턴도 YAML 이중 escape를 제거해 `[0-9]`·`[.]` 형식으로 통일했다. `1350.25` 같은 유효 환율이 계약 정규식에서 매칭된다.
- PRM Lead 배정의 내 배정·관리 배정 목록에도 공통 페이지네이션을 적용했다. 기존 권한·회사·Lead 데이터 범위와 만료 상태 표현을 유지하면서 `items`·`page`·`size`·`total`을 반환하고 고정 200건 제한을 제거했다.
- Exchange Rate 목록에도 공통 페이지네이션을 적용했다. 기존 회사·통화 필터와 통화·일자 정렬을 유지하면서 `ExchangeRatePage`의 `items`·`page`·`size`·`total`을 반환하고 고정 500건 제한을 제거했다. Outbox 재처리 batch 제한은 운영 배치 경계이므로 변경하지 않았다.
- PRM 전체 Quote 목록에도 공통 페이지네이션을 적용했다. 기존 상태 필터·Opportunity 데이터 범위·비매니저 소유권 제한과 수정일 정렬을 유지하면서 `PartnerQuoteListPage`의 `items`·`page`·`size`·`total`을 반환하고 고정 200건 제한을 제거했다.
- Customer 360 거래처 계층 목록에도 공통 페이지네이션을 적용했다. 기존 ERP 고객 필터·회사 및 데이터 범위·거래처 ID 정렬을 유지하면서 `AccountHierarchyPage`의 `items`·`page`·`size`·`total`을 반환한다.
- PRM 전체 Quote 목록에 ERP 주문 상태(`NOT_REQUESTED`·`PENDING`·`ACCEPTED`·`REJECTED`) 필터를 추가했다. Opportunity별 Quote 목록과 동일한 상태 집합을 사용하며 기존 Quote 상태·권한·데이터 범위·페이지네이션을 유지한다.
- PRM Lead 배정의 내 배정·관리 배정 목록에도 `ASSIGNED`·`ACCEPTED`·`DECLINED`·`EXPIRED` 상태 필터를 추가했다. Lead별 배정 목록과 동일한 상태 집합·회사 경계·권한·페이지네이션을 유지한다.
- Contact 목록에 개인정보 동의 상태(`UNKNOWN`·`GRANTED`·`WITHDRAWN`) 필터를 추가했다. 기존 고객·회사·데이터 범위와 페이지네이션을 유지하며, Contact 원본 데이터나 동의 변경 권한은 확장하지 않는다.
- Contact 목록에 선호 채널(`EMAIL`·`PHONE`·`NONE`) 필터를 추가했다. 동의 상태 필터와 조합할 수 있으며 기존 고객·회사·데이터 범위와 페이지네이션을 유지한다.
- Contact 목록에 공통 검색어 `q`를 추가했다. 이름·이메일에 대해 와일드카드 없는 대소문자 무시 부분 일치를 사용하며, 기존 동의 상태·선호 채널·고객/데이터 범위·페이지네이션을 유지한다.
- CRM 개발 진척 리포트 v0.1.0을 추가했다. G0~G4·PRM·Customer 360·Service/Claim·AI Mock의 현재 상태와 `CRM 솔루션 개발 참조.md`의 Salesforce Manufacturing Cloud·Dynamics 365·세일즈포인트·리캐치 capability 기준을 비교한다.
- 리포트 버전 비교 기능으로 JSON 스냅샷의 지표·capability 상태 변경을 Markdown으로 생성한다. 최초 기준선은 `docs/reports/snapshots/crm-progress-v0.1.0.json`이며 `tools/compare_crm_report_versions.py`가 후속 버전 비교를 담당한다.
- 제조·장기 공급/Forecast 첫 수직 증분을 추가했다. 영업이 월별 품목 수량 전망을 `DRAFT`로 등록·조회하고, 소유자 또는 영업관리자가 `If-Match-Version`으로 `SUBMITTED` 전환할 수 있다.
- Forecast 제출은 `com.ax.crm.sales-forecast.submitted.v1` CloudEvent를 Transactional Outbox에 기록한다. CRM은 영업 입력과 제출 경계만 소유하고 확정 수요예측 원장은 SCM이 소유한다.
- Forecast 입력은 월 초일·양수 수량·ACTIVE MDM 품목·회사/JWT 데이터 범위를 검증한다. 표준가격·재고·ATP·확정 계획 계산은 다음 SCM/ERP 연계 증분으로 남겼다.
- SCM 회신 증분을 추가했다. `com.ax.scm.demand-forecast.published.v1`와 `com.ax.scm.sop.approved.v1`를 CloudEvent 멱등 소비해 `sales_forecasts`의 SCM 처리·S&OP 상태와 외부 참조 ID를 읽기 Projection한다.
- Forecast 목록은 `scmStatus` 필터를 제공한다. SCM 확정 계산·S&OP 원장·재고/ATP는 CRM에서 생성하거나 수정하지 않으며, 두 이벤트의 최종 payload는 SCM Owner 승인 전까지 `OWNER_CONTRACT_REQUIRED`로 유지한다.
- Forecast 월별 집계 API를 추가했다. 월·파이프라인·SCM 상태·거래처·품목 범위로 수량과 원장 건수를 조회하며, 합계는 CRM Forecast 원장 기준의 읽기 결과이고 SCM 확정 계획을 대체하지 않는다.
- Forecast revision 증분을 추가했다. 제출 완료 행은 `SUPERSEDED`로 보존하고 `supersedesId`로 새 `DRAFT`를 연결한다. 재제출은 새 행에서 다시 수행하며 기존 제출 행을 직접 수정하지 않는다.
- Forecast revision 전체 이력 조회를 추가했다. 이전·후속 revision을 재귀적으로 읽고 회사·JWT 데이터 범위를 적용하며, 이력 행을 수정하지 않는다.
- ERP 수주 확정 이벤트에 선택적 `forecastId`·`actualQuantity` 상관정보가 있으면 Forecast의 실적 수량·수주 ID·반영 시각을 Projection하고, 집계 API에 Forecast 대비 실적·차이를 제공한다. 상관정보가 없는 기존 ERP 이벤트 처리는 변경하지 않는다.
- WMS Goods Issue 이벤트에도 선택적 `forecastId`·`actualQuantity` 상관정보를 지원한다. 출하 수량·출하 문서 ID·반영 시각을 수주 실적과 분리해 Projection하며, 기존 Shipment Instruction 상관·Customer Timeline 처리는 유지한다.
- 계층형 Account 고도화의 첫 증분으로 `GET /api/v1/accounts/hierarchy/{customer}/descendants`를 추가했다. 재귀 하위 계층 조회에도 회사·JWT 데이터 범위를 적용하고, 범위 밖 상위 거래처는 404로 숨긴다.
- Account 계층 생성·수정 시 ERP 고객 Projection과 부모 계층의 존재를 검증한다. 존재하지 않는 외부 고객·부모를 참조하는 고아 계층을 404로 차단하며, ERP/MDM 원본은 변경하지 않는다.
- Account 부모 연결 검증에도 JWT 영업조직·사업부 범위를 적용한다. 호출자 범위 밖 부모를 회사 내부 ID만으로 연결할 수 없으며, 전사 관리자만 예외적으로 전 범위를 연결한다.
- CRM 포털에 월별 물량 전망 메뉴를 연결했다. Forecast 등록·제출·제출 행의 Revision 생성·전체 이력 조회를 기존 API와 If-Match-Version 흐름으로 사용할 수 있다.
- ERP Handoff 운영 조회 증분을 추가했다. 승인 Quote Handoff 결과를 `GET /api/v1/partner/handoffs/{correlationId}`로 재조회할 수 있으며, 회사·JWT 영업조직/사업부 범위를 적용한다. CRM은 ERP의 가격·재고·여신 검증 원장을 복제하지 않고 상태·외부 주문 ID·시도 횟수·최종 오류만 Projection한다.
- ERP Handoff 운영 목록을 추가했다. `GET /api/v1/partner/handoffs`에서 `PENDING`·`ACCEPTED`·`REJECTED` 상태와 공통 페이지네이션을 사용할 수 있으며, Opportunity의 영업조직·사업부 범위를 통해 데이터 범위를 적용한다. CRM은 목록 조회만 제공하고 ERP 재처리 실행은 소유하지 않는다.
- ERP Handoff 조회 응답에 연결 Quote 상태를 추가했다. `quoteStatus`와 `orderStatus`를 함께 반환해 ERP Handoff 상태와 CRM Quote 주문 Projection의 불일치를 운영자가 확인할 수 있으며, Quote가 없는 과거 Opportunity Handoff는 두 값을 null로 유지한다.
- ERP Handoff 목록에 `quoteStatus`·`orderStatus` 필터를 추가했다. 기존 Handoff 상태 필터와 조합해 Quote 승인·주문 Projection 상태가 특정 조건인 건만 조회하며, 허용된 상태 집합 외 입력은 400으로 거부한다.
- ERP Handoff 조회 응답에 `statusConsistent`를 추가했다. 연결 Quote가 있으면 Handoff 상태와 Quote `orderStatus`를 비교하고, Quote가 없는 과거 Handoff는 일관된 것으로 표시해 운영자가 불일치 건을 즉시 식별할 수 있다.
- ERP Handoff 목록에 `consistency` 필터를 추가했다. `CONSISTENT`·`INCONSISTENT`로 `statusConsistent` 결과를 직접 필터링할 수 있으며, 기존 Handoff·Quote·주문 상태 필터와 조합한다.
- ERP Handoff 요약 API `GET /api/v1/partner/handoffs/summary`를 추가했다. 회사·JWT 영업조직/사업부 범위 안에서 전체·PENDING·ACCEPTED·REJECTED·불일치 건수를 집계하며, 재처리 실행이나 ERP 원장 변경은 수행하지 않는다.
- ERP Handoff 목록에 `opportunityId`·`quoteId` 식별 필터를 추가했다. 특정 CRM 거래 또는 Quote의 Handoff만 조회할 수 있으며, UUID 형식이 아닌 입력은 공통 RFC 9457 오류로 거부한다.
- ERP Handoff 목록에 `externalId` exact 필터를 추가했다. ERP Sales Order 식별자로 Handoff를 재조회할 수 있으며, 최대 100자 입력 검증을 적용한다.
- ERP Handoff 목록에 `requestedFrom`·`requestedTo` RFC 3339 시간 범위 필터를 추가했다. 최근 요청·장기 미처리 Handoff를 시간 범위로 구분하며, 시작 시각이 종료 시각보다 늦으면 400으로 거부한다.
- ERP Handoff 조회에 ERP 회신의 `rejectionCode`·`rejectionReason`을 연결 Quote Projection에서 노출한다. Quote가 없는 Opportunity Handoff는 null이며, CRM은 ERP 거절 원장을 새로 생성하지 않는다.
- ERP Handoff 원장에 `rejection_code`·`rejection_reason` Projection 컬럼을 추가했다. ERP 회신 결과를 Quote 유무와 무관하게 보존하고, 조회 시 Handoff 원장을 우선하며 기존 Quote Projection을 fallback으로 사용한다.
- ERP Handoff 목록에 `rejectionCode` exact 필터를 추가했다. Handoff 원장 또는 기존 Quote Projection의 거절 코드로 운영 장애 유형을 조회할 수 있다.
- ERP Handoff 목록에 `rejectionReason` 대소문자 무시 부분일치 필터를 추가했다. 원장 또는 Quote Projection의 거절 사유를 기준으로 유사 장애를 검색할 수 있다.
- 매니저 파트너 화면에 ERP Handoff 운영 요약·목록을 연결했다. 상태·주문 상태·거절 정보·시도 횟수·요청/완료 시각을 조회하며 ERP 재처리 권한은 추가하지 않는다.
- ERP Handoff 요약에 `rejectedWithReasonCount`·`rejectedWithoutReasonCount`를 추가했다. ERP 거절 회신의 사유 누락을 운영 품질 지표로 확인할 수 있다.
- Forecast 화면에 ERP 수주 실적 Projection과 전망 대비 차이를 표시했다. 개별 Forecast의 실적 수량과 월별 집계의 전망·실적·차이를 조회하며, CRM이 ERP 실적 원장을 수정하지 않는 경계를 유지한다.
- Forecast 화면에 WMS 출하 실적 Projection도 표시했다. 개별·월별 집계에서 수주 실적과 출하 실적을 분리해 확인하며, 출하 원장은 WMS 소유로 유지한다.
- Forecast 목록·월별 집계에 기간·파이프라인·SCM 상태 필터를 연결했다. 동일한 필터를 상세 목록과 집계에 함께 적용해 조회 범위를 일치시킨다.
- Forecast 월별 집계에 출하 기준 차이(`shipmentVarianceQuantity`)를 추가했다. 수주 기준 차이와 출하 기준 차이를 분리해 영업 전망·수주·출하 간의 차이를 구분한다.
- Opportunity 단계별 파이프라인 요약 API(`GET /api/v1/dashboards/pipeline`)를 추가했다. 회사·JWT 데이터 범위를 적용하고 CRM 원장만 집계하며 ERP 실적은 포함하지 않는다. `cargo test` 40건 통과로 검증했다.
- 영업 분석 화면이 파이프라인 요약 API를 사용하도록 연결했다. 최근 100건 임시 집계 대신 전체 데이터 범위의 진행 중·수주 KPI와 단계별 요약을 표시하며, 페이지네이션이 적용된 Contact·Service Request·Customer Claim·Insight 응답도 `items` 배열로 렌더링한다.
