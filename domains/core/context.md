# DOMAIN CONTEXT (core)

이 문서는 AX-CRM G0 Candidate 기준선이다. 사용자 계획 승인은 확인됐으며 Claude 주 책임자·EA 추인과 G0 미결 결정 승인이 필요하다.

## 도메인 목표

Lead부터 ERP 영업 인계까지의 고객 획득 과정과 고객 접점·서비스 요청·Claim을 단일 CRM 원본으로 관리한다. ERP·QMS·WMS 원본을 복제하거나 변경하지 않고 승인된 API·Event로 Customer 360과 Lead-to-Order·Service-to-Resolution 추적성을 제공한다.

## 포함 범위

- Lead·Prospect와 자격평가·전환.
- Contact, 동의·선호 채널, 고객 관계.
- Opportunity, Pipeline Stage, 영업 활동, 승패 사유.
- ERP 견적·수주 Handoff 상태와 외부 식별자.
- Interaction Timeline과 후속 업무.
- Service Request, Queue, 담당자, SLA 이력.
- Customer Claim 접수·분류·QMS 인계·고객 안내 상태.
- ERP·QMS·WMS Event 기반 Customer 360 읽기 Projection.
- Human-in-the-loop AI Insight와 승인·거절 증적.

## 제외 및 비간섭 경계

- ERP의 정식 고객, 신용, 결제조건, 가격, 견적, 수주, 청구 원본 생성·변경.
- QMS의 검사, 품질조사, NCR, CAPA, 8D 원본 생성·변경.
- WMS의 재고, 출고, Lot·Serial 원본 생성·변경.
- EIS/Data Platform의 전사 KPI 정의·집계 원본 변경.
- 다른 도메인 DB FK·직접 JOIN·Dual Write.
- 독립 인증·사용자 테이블·Portal Shell.
- 이메일·전화·메신저 Connector, 고객 Portal, Campaign 자동화, CPQ, Field Service.
- AI 자동 Stage 변경·자동 배정·자동 고객응답.
- `AX-Platform/platform/packages` 직접 수정.

## Bounded Context

| Context | 책임 | 주요 Aggregate·Projection |
|---|---|---|
| Sales Engagement | Lead·Contact·Opportunity·Interaction | Lead, Contact, Opportunity, Interaction |
| Customer Service | 서비스 접수·Queue·SLA·해결 | ServiceRequest |
| Customer Claim | 고객 Claim 접수·QMS 인계·고객 안내 | CustomerClaim |
| Customer 360 | 외부 원본 Event의 읽기 전용 통합 조회 | AccountProjection, TimelineEntry |
| CRM Integration | 멱등 수신·발행·외부 Handoff | InboxEvent, OutboxEvent, ExternalHandoff |
| AI Assistance | 비동기 제안·승인·거절 증적 | Insight |

G1에서 Context를 Microservice로 나누지 않는다. 하나의 `apps/crm` 모듈러 모놀리스와 `crm` 스키마에서 모듈 경계만 유지한다.

## 데이터 소유권

| 데이터 | 원본 Owner | CRM 처리 |
|---|---|---|
| Lead·Prospect Snapshot | CRM | 정식 고객 생성 전 원본 관리 |
| Contact·동의·선호 채널 | CRM | 원본 관리 |
| Opportunity·활동·승패 사유 | CRM | 원본 관리 |
| Service Request·SLA | CRM | 원본 관리 |
| Customer Claim 접수·고객 안내 | CRM | 원본 관리 |
| 정식 고객·신용·가격·견적·수주·청구 | ERP | 외부 ID와 상태 Projection만 보존 |
| 품질조사·NCR·CAPA·8D | QMS | QMS Case ID와 고객 안내용 상태만 보존 |
| 출고·재고·Lot·Serial | WMS | 고객 Timeline용 Projection만 보존 |
| 전사 KPI | EIS/Data Platform | Event 제공과 운영지표 파생 조회만 수행 |

## 상태전이 Candidate

