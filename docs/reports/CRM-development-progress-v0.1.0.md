# AX-CRM 개발 진척 및 벤치마킹 현황

| 항목 | 값 |
|---|---|
| 문서 ID | AXCRM-RPT-PROGRESS-001 |
| 버전·기준일 | v0.1.0 · 2026-12-14 |
| 문서 상태 | Draft — 현업·보안·운영 승인 전 |
| 구현 기준 커밋 | `3f06be5` |
| 작성 근거 | 저장소 코드·OpenAPI·PRD·통합계획·자동시험·`doc/CRM 솔루션 개발 참조.md` |

## 1. 한눈에 보는 진척

AX-CRM은 G0 승인 이후 G1 Backend 골격과 G2 Sales·Service·Claim·Customer 360·AI Mock을 구현했고, G3는 Mock/Shadow 통합까지 진행된 상태다. CRM Web Workbench와 MES 룩앤필도 구현되어 있다. 실 Broker·실 ERP/QMS Adapter·운영 DB Migration·제한 사용자 Pilot·Gate 6은 아직 완료로 판정하지 않는다.

| 지표 | 현재 확인값 | 판정 |
|---|---:|---|
| OpenAPI 경로 | 50 | 계약 구현 범위 |
| OpenAPI operation | 63 | GET 28 / 쓰기 35 |
| OpenAPI schema | 70 | 정적 계약 기준 |
| Rust 자동시험 | 38개 통과 | 단위·정책·통합 Mock 기준 |
| G0 | 완료 | 사용자 승인 및 ADR-018 반영 |
| G1 | 완료 | 인증·권한·멱등·Outbox·Inbox·Health |
| G2 | 구현 | Sales·Service·Claim·360·PRM·AI Mock |
| G3 | Mock/Shadow | 실 외부 전송은 보류 |
| G4 Gate 6 | 미착수 | 운영·Pilot·실 Adapter 승인 필요 |

판정은 코드와 자동시험의 존재를 뜻하며 운영 승인, 실제 외부 시스템 연결, 현업 UAT, 성능·보안·복구 성적서를 포함하지 않는다.

## 2. 계획 단계 대비 구현 현황

| 단계 | 현재 구현 | 남은 검증·인수 조건 | 상태 |
|---|---|---|---|
| G0 Business·Domain·Contract | 소유권, 상태전이, RBAC, 개인정보 보류 정책, OpenAPI/Event, E2E 후보와 ADR-018 정리 | 개인정보·역할 정책 및 ERP/QMS 운영 계약의 Governance Debt 해소 | 완료·조건부 |
| G1 Platform-Native Backend | Rust API, OIDC/Keycloak 경계, RFC 9457, 멱등성, 낙관적 version, 감사, Outbox/Inbox, readiness | 실 Keycloak·운영 DB·플랫폼 패키지 관통 검증 | 구현 |
| G2 Sales | Lead, Contact, Opportunity, Interaction, Account 360, Timeline, 다통화 환율 | 멀티 파이프라인과 영업일보·대시보드 후속 구현 | 구현·부분 |
| G2 PRM | Deal Registration, 중복/충돌 심사, Lead Distribution, Quote 초안·검토·ERP Handoff, 페이지/필터 | 파트너 목표·MDF·리베이트, 실 ERP 계약 | 구현·부분 |
| G2 Service/Claim | Service Request·SLA, Customer Claim, QMS 상태 Projection | 실 QMS Adapter와 운영 응답 책임 계약 | 구현·Mock |
| G2 AI | Human-in-the-loop Insight Mock과 상태/검토 계약 | 실 모델·근거·평가·운영 정책 | Mock |
| G3 통합 | Shadow Outbox/Inbox, Archive 배선, 재처리·DLQ 분류 | 실 Broker/Adapter, 관측성·장애 복구·Pilot | Mock/Shadow |
| G4 Gate 6 | 아직 미착수 | E2E, 계약·보안·감사·멱등·장애 재처리·Runbook·Rollback 승인 | 미착수 |

## 3. 벤치마킹 모델 대비 구현 현황

비교 모델은 `doc/CRM 솔루션 개발 참조.md`의 선정 기준을 따른다. 상용 제품의 현재 라이선스·에디션별 실제 기능을 재검증한 비교가 아니며, 기능 설계 방향을 정하는 정성 벤치마크다. `●●●`는 해당 capability의 참고 범위가 넓음, `●●○`는 주요 기능 일부, `●○○`는 기본/부분 구현, `○○○`는 현재 CRM 구현 증거 없음이다.

