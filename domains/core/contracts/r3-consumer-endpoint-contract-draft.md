# R-3 CRM 소비자 엔드포인트 계약 초안

## 범위와 상태

이 문서는 24호 R-3-1의 Wave 4 착수 전 초안이다. 중앙 Event Catalog와 타 도메인 코드는 변경하지 않는다. 경로는 수신 도메인 Owner의 구현 승인 전 제안값이며, 요청 본문은 CloudEvents 1.0 JSON Envelope다.

## 공통 전달 계약

| 항목 | 초안 |
|---|---|
| 인증 | OIDC 서비스 주체. 수신 도메인은 producer 역할을 허용하되 업무 사용자 우회 인증을 허용하지 않는다. |
| 요청 본문 | `specversion`, `id`, `source`, `type`, `time`, `datacontenttype`, `data`를 포함한 CloudEvents 1.0 JSON. |
| 멱등 키 | HTTP `Idempotency-Key`가 아니라 CloudEvent `id`다. 수신 Inbox는 `(id, type, payloadHash)`를 저장한다. 같은 `id`와 같은 hash는 중복 성공, 같은 `id`와 다른 hash는 409이다. |
| 응답 | 신규 Inbox 영속은 202, 같은 Event 재전송은 200, 형식 오류는 400, 인증·권한 오류는 401·403, Event ID 충돌은 409, 참조 무결성 또는 업무 처리 불가는 422다. |
| 전달 | at-least-once Outbox 전송이다. 5xx·네트워크 오류만 재시도하고 4xx는 DLQ 또는 운영 조치 대상으로 종료한다. |

## CRM 발행 2종

| Event | 소비자와 제안 수신 경로 | data 필수 필드 | 수신 처리와 성공 기준 |
|---|---|---|---|
| `com.ax.crm.erp-handoff.requested.v1` | ERP `POST /api/v1/internal/events/crm-erp-handoff-requested` | `handoffId`, `opportunityId`, `erpCustomerId`, `handoffType`, `requestedAt`, `companyCode` | ERP가 `handoffId`를 상관키로 Pending Handoff Projection을 1회 생성한다. 견적·수주 생성 자체는 ERP의 별도 승인 업무 처리이며 이 HTTP 수락 응답에 포함하지 않는다. |
| `com.ax.crm.customer-claim.received.v1` | QMS `POST /api/v1/internal/events/crm-customer-claim-received` | `claimId`, `erpCustomerId`, `severity`, `receivedAt`, `companyCode` | QMS가 CRM `claimId`를 외부 상관키로 보존한 품질 Case 또는 Claim Projection을 1회 생성한다. `productId`는 선택 필드이며 수신 시 존재하면 참조만 한다. |

## 경계와 승인 필요사항

- `crm.customer-claim.referred.v1`는 이 계약의 수신 대상이 아니다. QMS Case를 중복 생성할 위험이 있어 등록 철회 판단은 Claude의 R-3-2로 분리한다.
- 수신 성공은 Inbox 영속과 도메인 Projection 반영을 뜻하며, ERP 견적·수주 확정 또는 QMS 조사·CAPA 완료를 뜻하지 않는다.
- ERP·QMS Owner가 경로와 422 업무오류 세부 코드를 승인한 뒤에만 Relay Map과 수신 Controller를 구현한다.
