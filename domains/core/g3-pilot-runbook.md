# AX-CRM G3 Mock·Shadow Pilot Runbook

## 목적

실 ERP·QMS·WMS 전송 전에 CRM의 업무 흐름, 계약, 멱등성, 재처리와 운영 관측 가능성을 제한된 환경에서 검증한다.

## 승인 경계

- 허용 범위는 Mock Contract와 Shadow Inbox·Outbox다.
- Outbox는 DB에 기록하고 Shadow Relay가 전달 증적만 남긴다.
- ERP·QMS·WMS Endpoint나 Broker로 네트워크 요청을 보내지 않는다.
- 운영 DB Migration, 실 Adapter, 개인정보 Export와 AI 자동 상태 변경을 금지한다.

## 참가 역할

- 영업 담당자는 Lead 자격평가, 전환, Opportunity 승리 판정과 ERP Handoff 요청을 검증한다.
- 고객서비스 담당자는 Service Request 분류, 배정, SLA와 해결·종료를 검증한다.
- 품질 연락 담당자는 Customer Claim 접수, QMS 인계와 고객 회신 준비 상태를 검증한다.
- 운영 담당자는 Inbox 중복·충돌, Outbox Shadow Relay, 감사기록과 Readiness를 확인한다.

## Pilot 시나리오

### Lead-to-ERP Handoff

1. `NEW` Lead를 생성하고 `QUALIFYING`, `QUALIFIED`로 전이한다.
2. ERP Customer ID가 없는 전환은 차단되는지 확인한다.
3. ERP Customer ID를 제공해 Contact와 Opportunity가 함께 생성되는지 확인한다.
4. Opportunity를 `WON`으로 전이하고 별도 Handoff를 요청한다.
5. CRM Outbox에 Handoff 요청 Event가 기록되고 실 ERP 호출이 없는지 확인한다.
6. Mock 완료 Event로 ERP 상관 ID와 수락·거절 결과만 반영되는지 확인한다.

### Service-to-Resolution

1. 기존 ERP Customer ID로 Service Request를 접수한다.
2. 우선순위별 응답·해결 목표시각과 Queue 배정을 확인한다.
3. 승인된 상태전이를 거쳐 해결하고 종료한다.
4. SLA 위반 이력이 덮어쓰기 없이 보존되는지 확인한다.

### Claim-to-QMS Shadow

1. 제품 품질 Claim을 접수하고 QMS 인계를 요청한다.
2. CRM에는 QMS 상관 ID와 고객 안내 상태만 저장되는지 확인한다.
3. Mock QMS 상태 Event를 소비해 고객 회신 준비 상태와 Timeline을 갱신한다.
4. NCR·CAPA·8D 상세가 CRM Schema에 생성되지 않았는지 확인한다.

### Customer 360 Shadow

1. ERP Customer, Sales Order, Shipment Instruction, WMS Goods Issue, Invoice Event를 순서대로 투입한다.
2. Customer 360 Timeline과 외부 상관 Projection을 확인한다.
3. 같은 Event ID와 같은 Payload 재전송은 성공 응답하되 재처리하지 않는지 확인한다.
4. 같은 Event ID와 다른 Payload는 409로 거부되는지 확인한다.
5. 낮은 원본 Version의 Customer Event가 최신 Projection을 덮어쓰지 않는지 확인한다.

## 장애와 재처리

- 외부 상관관계가 없는 Shipment·Goods Issue Event는 409로 격리하고 선행 Event 후 재처리한다.
- 같은 Event ID의 Payload Hash 충돌은 자동 재시도하지 않고 운영자가 원본 Owner에게 확인한다.
- Shadow Outbox의 미전달 건수는 Readiness에서 관찰하되 실 전송 성공으로 해석하지 않는다.
- DB 장애 시 업무 Transaction, Audit와 Outbox가 함께 Rollback되는지 확인한다.

## 진입 기준

- CRM Prisma Validate, TypeScript strict, Build와 17개 테스트가 통과한다.
- OpenAPI와 Event Proposal 정적 검증이 통과한다.
- ERP·QMS·WMS·PLM 비간섭 회귀검사가 통과한다.

## 종료 기준

- 네 가지 Pilot 시나리오와 중복·변조 Event 테스트 증적이 존재한다.
- `liveExternalDelivery`가 `false`로 유지된다.
- 실 Adapter 전환 전 Claude·EA와 각 Event Owner가 계약을 추인한다.
- Unified Portal Shell 승인 전 Web을 만들지 않는다.

## Rollback

- CRM 앱과 `crm` Schema만 배포 대상에서 제외한다.
- 다른 시스템 Schema와 계약은 변경하지 않았으므로 연계 Owner의 Rollback은 필요하지 않다.
- Shadow 데이터는 운영 원본이 아니며 삭제는 별도 승인된 보존정책에 따른다.
