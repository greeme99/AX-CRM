# AX-CRM PRM 통합 개발 계획

## 1. 적용 범위

제공된 `CRM_PRM 통합.md`의 PRM 요구를 AX-EP CRM 로드맵에 반영한다. Salesforce Sales Cloud·Experience Cloud의 제품명을 그대로 도입하는 계획이 아니라, AX-EP의 Keycloak·공통 Portal·CRM·ERP·MDM·SCM 경계에 맞춘 파트너 관계 관리 기능 계획이다.

파트너 사용자는 AX-EP 공통 SSO와 별도 파트너 권한·회사 범위를 사용한다. 파트너 포털을 실제 외부에 공개하려면 AX-IMP가 외부 사용자 인증·접근 정책을 승인한 뒤 별도 배포 경로를 결정한다.

## 2. 데이터 소유권

| 영역 | 소유 시스템 | CRM의 역할 |
|---|---|---|
| 확정 거래처 코드·법인 식별·파트너 기본정보 | MDM·ERP | 읽기 Projection과 관계 상태 관리 |
| 품목·BOM·표준 단가·여신·재고 | MDM·ERP | 조회 API/Event 소비. 원장 수정 금지 |
| 파트너 담당자·파트너 등급·영업 권한 | CRM, 인증 원천은 Keycloak | 파트너 관계와 업무 범위 관리 |
| Deal Registration·중복 심사·승인 이력 | CRM | 원본 소유 |
| Lead 배분·영업기회·활동·견적 버전 | CRM | 원본 소유 |
| 확정 수주·출하·매출·수수료 지급·리베이트 실적 | ERP | CRM은 결과 Projection과 대시보드만 제공 |
| MDF 신청·승인·집행 증적 | CRM 또는 별도 마케팅 업무 Owner | CRM은 승인 workflow와 집계. 회계·지급은 ERP |

타 시스템 DB 직접 JOIN·FK·Dual Write는 사용하지 않고 승인된 REST·CloudEvents·Outbox·Inbox로 연계한다.

## 3. 기능 범위와 단계

### Phase 1. 파트너 기준정보와 격리 기반

- 파트너 등급, 채널 유형, 지역, 사업부, 담당 영업조직의 코드 체계를 MDM·ERP와 정합화한다.
- `partner_accounts` 또는 기존 거래처 Projection 위에 CRM 관계 속성을 추가하되 ERP·MDM 원본을 변경하지 않는다.
- `company_code`, `sales_org_codes`, `business_unit_codes`, 파트너 ID를 조합한 데이터 격리를 적용한다.
- 파트너 A는 파트너 B의 Deal Registration·Lead·Quote·활동을 조회하거나 수정할 수 없어야 한다.
- 검증 사용자는 파트너 관리자·파트너 영업·본사 영업·채널 관리자 역할로 분리한다.

### Phase 2. PRM MVP와 채널 충돌 방지

- **Deal Registration**. 파트너가 고객·제품·지역·예상 금액·예상 수주일을 등록하고 본사 승인을 요청한다.
- **중복·채널 충돌 심사**. 사업자번호 또는 ERP 고객 ID, 지역, 제품군, 활성 Opportunity를 기준으로 자동 후보를 찾고 본사 담당자가 승인·반려·병합 요청을 처리한다.
- **선점 보호**. 승인된 Deal Registration에 유효기간과 보호 상태를 부여하고, 동일 고객·제품군의 직판/타 파트너 등록을 충돌 상태로 표시한다.
- **Lead Distribution**. 본사 유입 Lead를 지역·파트너 등급·제품군·용량 기준으로 배정하고 배정 이력과 수락 기한을 보존한다.
- 승인된 Deal Registration은 CRM Opportunity로 전환하되 원본 파트너·승인 이력·보호기간을 잃지 않는다.
- 파트너 포털 화면은 AX-EP 공통 셸과 공통 알림·사용자 메뉴를 사용한다. 별도 로그인·자체 세션을 만들지 않는다.
- 파트너 등록자 권한은 `crm:partner-sales` 후보 역할로 분리하며, AX-IMP가 외부 사용자 인증 정책과 함께 승인하기 전에는 기존 영업 역할을 임시 대체값으로 확정하지 않는다.

### Phase 3. 견적과 주문 요청 연계

