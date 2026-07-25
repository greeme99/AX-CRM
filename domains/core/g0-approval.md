# AX-CRM G0 승인 체크리스트

## 현재 판정

`User-Authorized Pass for G0~G3`다. Claude·EA 추인과 Owner 계약은 Governance Debt로 남긴다.

## 확정 항목

- [x] 균형형 Sales·Service CRM.
- [x] 내부 기록·수신 API 중심.
- [x] ERP가 고객·가격·견적·수주·청구 소유.
- [x] CRM Claim 접수와 QMS 품질조사 분리.
- [x] Backend 우선 2단계 릴리스.
- [x] Human-in-the-loop 보조형 AI.
- [x] 모듈러 모놀리스와 PostgreSQL `crm` 스키마 후보.

## 승인 필요 항목

- [ ] 개인정보 보존기간·삭제·익명화·법적 보존.
- [ ] 민감도별 필드·Export·대량조회 권한.
- [ ] CRM Platform Role과 Sales·Service·Quality Liaison 역할 매핑.
- [ ] Lead 전환, Opportunity WON, Handoff, Claim 종료의 직무분리.
- [ ] ERP Customer 등록·견적·수주 Handoff 계약.
- [ ] QMS Claim 접수·상태 회신 계약.
- [x] Platform Event Catalog 등록 방식. CRM 발행 9종 등록 완료.
- [x] Claude 주 책임자 검토. 2026-07-19 비준 완료.
- [x] EA 배포·경계·MVP 승인 또는 ADR 편입. 06 ADR-018.

## Gate 결정

- 사용자 승인에 따라 G0 문서와 G1~G3 Backend·Mock·Shadow 구현을 허용한다.
- `AX-Platform/platform/apps/crm`과 `crm` 논리 스키마 제품 코드를 허용한다.
- 중앙 Package, ERP·QMS·WMS 코드와 계약은 수정하지 않는다.
- 실 Broker·ERP·QMS 전송, 운영 DB Migration, Web과 운영 Cutover는 후속 추인 전 금지한다.
