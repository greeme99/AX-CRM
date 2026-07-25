# AX-CRM Context Map

## 내부 Context

| Upstream | Downstream | 관계 | 계약 |
|---|---|---|---|
| Sales Engagement | Customer Service | Published Language | Contact·Account Reference |
| Sales Engagement | Customer 360 | Domain Event | Lead·Opportunity·Interaction Event |
| Customer Service | Customer Claim | Customer/Supplier | Service Request에서 Claim 생성 |
| Customer Claim | Customer 360 | Domain Event | 고객 안내 상태 Event |
| CRM Integration | 모든 업무 Context | Anti-Corruption Layer | 외부 ID·상태를 CRM 언어로 변환 |
| AI Assistance | Sales·Service | Conformist Read Model | 승인된 Snapshot을 입력하고 Insight만 반환 |

## 외부 시스템 경계

| 시스템 | Upstream Owner | CRM 소비 | CRM 제공 | 금지사항 |
|---|---|---|---|---|
| ERP | Customer·가격·견적·수주·청구 | Customer·Sales Order·Invoice 상태 | Opportunity Handoff 요청·상관 ID | ERP 원본 복제·직접 변경 |
| QMS | 품질조사·NCR·CAPA·8D | 고객 안내용 품질 Case 상태 | Customer Claim 접수·고객 상관 ID | QMS 내부 Workflow 변경 |
| WMS | 출고·재고·Lot·Serial | Goods Issue·배송 상관 상태 | Service 이행 참조 요청 후보 | 실물재고 변경 |
| EIS/Data Platform | 전사 KPI·분석모델 | KPI 정의 | CRM 업무 Event·Fact | 전사 KPI 원본 정의 |
| IAM | 사용자·Role·Token | OIDC Claims | 접근·민감정보 감사 Event | 자체 사용자·권한 DB 생성 |
| AI Platform | 모델·Prompt·AI 감사 | Insight 결과 | 최소화된 입력 Snapshot | 자체 모델 Gateway 구현 |

## Anti-Corruption 규칙

- 외부 Entity는 CRM Aggregate로 복제하지 않고 `externalSystem`, `externalId`, `externalVersion`, `lastEventAt`을 가진 Projection으로 보존한다.
- ERP Sales Order·Shipment Instruction Event에서 외부 참조 ID와 ERP Customer ID의 상관 Projection을 만들고 WMS Goods Issue를 고객 Timeline에 연결한다.
- 외부 상태는 CRM 업무 상태와 같은 Enum을 공유하지 않는다.
- 외부 요청은 `ExternalHandoff`로 추적하고 도메인 트랜잭션과 네트워크 호출을 한 트랜잭션으로 묶지 않는다.
- Outbox 발행 후 Adapter가 전달하며 실패는 재시도하고 최종 실패는 운영 Queue로 보낸다.
- 외부 원본과 Projection이 불일치하면 외부 원본을 우선하고 Reconciliation 대상으로 기록한다.
