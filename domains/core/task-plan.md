# TASK PLAN (core)

## 목표

AX-CRM을 AX-Platform 표준을 따르는 P3 Platform-Native CRM·Customer Service Core Domain으로 구축한다. 제품 코드 착수 전 G0에서 업무 소유권, 상태전이, 역할, 개인정보 정책, API·Event 계약과 통합 경계를 승인한다.

## 기준선

- 사용자가 2026-07-19 승인한 「AX-Platform 기반 AX-CRM 구축 계획」.
- `Project_document/05_통합개발계획서_Enterprise_Digital_Platform_v1.md` v1.3.
- `Project_document/06_Platform_Standard_ADR_v1.md` v1.5 Approved/Baselined.
- `Project_document/12_ERP_Core_착수_v1.md`의 ERP 고객·견적·수주 소유권.
- `AX-QMS/domains/core/g0-development-plan.md`의 CRM Claim·QMS 품질조사 경계.

## 실행 단계

### G0. Business·Domain·Contract 승인

1. Lead-to-Order와 Service-to-Resolution 프로세스를 정의한다.
2. CRM·ERP·QMS·WMS·EIS Context Map과 데이터 소유권을 확정한다.
3. Aggregate, 상태전이, 역할·직무분리, 개인정보 보존정책을 확정한다.
4. OpenAPI 3.1과 CRM Event Proposal을 정적 검증한다.
5. E2E 시나리오와 Gate 6 완료 조건을 확정한다.
6. 사용자·Claude 주 책임자·EA 승인을 받아 G0를 종료한다.

### G1. Platform-Native Backend 골격

G0 종료 후에만 `AX-Platform/platform/apps/crm`과 PostgreSQL `crm` 스키마를 만든다. NestJS 10, Prisma 6, OIDC/RBAC, RFC 9457, DB 멱등성, AuditLog, Transactional Outbox, Inbox와 Health를 구성한다.

### G2. 업무 수직기능

1. Lead·Contact·Opportunity·Interaction.
2. ERP 견적·수주 Handoff와 Customer 360 Projection.
3. Service Request·SLA·Customer Claim·QMS 연계.
4. Human-in-the-loop AI Insight Mock 계약.
5. Unified Portal Shell 승인 후 CRM Web.

### G3. 통합 Pilot

ERP·QMS 연계를 Mock Contract, Shadow Event, 실제 Adapter 순서로 전환하고 제한된 영업·서비스·품질 사용자로 Pilot을 수행한다.

### G4. Gate 6

Lead-to-Order와 Service-to-Resolution E2E, 계약, 보안, 감사, 멱등성, 장애 재처리, 운영 Runbook과 Rollback 증적을 승인한다.

## 현재 상태

- G0는 사용자 명시 승인에 따라 `User-Authorized Pass for G0~G3`로 종료했다.
- G1 Backend 골격과 G2 Sales·Service·Claim·Customer360·AI Mock을 구현했다.
- G3는 실 외부 전송 없이 Mock Contract와 Shadow Outbox·Inbox 재처리까지 구현·검증했다.
- Unified Portal Shell 버전 미승인으로 CRM Web은 착수하지 않았다.
- Claude·EA 추인은 06 ADR-018로 완료됐다. 개인정보·역할 정책과 ERP·QMS 실 Adapter 운영 계약은 Governance Debt로 유지한다.
- G4 Gate 6, 운영 DB Migration, 실 Broker·Adapter와 제한 사용자 Pilot은 미착수다.

## 완료 조건

- G0 사용자 승인 기록과 사후 추인 요청이 존재한다.
- G1~G3 Mock·Shadow 단계는 테스트·타입체크·빌드·비간섭 회귀검사를 통과한다.
- `AX-Platform/platform/packages`, ERP·QMS·WMS 소유 코드를 직접 수정하지 않는다.

## 2026-07-25 C-2 이벤트 소비자 확정 계획

