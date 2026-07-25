# AX-CRM G0 계약 검증 증적

## 실행일

2026-07-19.

## 검증 결과

| 검증 | 결과 |
|---|---|
| OpenAPI YAML 파싱 | PASS |
| OpenAPI 버전 3.1.0 | PASS |
| Operation ID 유일성 | PASS, 34개 |
| 내부 `$ref` 해석 | PASS, 163개 |
| Path Parameter 선언 | PASS |
| 쓰기 API Idempotency-Key | PASS, 21개 |
| CRM 발행 Event Type | PASS, 9개·중복 없음 |
| Event 명명 규칙 | PASS, `com.ax.crm.*.*.v1` |
| Event 개인정보 원문 배제 | PASS |
| Learning Loop 구조 | PASS |
| G1 제품 코드 Gate | PASS, `apps/crm`·`apps/crm-web` 없음 |

## 검증 범위

- `contracts/openapi.yaml`의 구조, Reference, Operation ID, Path Parameter와 쓰기 멱등성.
- `contracts/crm-event-proposals.yaml`의 Event 수, 명칭, 중복과 개인정보 원문 금지.
- `.Codex/scripts/Test-LearningLoop.ps1` 실행.
- 승인 전 제품 디렉터리가 생성되지 않았는지 확인.

## 제한

G0 Candidate 정적 검증이다. 제품 코드, Prisma Schema, DB, Keycloak, Broker, ERP·QMS Adapter와 Runtime E2E는 G1 이후 Gate 대상이다.
