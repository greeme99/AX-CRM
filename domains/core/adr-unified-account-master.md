# ADR-CRM-001 (Draft): 통합 거래처 마스터(Customer·Partner 역할 구분 및 겸용) 설계

- **상태**: Draft (설계 초안 · 1~3단계 CRM 구현 반영, MDM 공식 계약 승인 대기)
- **작성일**: 2027-01-01
- **대상**: `AX-CRM` (Sales CRM + PRM), 연계 참조 `AX-MDM` / `AX-ERP`

## 1. 배경 및 문제

기존 AX-CRM은 `crm.account_projections`(MDM/ERP 정본 읽기 Projection)에 `roles JSONB` 컬럼을 보유하고 있으나, 실제 적재 시 `CUSTOMER` 역할만 반영하고 포털 화면에서도 Customer와 Partner를 한눈에 구분·필터링하거나 겸용 거래처(`Customer + Partner`)를 승격하는 UI/API가 분리되어 있었다.

## 2. 벤치마킹 조사 결론

| 솔루션 / 표준 | 통합 방식 | AX-CRM 채택 원칙 |
|---|---|---|
| **Salesforce Mfg Cloud** | 단일 `Account` + `IsPartner` 플래그 + 다중 역할 | 동일 법인 중복 생성 금지, `isPartner` 기반 PRM 기능 노출 |
| **MS Dynamics 365 Sales** | 단일 `Account` + `Relationship Type` | CRM 단일 테이블 유지, ERP AR/AP 역할 매핑 분리 |
| **SAP S/4HANA (BP)** | 중앙 `Business Partner` + BP Role 레이어 | **MDM 정본(1개 법인) + 역할 오버레이(다중 역할)** 정본 채택 |
| **세일즈포인트 / 리캐치** | 거래처 구분 배지 및 단일 타임라인 | 목록 세그먼트 필터·배지 및 통합 Account 360 UX 채택 |

## 3. 결정 사항

1. **단일 정본 유지.** 법인 기본정보(`erp_customer_id`, `customer_code`, `customer_name`, `country_code`, `currency`)는 기존 `crm.account_projections`를 유일한 읽기 정본으로 유지한다.
2. **역할 오버레이 분리.** `crm.account_relationship_profiles` 테이블을 추가해 CRM 소유의 관계 역할(`is_customer`, `is_partner`, `is_prospect`), 고객 세그먼트(`customer_segment`), 파트너 등급/채널(`partner_tier`, `partner_channel_type`)을 관리한다.
3. **겸용 거래처 지원.** 동일 법인이 고객이자 대리점(리셀러)인 경우 `is_customer = true AND is_partner = true`로 표현한다.
4. **MDM 연동 확장(3단계).** `com.ax.mdm.partner.created.v1` / `updated.v1` 소비 시 활성 `CUSTOMER` 뿐 아니라 활성 `PARTNER` 역할도 `account_projections`에 반영한다.
5. **소유권 불변식.** ERP/MDM 원본(세무·사업자번호·신용·청구·리베이트 회계)은 CRM에서 수정하지 않는다.

## 4. API 계약

- `GET /api/v1/accounts?role=CUSTOMER|PARTNER|BOTH&q=` — 단일 목록 조회 및 역할 필터. 응답에 `roles`, `isCustomer`, `isPartner`, `isBoth`, `partnerTier`, `partnerChannelType`, `customerSegment` 포함.
- `GET /api/v1/accounts/:erpCustomerId` — Account 360 상세 조회에 `relationship` 객체 통합.
- `PATCH /api/v1/accounts/:erpCustomerId/roles` (`crm:sales-manager` · `crm:admin`) — CRM 관계 역할 및 세그먼트/등급/채널 갱신(감사 로그 기록).

## 5. UI/UX 규칙

- [고객 정보] 탭 상단에 **통합 거래처 마스터** 카드와 세그먼트 탭(`전체 | Customer | Partner | 겸용`)을 제공한다.
- 목록 행에 `Customer` / `Partner` / `겸용` 배지를 표시하고, Account 360과 역할 변경 대화상자를 제공한다.

## 6. 단계별 적용

- **1단계.** `GET /api/v1/accounts?role=...` 필터 + 포털 세그먼트 탭·배지.
- **2단계.** `crm.account_relationship_profiles` + `PATCH /api/v1/accounts/:id/roles` + Account 360 통합.
- **3단계.** `integration.rs`에서 활성 `CUSTOMER`·`PARTNER` 역할 모두 수신 + `domains/core/mdm-request-crm.md` 계약 개정 요청.