| Capability | Salesforce Manufacturing Cloud | Dynamics 365 Sales | 세일즈포인트 CRM | 리캐치 | AX-CRM 현재 | 차이와 다음 우선순위 |
|---|---:|---:|---:|---:|---|---|
| 제조·장기 공급 파이프라인/Forecast | ●●● | ●●○ | ●●○ | ●○○ | ●○○ 단일 STANDARD 중심 | 멀티 파이프라인·물량 전망은 Phase 2/3 후속 |
| 계층형 Account·데이터 범위 | ●●○ | ●●● | ●●○ | ●○○ | ●●○ overlay·JWT 범위 | ERP/MDM 원본 소유권과 실 Keycloak 관통 검증 필요 |
| 견적·품목·단가·수주 경계 | ●●○ | ●●○ | ●●● | ●○○ | ●●○ Quote·FX·Sales Order Handoff | 표준단가·재고·여신은 ERP 계약 후 실 Adapter |
| 파트너·Lead Distribution | ●●● | ●●○ | ●●○ | ●●● | ●●○ PRM·배정·수락기한 | 파트너 목표·MDF·리베이트는 Phase 4 |
| 활동·Timeline·Customer 360 | ●●○ | ●●○ | ●●○ | ●●● | ●●○ Interaction·Timeline·Projection | 브라우저 UAT와 운영 대시보드 필요 |
| 한국형 승인·업무기록 | ●○○ | ●●○ | ●●● | ●○○ | ●●○ 상태·역할·감사 | 결재선·영업일보는 후속 범위 |
| AI·분석 보조 | ●●○ | ●●○ | ●○○ | ●○○ | ●○○ AI Mock | 근거·권한·유보를 포함한 평가가 선행 |
| 연계·운영 성숙도 | ●●● | ●●● | ●●○ | ●●○ | ●○○ Mock/Shadow | 실 Broker·ERP/QMS·운영 SLO·DR 필요 |

### 벤치마킹 결론

- Salesforce 계열에서 제조·파트너·장기 공급 모델의 구조적 참고점을 얻되, Experience Cloud 자체 도입은 하지 않고 AX-EP Portal·Keycloak 경계를 유지한다.
- Dynamics 계열에서 계층형 거래처·다국가/다통화·ERP 연계의 참고점을 채택했으며, CRM은 ERP 고객·가격·재고·수주 원장을 소유하지 않는다.
- 세일즈포인트에서 한국형 견적·승인·영업기록의 업무 관점을 참고하되, 결재선과 실적 원장은 승인된 ERP/Platform 계약 뒤에 확장한다.
- 리캐치에서 Lead routing·Timeline·현대적 UX를 참고하되, CRM Web은 AX-EP 공통 Portal UI 규칙을 따른다.

## 4. 버전 비교 기능

리포트 스냅샷은 `docs/reports/snapshots/*.json`에 보존하며, 다음 버전에서 지표와 capability의 추가·삭제·상태 변경을 자동 비교한다.

```powershell
python tools/compare_crm_report_versions.py `
  --from docs/reports/snapshots/crm-progress-v0.1.0.json `
  --to docs/reports/snapshots/crm-progress-v0.1.0.json `
  --out .codex-tmp-crm-version-diff.md
```

현재 v0.1.0은 최초 기준선이므로 이전 CRM 리포트와의 역사적 delta는 없다. 다음 리포트부터 새 snapshot을 추가하고 `--from`에는 직전 버전, `--to`에는 새 버전을 지정한다.

## 5. 완료까지의 우선순위

1. IMP/Platform: CRM Web PKCE client, `crm:*` 역할·scope, 공통 Event 계약 확인.
2. ERP/QMS: Sales Order Handoff, Quote 원장 검증, 완료/거절 회신, QMS Claim 상태 운영 계약 확정.
3. CRM: 멀티 파이프라인·영업일보·Phase 4 PRM KPI를 승인된 범위로 설계.
4. 통합: 실 Broker/Adapter 전환 전 Mock·Shadow 결과를 기준으로 재처리·DLQ·감사 증적을 고정.
5. Gate 6: 실 DB·Keycloak·외부 연계 E2E, 보안·멱등·장애 복구·Rollback·Pilot 승인.

## 6. 근거와 한계

- 근거 문서: `domains/core/task-plan.md`, `domains/core/checklist.md`, `domains/core/context-notes.md`, `domains/core/crm-prd-v2.md`, `domains/core/prm-integration-plan.md`, `doc/CRM 솔루션 개발 참조.md`.
- 자동 검증: 2026-12-14 실행한 `cargo test --manifest-path services/ax-crm/Cargo.toml` 38개 통과, OpenAPI 정적 확인, Learning Loop 통과.
- 상용 모델 비교는 동일 데이터·부하·가격·운영환경의 성능시험이 아니다.
- G4 미착수와 Governance Debt가 있으므로 운영 준비 완료나 제품 우위로 해석하지 않는다.

## 7. 버전 이력

| 버전 | 기준일 | 변경 내용 | 상태 |
|---|---|---|---|
| v0.1.0 | 2026-12-14 | 최초 진척·벤치마크·버전 비교 기준선 | Draft |