1. CRM 발행 9종을 승인된 도메인 소유권과 기존 소비 계약에 대조한다. 검증은 ERP·QMS·EIS 후보가 원본 소유권을 침해하지 않는지 확인한다.
2. 즉시 소비자가 없는 이벤트는 발행 보류로 분류한다. 검증은 DDL 적용 시 D1 고아 발행으로 승격되지 않는 것으로 한다.
3. 확정 또는 보류 결과를 `AX-CRM/context-notes.md`에 회신한다. 검증은 9종 모두에 소비자와 목표 Wave 또는 보류 사유가 있는 것으로 한다.

## 2026-07-25 R-3-1 소비자 엔드포인트 계약 초안 계획

1. 소비자 확정 CRM 발행 2종의 Payload와 ERP·QMS 소유권을 대조한다. 검증은 수신이 원본 업무를 직접 확정하지 않는 것으로 한다.
2. 수신 경로, CloudEvents 요청 필드, Inbox 멱등 키와 응답 상태를 초안으로 작성한다. 검증은 at-least-once 재전송과 4xx 비재시도 기준이 남는 것으로 한다.
3. 초안과 승인 필요사항을 CRM Context Notes에 회신한다. 검증은 중앙 Catalog와 타 도메인 코드를 변경하지 않은 것으로 한다.

## 2026-07-26 R-6 Event Archive CRM 배선 계획

1. `crm.outbox`의 `archived_at` 상태를 Prisma에 추가한다. 검증은 Prisma validate로 한다.
2. G3 Shadow 업무 릴레이와 독립된 Archive 재시도 배치를 추가한다. 검증은 Archive 실패가 Shadow `published_at`·`attempts`를 바꾸지 않는 것으로 한다.
3. `ARCHIVE_URL` 설정과 Readiness 적체 관측을 추가한다. 검증은 production URL 누락 거부와 관련 회귀 테스트로 한다.
4. Archive는 개인정보 정책 승인 전 CRM Event 보관을 허용하지 않는 문서 26 §9.3의 정책 결정을 침해하지 않는다. 이번 코드는 보관 전송 기능만 제공하고 실 운영 활성화는 해당 승인 이후다.

## 2026-07-29 CRM Web Workbench 계획

1. `apps/crm-web`에 CRM API 4060을 사용하는 독립 Next.js Workbench를 신설한다. 기존 CRM API와 Unified Portal Shell은 변경하지 않는다.
2. Next.js 동일 출처 프록시를 통해 고정된 CRM API만 호출한다. Bearer 토큰은 브라우저 `sessionStorage`에만 보관하고 서버·저장소에 비밀을 두지 않는다.
3. Lead 조회·생성과 NEW→QUALIFYING→QUALIFIED 전환, Opportunity 조회와 승인된 전진 Stage 전환을 제공한다. 모든 쓰기에는 Idempotency-Key와 현재 Version을 보낸다.
4. Service Request와 Customer Claim은 현황 조회만 제공한다. ERP Handoff, QMS 인계, Claim 종결, 개인정보 Contact 변경은 별도 업무 승인 전까지 구현하지 않는다.
5. PLM·WMS Web과 같은 Next 16.2.10·React 19.2.4·Tailwind 4를 사용한다. TypeScript 검사·프로덕션 빌드·로컬 Web과 프록시 응답을 검증한다.

## 2026-07-29 MES 룩앤필 정렬 계획

1. 제공된 MES 화면을 기준으로 2단 네이비 헤더, 좌측 CRM 메뉴, 밝은 업무 캔버스와 상태 KPI 카드를 적용한다. 검증은 Lead·Opportunity API 호출과 토큰 보관이 변하지 않는 것으로 한다.
2. 플랫폼 공용 패키지 없이 CRM Web 컴포넌트와 CSS만 수정한다. 검증은 TypeScript strict·Next.js build·로컬 화면 확인으로 한다.