| Aggregate | 상태전이 |
|---|---|
| Lead | NEW → QUALIFYING → QUALIFIED → CONVERTED, NEW·QUALIFYING → DISQUALIFIED |
| Opportunity | OPEN → DISCOVERY → PROPOSAL → NEGOTIATION → WON 또는 LOST |
| ERP Handoff | NOT_REQUESTED → PENDING → ACCEPTED 또는 REJECTED |
| ServiceRequest | NEW → TRIAGED → IN_PROGRESS ↔ WAITING_CUSTOMER → RESOLVED → CLOSED |
| CustomerClaim | RECEIVED → TRIAGED → REFERRED_TO_QMS → RESPONSE_READY → CLOSED |
| Insight | PROPOSED → ACCEPTED 또는 REJECTED 또는 EXPIRED |

상태 역행은 명시적 Reopen 권한과 사유 없이는 금지한다. Opportunity Stage 구성 가능성은 G2에서 단일 Pipeline의 승인된 Stage Seed로 제한하고 다중 Pipeline은 후속 Backlog로 둔다.

## 핵심 불변식

- 모든 업무 데이터는 JWT `companyCode` 경계를 따르며 요청 Body의 회사 값으로 권한을 우회할 수 없다.
- Lead 전환은 Contact와 Opportunity를 한 트랜잭션에서 생성하고 같은 Lead의 중복 전환을 막는다.
- ERP Customer ID가 없으면 Opportunity Handoff를 요청할 수 없다.
- `WON`은 CRM 영업판정이며 ERP 견적·수주 생성 완료를 뜻하지 않는다.
- 외부 Handoff 재시도는 같은 Idempotency Key와 correlation ID로 한 결과만 만든다.
- Service Request의 SLA 변경·위반은 이력으로 보존한다.
- CRM은 QMS 내부 상태를 수정하지 않고 QMS가 제공한 고객 안내 상태만 Projection한다.
- 외부 Event는 Event ID와 원본 Version으로 멱등·역순 처리한다.
- Interaction 원문과 Contact 개인정보 접근은 민감도·역할 검사와 감사 대상이다.
- AI Insight는 수락 전 업무 상태나 고객 응답을 바꾸지 않는다.
- 모든 상태 변경은 AuditLog와 Outbox를 같은 DB 트랜잭션에 기록한다.

## 배치와 기술 기준

- 설계·계약·증적은 `AX-CRM/domains/core`에 둔다.
- 제품 코드는 G0 승인 후 `AX-Platform/platform/apps/crm`에 둔다.
- PostgreSQL 논리 스키마는 `crm`을 사용한다.
- Backend는 NestJS 10 + Prisma 6 + TypeScript strict를 사용한다.
- API는 OpenAPI 3.1, `/api/v1`, RFC 9457, 쓰기 Idempotency-Key를 적용한다.
- Event는 CloudEvents 1.0, Transactional Outbox, 멱등 Inbox를 적용한다.
- 인증은 Keycloak OIDC와 `@ax/auth`를 사용한다.
- Web은 Unified Portal Shell과 Next.js LTS가 승인된 뒤 별도 Gate로 착수한다.

## 성공 지표

- Lead-to-Order와 Service-to-Resolution이 외부 상관 ID까지 끊김 없이 추적된다.
- ERP·QMS·WMS 원본 소유권을 침해하지 않는다.
- 중복 요청·Event 재전송에도 업무 결과가 한 번만 반영된다.
- 회사 경계, 역할, 개인정보 민감도와 감사증적이 검증된다.
- AI가 자동 의사결정 없이 검토 가능한 제안만 제공한다.
- Gate 6의 계약·E2E·운영 복구 검증을 통과한다.

## G0 미결 결정

1. Contact·Interaction·Service Request·Claim의 보존기간, 익명화·삭제, 법적 보존 절차.
2. `crm:viewer/operator/supervisor/admin`과 Sales·Service·Quality Liaison 업무 역할 매핑 및 직무분리.
3. ERP Customer 등록 요청과 견적·수주 Handoff API/Event의 Owner 승인 계약.
4. QMS Claim 접수·상태 회신 API/Event의 Owner 승인 계약.
5. Customer 360에서 노출할 민감도별 필드와 Export 권한.
6. Claude 주 책임자·EA의 배포·소유권·경계·MVP 추인.
