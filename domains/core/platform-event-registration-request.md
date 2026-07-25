# AX-CRM Platform Event Catalog 등록 요청

## 요청 범위

Platform Team이 `contracts/crm-event-proposals.yaml`의 CRM 발행 Event 9종과 Owner 계약이 필요한 소비 Event를 검토한다. CRM 팀은 중앙 Package를 직접 수정하지 않는다.

## 결정 요청

- CRM 발행 Event 9종의 명칭·Owner·Payload 호환성 승인.
- ERP Customer 변경과 견적·수주 Handoff 결과 Event 계약.
- QMS Customer Claim 접수·고객 안내 상태 회신 Event 계약.
- at-least-once, 업무키 Ordering, Retry·DLQ·재처리 관측성 책임 경계.
- Pilot에서 사용할 Broker Adapter와 Mock 교체 Gate.

## 호환성 요구

- CloudEvents 1.0과 `com.ax.{domain}.{entity}.{action}.v{n}`을 따른다.
- 개인정보 원문과 AI Prompt를 Event에 포함하지 않는다.
- 생산자는 Transactional Outbox, 소비자는 Event ID·Version 기반 Inbox를 사용한다.
- CRM `WON`과 ERP 견적·수주 완료를 같은 상태로 합치지 않는다.
- CRM Claim 접수와 QMS 품질조사 완료를 같은 상태로 합치지 않는다.

## 처리 결과 (Platform Team, 2026-07-19)

**등록 완료.** CRM 발행 9종을 `packages/event-schema/src/crm-events.ts`에 등록(v0.5.0, tsc 통과). 명칭·Owner·CloudEvents 봉투 규약 승인.

**ERP 계약.** `com.ax.erp.customer.updated.v1`·`com.ax.erp.crm-handoff.completed.v1`을 ERP 계약으로 신규 등록(erp-events.ts). 발행 구현은 ERP(Claude) backlog.

**QMS 계약.** CRM이 기대한 `com.ax.qms.customer-claim.status-changed.v1`은 QMS 발행 목록에 없었으나, QMS 발행 이벤트로 확정·등록해 클레임 이관→회신 경로를 완결(06 ADR-018·019). CRM 소비 계약은 그대로 유효.

**전달·재처리 책임.** at-least-once·업무키 Ordering·Retry/DLQ·관측성은 ADR-005 기준을 따른다. 과도기 전송은 Outbox + HTTP 포워딩(`EVENT_RELAY_MAP`), 실브로커 도입 시 pub/sub로 교체하되 계약은 불변. 소비자는 Idempotent Consumer(Inbox) 필수.
