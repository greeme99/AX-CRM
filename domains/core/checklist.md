# CHECKLIST (core)

## G0

- [x] 사용자 승인 계획을 작업 기준선으로 기록.
- [x] AX-Platform·ERP·QMS 소유권 기준 확인.
- [x] G0 task-plan 작성.
- [x] Domain Context와 Context Map Candidate 작성.
- [x] Aggregate·상태전이·불변식 Candidate 작성.
- [x] 사용자 승인 기반 임시 개인정보 보존·삭제 차단 정책 확정.
- [x] 사용자 승인 기반 임시 역할·직무분리 확정.
- [x] OpenAPI 3.1 정적 검증.
- [x] Event Proposal 정적 검증과 Platform Team 등록 요청서 작성.
- [x] E2E 시나리오 Candidate 작성.
- [x] 사용자 승인 기반 Domain·계약·E2E G0~G3 착수.
- [x] Claude 주 책임자·EA 사후 추인. 06 ADR-018.

## G1 이후

- [x] 사용자 승인 G0 Gate 종료 후 Executor 착수.
- [x] Backend 골격 검증.
- [x] Sales Engagement 검증.
- [x] ERP Handoff·Customer 360 Mock·Shadow 검증.
- [x] Customer Service·Claim·QMS Mock·Shadow 연계 검증.
- [x] AI Mock 계약 검증.
- [ ] Unified Portal Shell 승인 후 Web 착수.
- [x] G3 Mock·Shadow Pilot 준비와 Runbook 검증.
- [ ] G4 Gate 6 Evaluator Pass.

## 비간섭

- [x] Claude 소유 `CLAUDE.md`, `.claude/`, `agents/` 무변경.
- [x] `AX-Platform/platform/packages` 무변경.
- [x] ERP·QMS·WMS 코드·DB·계약 무변경.
- [x] 사용자 홈 전역 설정 무변경.
- [x] CRM·ERP·QMS·WMS·PLM 타입검사·빌드 또는 관용 테스트 통과.

## 2026-07-21 승인 후 Pending 정리

- [x] ADR-018 비준 결과를 G0 승인 문서에 반영.
- [x] Wave 1 동결을 유지한 상태로 CRM 계약·테스트 회귀검증.
- [x] 처리 결과와 잔여 동결 항목을 Context Notes에 기록.

## 2026-07-25 C-2 이벤트 소비자 확정

- [x] CRM 발행 9종과 ADR-018 소유권 경계 대조.
- [x] ERP·QMS의 즉시 소비 대상과 EIS 후속 소비 후보 분리.
- [x] 소비자 없는 이벤트의 발행 보류를 명시.
- [x] `AX-CRM/context-notes.md`에 9종 회신 기록.

## 2026-07-25 R-3-1 소비자 엔드포인트 계약 초안

- [x] CRM 소비자 확정 2종의 Payload와 Owner 경계 대조.
- [x] 제안 수신 경로·CloudEvents Envelope·Inbox 멱등·응답 상태 작성.
- [x] Catalog와 타 도메인 코드를 변경하지 않고 승인 필요사항 기록.

## 2026-07-26 R-6 Event Archive CRM 배선

- [x] Outbox `archived_at` Prisma 모델 정합화.
- [x] Shadow 업무 릴레이와 독립된 Archive 재시도 배치 구현.
- [x] Archive 실패가 Shadow 업무 상태·attempts를 변경하지 않는 테스트.
- [x] 설정·Readiness·Prisma·타입검사·빌드 검증.
- [x] P-B9 비소비자 원칙과 개인정보 정책 보류를 Context Notes에 기록.

## 2026-07-29 CRM Web Workbench

- [x] `apps/crm-web` Next.js 앱과 CRM API 동일 출처 프록시를 만든다.
- [x] Lead 조회·생성과 승인된 자격전환 화면을 구현한다.
- [x] Opportunity 전진 Stage 전환과 Service Request·Claim 현황 조회를 구현한다.
- [x] 타입 검사·프로덕션 빌드·로컬 Web 및 프록시 응답을 확인한다.
- [x] 변경 사항을 논리 단위 커밋으로 남긴다. `db9ea4a`

## 2026-07-29 MES 룩앤필 정렬

- [x] MES 기준 헤더·좌측 메뉴·업무 캔버스·KPI 카드 적용.
- [x] CRM Lead·Opportunity 업무 흐름 유지 확인.
- [x] 타입검사·빌드·로컬 화면 확인과 결과 기록.