- 파트너는 MDM·ERP가 제공하는 표준 품목·단가를 이용해 CRM Quote 초안을 생성한다.
- 재고·여신·복잡한 할인·세금 계산은 화면 조회 시 ERP 승인 API를 호출하거나 ERP Projection을 사용한다. CRM에 계산 원장을 복제하지 않는다.
- Quote 승인 전에는 ERP 수주를 생성하지 않는다.
- Quote가 승인되고 수주 확정 조건을 만족하면 CRM은 `com.ax.crm.erp-handoff.requested.v1`의 `SALES_ORDER`만 Outbox로 발행한다.
- ERP 회신으로 외부 주문 ID와 상태를 Projection에 반영한다.
- 품목·표준 단가·확정 거래처 코드는 ERP/MDM의 실시간 API 또는 승인된 배치 Event로 갱신한다.

### Phase 4. 실적·MDF·리베이트 분석

- ERP 확정 매출·출하·수주 실적을 파트너·제품군·지역 기준으로 Projection한다.
- 파트너 목표 대비 실적, Deal Registration 전환율, Lead 수락·전환율, 파이프라인, Quote 승인율을 대시보드로 제공한다.
- MDF 신청·승인·집행 증적과 파트너 캠페인 활동을 CRM에서 관리한다.
- 리베이트율·지급 전표·회계 확정은 ERP가 소유하고 CRM은 결과와 계산 근거를 읽기 전용으로 표시한다.

## 4. 후보 API·Event 계약

중앙 Event Catalog 등록 전까지는 후보 계약으로 관리하며, AX-IMP·Platform·ERP Owner 승인을 선행한다.

| 계약 후보 | 방향 | 용도 |
|---|---|---|
| `POST /api/v1/partner/deal-registrations` | 파트너 → CRM | Deal Registration 생성·승인 요청 |
| `com.ax.crm.partner.deal-registration.requested.v1` | CRM → 본사 업무 | 승인 workflow 시작 |
| `com.ax.crm.partner.deal-registration.approved.v1` | CRM → CRM/ERP 연계 | 보호기간과 Opportunity 전환 확정 |
| `com.ax.crm.partner.deal-registration.rejected.v1` | CRM → 파트너 알림 | 반려 사유 전달 |
| `com.ax.crm.partner.lead.assigned.v1` | CRM → 파트너 | Lead 배정 통지 |
| `com.ax.crm.quote.approved.v1` | CRM → ERP 연계 | 수주 전환 가능 상태 통지 |
| 기존 `com.ax.crm.erp-handoff.requested.v1` | CRM → ERP | 승인된 수주만 ERP에 전송 |

모든 쓰기 API는 `Idempotency-Key`, 모든 Event는 CloudEvents 1.0·Outbox·멱등 Inbox·감사 추적을 적용한다. 파트너 개인정보와 영업 본문 원문을 알림 Event에 포함하지 않는다.

## 5. 보안·운영 요구

- 파트너 간 데이터 격리는 API 조회·단건·수정·Event 소비 모두에 적용한다.
- 파트너 권한이 없는 사용자는 목록에서 제외하고 단건은 404 또는 정책에 정의된 거부 응답을 사용한다.
- 파트너 포털은 Keycloak OIDC와 승인된 외부 사용자 정책을 사용하며 CRM 자체 사용자 테이블·비밀번호·세션을 만들지 않는다.
- 외부 노출 시 API Gateway/DMZ를 경유하고 IP 허용목록, mTLS, OAuth 2.0 또는 플랫폼 승인 인증 방식을 적용한다.
- Salesforce의 Partner Community Login·Member 라이선스 선택은 제품 라이선스 이슈이므로 AX-EP에서는 외부 사용자 수·접속량·역할별 용량 정책으로 재검토한다.

## 6. 단계별 완료 기준

| 단계 | 완료 기준 |
|---|---|
| Phase 1 | 파트너 코드·등급 계약 승인, 파트너 간 교차 조회·수정 누출 0건 |
| Phase 2 | Deal Registration 승인·반려·중복 충돌·보호기간, Lead 배정·수락 기한 테스트 통과 |
| Phase 3 | 표준 단가 조회, Quote 승인, `SALES_ORDER` Handoff, ERP 회신·멱등 재처리 통과 |
| Phase 4 | ERP 실적 Projection 멱등성, MDF workflow, 리베이트 결과 대시보드 합계 검증 |

## 7. 선행 승인과 다음 작업

1. 영업·채널 Owner가 파트너 등급, Deal Registration 보호기간, 충돌 판정 기준을 확정한다.
2. AX-IMP가 파트너 외부 사용자 역할과 Keycloak 접근 모델을 확정한다.
3. AX-Platform Event Catalog 담당자가 후보 Event type과 payload를 승인한다.
4. ERP·MDM Owner가 파트너·품목·단가·여신·재고 조회 계약과 실적 Event를 확정한다.
5. 승인 후 Phase 1 schema/API 설계와 Phase 2 MVP 구현을 시작한다.
