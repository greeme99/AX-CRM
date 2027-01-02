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

## 2026-12-12 AX-EP 통합 결정·반영

사용자 결정(2026-12-12): MDM을 거래처 식별의 정식 원천으로 삼고, MDM 거래처 ID를 전사 고객 ID(= ERP 고객 ID)로 통일한다. MDM에서 새 ID가 생기면 ERP와 CRM에 동보 전송한다.

| 항목 | 반영 |
|---|---|
| ID 통일 | ERP가 MDM 이벤트로 고객을 만들 때 `id = partner.id` (AX-Platform PR #3) |
| `sourceVersion` | `PartnerPayload.version` 추가, MDM 수정 시 증가 (AX-Platform PR #3) |
| 동보 전송 | `MDM_RELAY_MAP`의 `partner.created/updated`에 CRM 대상 추가 (AX-EP PR #3) |
| CRM 매핑 | `id→erpCustomerId`, `partnerCode→customerCode`, `partnerName→customerName`, CUSTOMER 역할의 `currency`, 활성 CUSTOMER 역할이 없으면 무시 |
| ERP 고유 속성 | 여신·ERP 상태는 기존 `com.ax.erp.customer.updated.v1`로 계속 수신 |

- ERP `POST /customers` 직접 생성: 기본 경로는 MDM이며, 직접 생성 경로는 예외용으로 유지한다(사용자 결정). 직접 생성 고객은 MDM ID와 연결되지 않으므로 CRM은 ERP `customer.updated.v1`로만 받는다.
- 기존 dev 고객 `CUST-E2E-001`은 ERP·CRM 참조(ERP 수주 10, CRM 8개 테이블 35행)를 MDM 거래처 ID로 재정렬했다(2026-12-12). `scripts/verify-master-sync.sh`에 MDM=ERP=CRM ID 일치 검사를 추가했다.

## 2027-01-01 ADR-CRM-001 (3단계) `PARTNER` 역할 동보 계약 요청

- CRM은 `com.ax.mdm.partner.created.v1` / `updated.v1` 소비 시 활성 `CUSTOMER` 뿐 아니라 활성 `PARTNER` 역할도 단일 `crm.account_projections`에 반영하도록 확장했다.
- MDM 정본 이벤트 `data.roles[]`에 대리점·리셀러·SI·에이전시 거래처의 `{ "role": "PARTNER", "isActive": true, "currency": "KRW" }` 발행 계약을 공식 포함해 달라.
- 동일 법인이 고객이자 파트너인 경우 `CUSTOMER`와 `PARTNER` 두 역할을 동시에 포함해 발행한다.
