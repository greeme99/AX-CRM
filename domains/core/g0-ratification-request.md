# AX-CRM G0 추인 요청서

## 요청 목적

사용자가 승인한 AX-CRM 구축계획을 Platform-Native G0 기준선으로 추인하고 G1 제품 코드 착수 여부를 결정한다.

## 승인 요청

- 독립 CRM Core Domain과 `AX-Platform/platform/apps/crm`, PostgreSQL `crm` 배치 후보.
- Lead·Opportunity·Contact·Interaction·Service Request·Claim 접수의 CRM 원본 소유권.
- ERP 고객·가격·견적·수주·청구와 QMS 조사·NCR·CAPA·8D 소유권 분리.
- 모듈러 모놀리스, Backend 우선, 내부 기록·API 중심 MVP.
- 상태전이·불변식·Customer 360 Projection·Human-in-the-loop AI 경계.
- OpenAPI 34개 Operation과 CRM 발행 Event 9종 Candidate.
- E2E-CRM-001~006과 Mock → Shadow → 실제 Adapter 전환.

## 승인 기록

| 승인 주체 | 상태 | 일자 | 근거 또는 수정 요청 |
|---|---|---|---|
| 사용자 | 구축계획 승인·구현 요청 | 2026-07-19 | 현재 Task 요청 |
| Claude 주 책임자 | **추인 완료** | 2026-07-19 | 06 ADR-018 편입 |
| EA | **추인 완료** | 2026-07-19 | 06 ADR-018 편입 |
| Platform Team | **접수·등록 완료** | 2026-07-19 | CRM 발행 9종 event-schema v0.5.0 등록 |
| ERP Owner | **승인** | 2026-07-19 | `erp.customer.updated.v1`·`erp.crm-handoff.completed.v1` 계약 등록, 발행 구현은 ERP backlog |
| QMS Owner | **승인(계약 정정 조건)** | 2026-07-19 | `qms.customer-claim.status-changed.v1`를 QMS 발행으로 확정·등록(ADR-019) |

## G1 착수 조건

- 개인정보 보존·삭제·법적 보존과 Export 정책 승인.
- CRM 역할·직무분리·민감도 정책 승인.
- Claude·EA 추인 또는 중앙 ADR·명시적 G1 승인 근거.
- ERP·QMS 계약은 Mock 개발 허용 범위와 운영 전환 Gate를 Owner가 승인.
- 승인 전에는 `apps/crm`, 중앙 Package, ERP·QMS·WMS 코드를 변경하지 않는다.
