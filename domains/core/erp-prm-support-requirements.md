# ERP 지원 요구서: PRM Quote·Sales Order 연계

문서 상태: ERP Owner 검토 요청.

작성 기준: AX-CRM PRM Phase 3 구현 상태와 `CRM_PRM 통합.md`의 데이터 소유권·연계 원칙.

## 1. 요청 목적

파트너가 CRM에서 Quote를 작성·제출하고 본사 승인 후 ERP Sales Order로 전환할 수 있도록 ERP 연계 계약과 검증 기능을 제공한다.

CRM은 파트너 관계, Deal Registration, Opportunity, Quote 버전·승인·Handoff 이력을 소유한다. ERP는 확정 거래처, 품목, 표준단가, 재고, 여신·세금·할인 계산, Sales Order 원장을 소유한다.

ERP 지원 없이는 CRM이 Quote 초안과 승인 이력까지만 관리할 수 있으며, 실제 주문 생성과 주문 확정 Projection은 완료할 수 없다.

## 2. CRM 현재 기준선

CRM에는 다음 기능이 구현되어 있다.

- 승인 Quote: `DRAFT → SUBMITTED → APPROVED/REJECTED`.
- 승인 Quote의 `POST /api/v1/partner/quotes/{id}/handoff`.
- ERP Handoff 전제 검증: Opportunity `WON`, ERP 고객 ID 존재, 기존 Handoff 미진행, If-Match-Version.
- Outbox Event: `com.ax.crm.erp-handoff.requested.v1`.
- ERP 회신 수신: `com.ax.erp.crm-handoff.completed.v1`.
- 회신 Projection: Handoff와 Quote의 `orderStatus`, `erpOrderId`, `orderUpdatedAt`.
- Quote 초안 품목 선행검증: 회사 범위 MDM Projection의 `ACTIVE` 품목만 허용.

## 3. ERP 제공 요구사항

### R1. Sales Order Handoff 수신

ERP는 CRM Outbox의 `com.ax.crm.erp-handoff.requested.v1`를 수신해야 한다.

필수 `data` 필드.

| 필드 | 타입 | 설명 |
|---|---|---|
| `handoffId` | UUID | CRM Handoff 식별자 |
| `correlationId` | UUID | 요청·회신 상관관계 키. 유일해야 함 |
| `quoteId` | UUID | 승인 Quote 식별자 |
| `opportunityId` | UUID | CRM Opportunity 식별자 |
| `erpCustomerId` | UUID | ERP 거래처 식별자 |
| `handoffType` | string | 현재 값은 `SALES_ORDER`만 허용 |
| `companyCode` | string | 법인 경계 |
| `quoteSnapshot` | object | 승인 시점의 통화·품목·수량·단가 스냅샷 |

ERP는 `correlationId`를 Sales Order 생성 작업에 저장하고, `quoteSnapshot`을 검증 입력으로 사용한다. 동일 요청을 재수신해도 Sales Order를 중복 생성하지 않아야 한다.

### R2. Quote 원장 검증

ERP는 Handoff 처리 시 다음을 검증하고 결과를 회신해야 한다.

- 거래처가 유효하고 `companyCode`·영업조직 범위가 일치하는지.
- Quote의 품목이 MDM·ERP 품목 Projection에 존재하고 판매 가능 상태인지.
- 표준단가·통화·단위·수량·가격 유효기간이 유효한지.
- 재고 가용량과 납기 가능 여부.
- 여신 한도·미수·거래처 판매 차단 여부.
- 세금·할인·가격 정책을 ERP 기준으로 계산할 수 있는지.
- Quote 버전과 승인 상태가 수주 생성 기준에 부합하는지.

검증·계산 결과의 원장은 ERP에 저장한다. CRM에는 계산 원장을 복제하지 않고 성공·거절 결과와 외부 주문 식별자만 Projection한다.

### R3. Handoff 완료 Event 회신

ERP는 처리 완료 후 CloudEvents 1.0 형식으로 `com.ax.erp.crm-handoff.completed.v1`를 발행해야 한다.

필수 `data` 필드.

| 필드 | 타입 | ACCEPTED | REJECTED |
|---|---|---|---|
| `correlationId` | UUID | 필수 | 필수 |
| `status` | string | `ACCEPTED` | `REJECTED` |
| `externalId` | string | 생성된 ERP Sales Order ID 필수 | 생략 가능 |
| `reasonCode` | string | 생략 가능 | 운영 조치용 거절 코드 권장 |
| `reason` | string | 생략 가능 | 거절 사유 필수 |

