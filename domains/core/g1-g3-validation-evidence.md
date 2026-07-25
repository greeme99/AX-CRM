# AX-CRM G1~G3 검증 증적

## 판정

사용자 승인 범위인 Backend·Mock·Shadow G1~G3 개발 검증은 PASS다.

## CRM 검증

| 검증 | 결과 |
|---|---|
| Prisma Generate | PASS, Prisma Client 6.19.3 |
| Prisma Validate | PASS, PostgreSQL `crm` Schema |
| TypeScript strict | PASS |
| NestJS Build | PASS |
| Node Test | PASS, 17개 |
| OpenAPI | PASS, 34개 Operation·21개 쓰기·163개 Reference |
| CRM Event Proposal | PASS, 9개 발행 Event |

테스트는 상태전이, ERP Handoff Gate, SLA, 음수·범위초과 금액 차단, AI 수락 전 상태 불변, CRM Prisma 격리, 34개 API 노출, 인증·회사 경계·멱등성·감사·Outbox, 외부 원본 소유권, Shadow Relay, 동일 Event 재전송과 Payload 충돌을 검증한다.

## 비간섭 회귀검사

| 시스템 | 결과 |
|---|---|
| ERP | TypeScript strict PASS, NestJS Build PASS |
| QMS | TypeScript strict·Build PASS, Test 5개 PASS |
| WMS | TypeScript strict·Build PASS, Test 23개 PASS |
| PLM | TypeScript strict·Build PASS, Test 35개 PASS |

ERP와 WMS의 기본 Prisma Client 출력 경로 공유 때문에 Client 생성은 순차 검증했다. 이는 기존 구조의 Owner 후속 개선사항이며 CRM은 전용 `.prisma-crm/client`를 사용해 충돌하지 않는다.

## 비간섭 확인

- Claude 소유 Harness와 문서를 수정하지 않았다.
- `AX-Platform/platform/packages`를 수정하지 않았다.
- ERP·QMS·WMS·PLM의 소스, Prisma Schema와 계약을 수정하지 않았다.
- CRM Web, 실 Broker, 운영 DB Migration과 외부 Adapter를 만들지 않았다.

## 제한

- PostgreSQL Runtime E2E와 제한 사용자 Pilot은 운영 인프라 승인 후 수행한다.
- ERP·QMS Owner 미승인 Event는 Mock·Shadow 계약이다.
- Claude·EA 사후 추인과 G4 Gate 6는 별도 완료 조건이다.
