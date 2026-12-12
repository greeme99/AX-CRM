# R-3 CRM 소비자 엔드포인트 계약 (확정)

## 범위와 상태

- 상태: **확정** (2026-12-11). ERP(:4020)·QMS(:4070) Owner가 수신 경로·인증·회신 이벤트를 구현하고 실측 왕복 검증을 마쳤으며, AX-CRM은 이 계약에 맞춰 Outbox HTTP 릴레이와 페이로드를 구현했다.
- 파일명은 기존 참조 호환을 위해 `-draft`를 유지한다.
- 요청 본문은 CloudEvents 1.0 JSON Envelope다. 전사 Golden Master 표준 코드는 `companyCode: "AX"`, `plantCode: "P01"`이다.

## 공통 전달 계약

| 항목 | 확정 |
|---|---|
| 인증 | `X-Internal-Event-Secret: ${INTERNAL_EVENT_SECRET}` (ADR-025, 개발 기본값은 각 서비스 env에서 설정). Bearer 토큰이 있으면 OIDC 검증을 우선한다. |
| 요청 본문 | `specversion`, `id`, `source`, `type`, `time`, `datacontenttype`, `data`를 포함한 CloudEvents 1.0 JSON. |
| 멱등 키 | HTTP `Idempotency-Key`가 아니라 CloudEvent `id`다. 같은 `id`와 같은 payload hash는 중복 성공, 다른 hash는 409이다. |
| 응답 | 신규 수신 202(CRM 수신은 200), 같은 Event 재전송 200, 형식 오류 400, 인증·권한 401·403, Event ID 충돌 409, 업무 처리 불가 422. |
| 전달 | at-least-once Outbox 전송. 5xx·네트워크 오류만 재시도하고 4xx는 재시도 없이 격리(`crm.outbox.dead_lettered_at`, `last_error`)해 운영 조치 대상으로 남긴다. |

## CRM 발행 2종

| Event | 수신 경로 | data 필수 필드 | 수신 처리 |
|---|---|---|---|
| `com.ax.crm.erp-handoff.requested.v1` | ERP `POST http://127.0.0.1:4020/api/v1/internal/events/crm-erp-handoff-requested` (202) | `handoffId`, `correlationId`, `quoteId`, `opportunityId`, `erpCustomerId`, `handoffType`(`SALES_ORDER`), `requestedAt`, `companyCode`, `quoteSnapshot`(통화·라인의 승인 시점 스냅샷) | ERP가 Handoff를 수락한 뒤 `com.ax.erp.crm-handoff.completed.v1`(`correlationId`, `status: ACCEPTED\|REJECTED`, `externalId`는 ACCEPTED 필수, `reason`은 REJECTED 필수, `companyCode`)을 CRM `POST /api/v1/internal/events`로 회신한다. `correlationId`는 `crm.external_handoffs.correlation_id`다. |
| `com.ax.crm.customer-claim.referred.v1` | QMS `POST http://127.0.0.1:4070/api/v1/internal/events/crm-customer-claim-received` (202) | `claimId`, `qmsCorrelationId`, `erpCustomerId`, `severity`, `title`, `companyCode` (`productId` 선택, `referredAt` 포함) | QMS가 Case를 1회 생성하고 `com.ax.qms.customer-claim.status-changed.v1`(`qmsCorrelationId`, `qmsCaseId`, `claimId`, `status: RESPONSE_READY`, `companyCode`)과 `com.ax.qms.capa.completed.v1`(`capaId`, `claimId`, `companyCode`)을 CRM으로 회신한다. |

- `com.ax.crm.customer-claim.received.v1`는 QMS로 릴레이하지 않는다. Case 중복 생성을 막기 위해 `referred.v1` 1종만 전달한다(R-3-2 결정).
- 일반 Opportunity Handoff에서는 `quoteId`·`quoteSnapshot`을 생략할 수 있다. PRM Quote Handoff에서는 두 필드를 포함하며 ERP 수주 검증 입력으로 사용한다.
- 수신 성공은 수신측 영속과 Projection 반영을 뜻하며, ERP 수주 확정이나 QMS 조사·CAPA 완료를 뜻하지 않는다.

## CRM Outbox HTTP 릴레이 설정

`EVENT_RELAY_MAP`(JSON 객체)에 등록된 유형만 전달한다. 값은 URL 문자열, URL 배열, `{ "target", "url" }` 배열(ADR-025 MDM 형식)을 모두 받는다. `INTERNAL_EVENT_SECRET`이 없으면 릴레이를 시작하지 않는다. 주기는 `OUTBOX_RELAY_INTERVAL_MS`(기본 2000, 최소 500)다.

```json
{
  "com.ax.crm.erp-handoff.requested.v1": "http://127.0.0.1:4020/api/v1/internal/events/crm-erp-handoff-requested",
  "com.ax.crm.customer-claim.referred.v1": "http://127.0.0.1:4070/api/v1/internal/events/crm-customer-claim-received"
}
```

## CRM 수신 추가: MDM 품목 Projection

| Event | 처리 |
|---|---|
| `com.ax.mdm.item.created.v1`, `com.ax.mdm.item.updated.v1` | `crm.item_projections`를 `(companyCode, id)`로 upsert한다. 이벤트 `time`이 저장값보다 오래되면 덮어쓰지 않는다. |
| `com.ax.mdm.item.deactivated.v1` | 같은 행의 `status`를 갱신한다(값이 없으면 `INACTIVE`). 다른 컬럼은 유지한다. |

조회 API는 `GET /api/v1/items`(품목, `q`·`status`·`page`·`size`)와 `GET /api/v1/accounts`(ERP 고객, `q`·`page`·`size`)이며 OpenAPI(`openapi.yaml`)에 정의했다. MDM 측 릴레이 맵에 CRM 수신 URL(`http://127.0.0.1:4060/api/v1/internal/events`)을 등록해야 Projection이 채워진다.
