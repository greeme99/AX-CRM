# AX-CRM MDM 거래처 Projection 요청서

## 요청 대상

- MDM 담당: 거래처 원본과 `partner.created/updated.v1` 발행 계약 승인.
- AX-Platform Event Catalog 담당: 두 이벤트의 중앙 Catalog 등록과 테스트 Publisher 제공.

## 요청 이벤트

| 이벤트 | 용도 | 멱등·순서 기준 |
|---|---|---|
| `com.ax.mdm.partner.created.v1` | CRM `account_projections` 최초 생성 | `eventId`, `companyCode:erpCustomerId`, `sourceVersion` |
| `com.ax.mdm.partner.updated.v1` | CRM 거래처 읽기 Projection 갱신 | 같은 business key, 낮은 `sourceVersion` 무시 |

## 최소 Payload

```json
{
  "companyCode": "1000",
  "erpCustomerId": "00000000-0000-0000-0000-000000000001",
  "customerCode": "C10001",
  "customerName": "Example Customer",
  "status": "ACTIVE",
  "countryCode": "KR",
  "currency": "KRW",
  "roles": ["CUSTOMER"],
  "sourceVersion": 1
}
```

- `companyCode`, `erpCustomerId`, `sourceVersion`는 필수다.
- CRM은 MDM 원본을 변경하지 않고 위 필드만 읽기 Projection으로 저장한다.
- `roles`는 개인정보나 담당자 원문을 포함하지 않는 거래처 분류값이어야 한다.
- `sourceVersion`이 저장값보다 낮은 이벤트는 무시한다.
- at-least-once 재전송과 원본 Event ID 보존을 요구한다.

## 완료 회신 요청

1. 이벤트 type·payload·sourceVersion 의미 승인.
2. 중앙 Event Catalog 등록 버전과 테스트 Publisher 제공.
3. 회사 코드와 ERP 고객 ID의 원천·형식 확인.

## 2026-12-12 GitHub 동기화 확인

AX-Platform 원격 `@ax/event-schema` 0.9.0의 `mdm-events.ts`에 `partner.created.v1`·`partner.updated.v1`가 존재하는 것을 확인했다. 따라서 이벤트 명칭은 공용 Catalog 후보와 일치한다. 다만 CRM Projection 계약의 payload·`sourceVersion` 의미 승인과 테스트 Publisher 제공 회신은 아직 없어, `crm-event-proposals.yaml`의 `OWNER_CONTRACT_REQUIRED` 상태와 실제 T5 연계 검증은 유지한다.
