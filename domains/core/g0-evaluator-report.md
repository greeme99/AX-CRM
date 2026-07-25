# AX-CRM G0 Evaluator 보고서

## 판정

`Conditional Pass for Ratification`이다. G0 설계·Mock 계약은 추인 검토 가능한 수준이지만 G1 제품 코드 착수는 승인 대기로 차단한다.

## 통과 항목

- Business → Process → Domain → Data → Event → API → UI → Code 순서 준수.
- CRM·ERP·QMS·WMS 데이터 소유권과 Anti-Corruption 경계 정의.
- Lead-to-Order·Service-to-Resolution 상태전이와 핵심 불변식 정의.
- OpenAPI 34개 Operation과 CRM Event 9종 정적 검증 통과.
- Customer 360을 읽기 Projection으로 제한하고 외부 FK·직접 JOIN·Dual Write 금지.
- AI를 Human-in-the-loop Insight로 제한.
- 모듈러 모놀리스, 단일 Pipeline, 내부 기록·API 중심으로 과설계 방지.
- 중앙 Package와 다른 시스템 코드 무변경.

## 차단 항목

1. 개인정보 보존·삭제·익명화·법적 보존과 Export 정책 미승인.
2. CRM 역할·직무분리·민감도 정책 미승인.
3. ERP Customer 등록·견적·수주 Handoff 계약 미승인.
4. QMS Claim 접수·고객 안내 상태 회신 계약 미승인.
5. Claude 주 책임자·EA 추인과 G1 착수 근거 부재.

## Ponytail 검토

중복 Event 설명 문서는 제거하고 상세 YAML과 Platform 등록 요청서만 유지했다. 초기 Microservice, 독립 Web, 외부 채널 Connector, 다중 Pipeline과 자동 의사결정 AI는 제외했다. 추가로 삭제할 제품 코드가 없으므로 G0 Candidate는 현재 범위에서 Lean하다.

## 다음 Gate

`g0-ratification-request.md`의 승인 기록과 `g0-approval.md`의 미결 항목을 완료한 뒤 G0 Gate Decision을 작성한다. 그 전에는 `AX-Platform/platform/apps/crm`을 생성하지 않는다.
