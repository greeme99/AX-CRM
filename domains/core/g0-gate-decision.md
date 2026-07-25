# AX-CRM G0 Gate 결정

## 판정

`User-Authorized Pass for G0~G3`다.

## 근거

- 사용자가 승인한 AX-Platform 기반 AX-CRM 구축계획.
- Claude 토큰 리프레시 대기 기간에 사용자 승인을 전제로 G0~G3 개발을 진행하라는 명시적 지시.
- G0 OpenAPI 34개 Operation과 Event 9종 정적 검증 통과.
- ERP·QMS·WMS 데이터 소유권과 중앙 Package 비간섭 경계.

## 허용 범위

- `AX-Platform/platform/apps/crm` Backend와 PostgreSQL `crm` Schema.
- G1 공통 골격과 G2 Sales·Service·Claim·Customer360·AI Mock.
- G3 Mock·Shadow Adapter, Pilot 검증 도구와 증적.

## 금지 범위

- `AX-Platform/platform/packages` 직접 수정.
- ERP·QMS·WMS 코드·DB·계약 직접 수정.
- 실 Broker·외부 Owner API 전송과 운영 DB Migration.
- Unified Portal Shell 승인 전 CRM Web.
- 개인정보 Hard Delete·Export와 AI 자동 의사결정.

## 후속 추인

Claude·EA 복귀 후 기준선 차이만 검토한다. 수정 요청이 있으면 G3 Mock·Shadow 상태에서 반영하고 운영 전환 전 재검증한다.