`ACCEPTED`이면 `externalId`는 재조회 가능한 안정적인 ERP Sales Order ID여야 한다. `REJECTED`이면 운영자가 조치할 수 있도록 `reason`은 필수이며 `reasonCode`를 권장한다. CRM은 두 값을 Quote Projection에 보관한다.

### R4. 멱등성과 재처리

- `correlationId`는 ERP에서 unique key로 관리한다.
- 동일 `correlationId`의 재수신은 최초 결과를 유지하고 중복 주문을 생성하지 않는다.
- CRM 재시도에 대비해 ERP 수신 API·Consumer는 5xx만 재시도 대상으로 처리한다.
- 영구 실패는 Dead Letter 또는 운영 조회 가능한 실패 저장소에 남긴다.
- 처리 결과 조회를 위한 운영용 상관관계 검색 기능을 제공한다.

### R5. 품목·단가·거래처 조회 계약

Quote 초안 작성 전에 CRM/Portal이 사용할 다음 읽기 전용 계약을 제공해야 한다.

- 품목: 품목 ID, 품목 코드, 품목명, 판매 상태, 판매 단위, 기본 통화.
- 표준단가: 품목 ID, 거래처·영업조직 적용 범위, 통화, 단가, 유효 시작·종료일, 가격표 버전.
- 거래처: ERP 고객 ID, 법인, 판매 조직, 통화, 여신 상태.
- 재고/납기: 품목 ID, 플랜트 또는 출하 거점, 가용 수량, 예상 납기.

읽기 계약은 승인된 REST API 또는 CloudEvents Projection 중 하나로 확정한다. CRM이 ERP 테이블을 직접 조회하거나 JOIN하지 않는다.

## 4. 보안·운영 요구

- ERP 수신 경로는 AX-Platform 승인 Gateway 또는 Event Relay를 경유한다.
- 서비스 간 인증은 Platform이 승인한 OAuth 2.0 client credentials 또는 mTLS를 사용한다.
- CRM 요청·회신에는 회사 경계와 correlation ID를 포함하고, 토큰·비밀값은 Payload나 로그에 기록하지 않는다.
- ERP는 CRM 서비스 계정에 Sales Order 생성과 상태 회신에 필요한 최소 권한만 부여한다.
- 외부 파트너에게 ERP endpoint를 직접 노출하지 않는다.
- 개발·검증 환경에 합성 거래처·품목·주문 데이터와 회신 시나리오를 제공한다.

## 5. ERP Owner 확정 요청사항

다음 항목을 ERP·MDM·Platform 담당자가 확정해 회신해야 한다.

1. Sales Order 수신 방식: Event Relay endpoint, 메시지 브로커, 또는 승인된 API.
2. ERP Sales Order ID 형식과 `externalId` 최대 길이.
3. Quote Line의 품목·단위·수량·가격·통화 필수 규칙.
4. 가격·재고·여신 검증의 동기/비동기 처리 방식과 최대 응답 시간.
5. `REJECTED` 사유 코드 목록과 재제출 가능 여부.
6. ERP Sales Order 취소·변경·확정 후속 Event의 Event type과 Payload.
7. 거래처·품목·단가·재고 조회 API의 OpenAPI 계약 또는 Projection Event 계약.
8. Sandbox endpoint, client 등록 절차, 테스트 계정·합성 데이터 제공 일정.
9. 운영 모니터링, 재처리, 장애 연락망과 SLA.

## 6. 완료 기준

- CRM Quote 승인 → ERP Handoff → ERP Sales Order 생성 → CRM `ACCEPTED` Projection 시나리지가 통과한다.
- 잘못된 거래처·품목·단가·재고·여신 조건은 ERP가 `REJECTED`와 사유를 회신하고 CRM Quote에 Projection된다.
- 동일 `correlationId`를 2회 이상 전송해도 ERP Sales Order가 1건만 생성된다.
- CRM이 ERP 테이블을 직접 접근하지 않고 승인된 계약만 사용한다.
- 외부 주문 ID와 상태가 Quote·Opportunity·Handoff에서 일관되게 조회된다.
- 장애·재시도·Dead Letter·운영 재처리 증적을 확인할 수 있다.

## 7. 범위 제외

- CRM의 ERP 가격·재고·여신 계산 로직 구현.
- CRM의 Sales Order·출하·매출 원장 생성.
- ERP 내부 할인·세금·회계·가용성 알고리즘 변경.
- ERP DB 직접 연결 또는 Dual Write.
