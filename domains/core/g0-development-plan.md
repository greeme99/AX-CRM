# AX-CRM G0 개발계획

## 문서 상태

| 항목 | 내용 |
|---|---|
| 상태 | G0 Approved / 06 ADR-018 Baselined |
| 작성일 | 2026-07-19 |
| 제품 코드 | G1~G3 Backend·Mock·Shadow 구현 완료 |
| 배포 후보 | `AX-Platform/platform/apps/crm`, PostgreSQL `crm` |

## 목적

AX-CRM을 독립 Platform-Native CRM·Customer Service Core Domain으로 구축한다. G0는 코드 단계가 아니라 Lead-to-Order와 Service-to-Resolution의 업무 소유권, 통합 경계, 상태, 역할, 개인정보 정책, API·Event 계약과 승인 조건을 확정하는 단계다.

## 설계 원칙

Business → Process → Domain → Data → Event → API → UI → Code 순서를 유지한다. Configuration over Coding을 따르되 첫 릴리스는 단일 Pipeline과 승인된 SLA Policy만 제공해 과설계를 막는다.

## 목표 프로세스

### Lead-to-Order

1. 영업 사용자가 Lead와 Prospect 접점을 등록한다.
2. Lead를 자격평가하고 Contact와 Opportunity로 전환한다.
3. Opportunity의 활동·Stage·예상금액·승패 사유를 관리한다.
4. 정식 고객이 아니면 ERP 고객 등록을 요청하고 ERP Customer ID를 수신한다.
5. Opportunity를 `WON`으로 판정한 뒤 별도 Handoff로 ERP 견적·수주 생성을 요청한다.
6. ERP 견적·수주·출고·청구 상태를 Customer 360에서 조회한다.

### Service-to-Resolution

1. 서비스 담당자가 고객 문의·요청·Claim을 접수한다.
2. Queue·담당자·우선순위와 SLA를 배정한다.
3. 일반 요청은 CRM에서 처리하고 품질 Claim은 QMS로 인계한다.
4. QMS 조사·CAPA 상태와 ERP/WMS 실행 결과를 고객 안내 상태에 반영한다.
5. 고객 회신과 해결 증적을 남기고 요청 또는 Claim을 종결한다.

## 단계별 Gate

### G0

- Context Map, 데이터 소유권, Aggregate, 상태전이, 불변식.
- 개인정보 정책, 역할·직무분리, 민감도·Export 정책.
- OpenAPI 3.1, Event Proposal, E2E 시나리오, Platform 요청서.
- 사용자·Claude·EA 승인과 미결 질문 0건.

### G1

- NestJS·Prisma `crm` 골격.
- OIDC/RBAC, RFC 9457, DB 멱등성, AuditLog, Outbox, Inbox, Health.
- 업무 Aggregate 없이 공통 불변식 검증.

### G2

- G2-1 Lead·Contact·Opportunity·Interaction.
- G2-2 ERP Handoff·Customer 360 Projection.
- G2-3 Service Request·SLA·Customer Claim·QMS 연계.
- G2-4 AI Insight Mock 계약과 Human-in-the-loop 증적.
- G2-Web은 Unified Portal Shell 승인 뒤 착수.

### G3

- Mock Contract → Shadow Event → 실제 Adapter.
- 제한 사용자 Pilot, Reconciliation, 장애 재처리, Rollback Drill.

### G4

- Lead-to-Order·Service-to-Resolution Gate 6.
- 계약·보안·개인정보·감사·성능·복구·운영 Runbook 승인.

## Platform 요청사항

- Event Catalog에 `crm` 발행·소비 계약 등록.
- IAM에 CRM 도메인 역할과 업무 역할 매핑 승인.
- ERP에 Customer 등록 요청과 견적·수주 Handoff 계약 제공.
- QMS에 Claim 접수와 고객 안내 상태 회신 계약 제공.
- Unified Portal Shell과 Next.js LTS 버전 고정.
- 공통 AI Platform의 Insight 호출·감사 계약 제공.

CRM 과제는 `AX-Platform/platform/packages`를 직접 수정하지 않고 요청서와 Mock 계약만 작성한다.

## 구현 차단 조건

다음 조건 중 하나라도 미충족이면 `apps/crm`을 생성하지 않는다.

1. `context.md` G0 미결 결정 0건.
2. OpenAPI·Event Proposal 정적 검증 통과.
3. 개인정보 보존·삭제·법적 보존 정책 승인.
4. 역할·직무분리·민감도 정책 승인.
5. 사용자·Claude·EA G0 승인 기록.

## 범위 제외

외부 채널 Connector, Campaign 자동화, CPQ, Field Service, 고객 Portal, 다중 Pipeline, Microservice 분리, AI 자동응답·자동 Stage 변경은 첫 릴리스에서 제외한다.
