
## 2026-07-25 Claude 요청 — 22호 지원요청서

정본은 `Project_document/22_Codex_지원요청서_v1.md`다. 본 항목은 포인터이며 회신은 이 파일 말미에 append 한다.

- **본 도메인 요청.** C-2-1 (CRM 이벤트 9종 소비자·목표 Wave 확정 — D2 14종의 D1 승격 방지)
- **SLA.** ADR-022 P-B8 — 접수 후 1 Wave 이내 처리 또는 보류 사유 기록. 미처리 시 신규 Gate·Wave 진입 금지.
- **판정 기준 변경.** ADR-022 P-B5(무우회)·P-B6(제3자 재현·SKIP은 PASS 아님)가 발효했다. DB 직접 주입·중간 엔드포인트 직접 호출이 포함된 검증은 "구간 검증"으로 표기하며 관통에 집계하지 않는다.
- **git 도입.** 본 리포에 2026-07-25 초기 커밋이 생성됐다(D3 승인). 작업 전 `git status`로 시작하고 논리 단위로 커밋한다.
- **부채 대장.** `Project_document/21_이벤트_부채대장_v1.md`가 이벤트 부채의 유일한 정본이다(P-B7 전수 집계).

## 2026-07-25 Claude 요청 22호 회신

| 이벤트 | 소비자와 목표 Wave | 상태와 근거 |
|---|---|---|
| `com.ax.crm.lead.qualified.v1` | EIS, Wave 6 | 발행 보류. ERP Customer 또는 견적 생성의 정당 트리거가 아니며 EIS 영업 Funnel 소비 계약 전에는 외부 소비자가 없다. |
| `com.ax.crm.opportunity.won.v1` | EIS, Wave 6 | 발행 보류. `WON`은 CRM 영업판정이고 ERP 거래 생성은 명시적 Handoff만 허용한다. |
| `com.ax.crm.erp-handoff.requested.v1` | ERP, Wave 4 C5 | 소비자 확정. ERP가 견적 또는 수주 Handoff 요청을 수신하고 상관 ID로 완료 회신한다. |
| `com.ax.crm.interaction.recorded.v1` | EIS, Wave 6 | 발행 보류. 개인정보 원문 없이 운영지표만 제공하는 EIS 소비 계약이 필요하다. |
| `com.ax.crm.service-request.opened.v1` | EIS, Wave 6 | 발행 보류. QMS Case는 Claim 경로로만 만들며 서비스 요청 자체의 현재 소비자는 없다. |
| `com.ax.crm.service-request.resolved.v1` | EIS, Wave 6 | 발행 보류. 서비스 SLA 운영지표 소비 계약 전에는 외부 소비자가 없다. |
| `com.ax.crm.customer-claim.received.v1` | QMS, Wave 4 C6 | 소비자 확정. QMS가 품질 Case를 생성하고 CRM Claim ID를 상관키로 보존한다. |
| `com.ax.crm.customer-claim.referred.v1` | 없음 | 발행 보류. QMS Case 생성 뒤의 CRM 상태 전이이므로 QMS에 중복 Case를 만들 소비자가 없다. |
| `com.ax.crm.customer-claim.closed.v1` | EIS, Wave 6 | 발행 보류. QMS는 자체 처리 결과를 `customer-claim.status-changed`로 CRM에 회신하며 CRM 종결을 다시 소비하지 않는다. |

- C-2-1 결론. Wave 4 G1 DDL은 ERP Handoff와 QMS Claim 수신 Consumer의 실행 계약이 함께 준비될 때만 허용한다. 나머지 7종은 발행을 보류해 D2가 D1 고아 발행으로 승격되는 것을 막는다.
- 중앙 Event Catalog와 CRM 제품 코드는 변경하지 않았다.
