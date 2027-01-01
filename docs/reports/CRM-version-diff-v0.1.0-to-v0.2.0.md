# CRM 버전 비교: v0.1.0 → v0.2.0

- 기준일: 2026-12-14 → 2027-01-01
- 커밋: `3f06be5` → `pending`

## 지표 변경

| 지표 | 이전 | 이후 | 변화 |
|---|---:|---:|---:|
| `e2e_tests_passed` | - | 205 | changed |
| `gates` | {'G0': 'complete', 'G1': 'complete', 'G2': 'implemented', 'G3': 'mock-shadow', 'G4': 'not-started'} | {'G0': 'complete', 'G1': 'complete', 'G2': 'implemented', 'G3': 'mock-shadow', 'G4': 'not-started'} | - |
| `openapi_operations` | 63 | 78 | +15 |
| `openapi_paths` | 50 | 63 | +13 |
| `openapi_schemas` | 70 | 70 | +0 |
| `rust_tests_passed` | 38 | 43 | +5 |
| `web_workbench` | implemented | implemented | - |

## Capability 변경

| capability | 이전 | 이후 | 판정 |
|---|---|---|---|
| Account 360·계층 트리·Timeline (`account-360`) | implemented | implemented | - |
| Human-in-the-loop AI Insight (`ai-insight`) | mock | mock | - |
| 한국형 영업일보 (세일즈포인트) (`daily-report`) | added | implemented | changed |
| ERP Sales Order Handoff·Projection (`erp-handoff`) | mock-shadow | mock-shadow | - |
| Gate 6·운영 DB Migration·Pilot (`go-live`) | not-started | not-started | - |
| 포털 다국어(KO/EN)·반응형·Forecast 바 (`i18n-ux`) | added | implemented | changed |
| Lead·Opportunity·멀티 파이프라인·칸반 (`lead-opportunity`) | implemented | implemented | - |
| 리드 자동 배정 규칙 (리캐치) (`lead-routing`) | added | implemented | changed |
| 다통화·환율 고정 (Opp/Quote/MDF) (`multicurrency`) | implemented | implemented | - |
| 파트너 MDF 신청·승인·집행 증적 (`partner-mdf`) | added | implemented | changed |
| PRM Deal·Lead Distribution·Quote·인쇄 (`prm`) | implemented | implemented | - |
| 실 Broker·ERP/QMS Adapter·Pilot (`real-adapter`) | not-started | not-started | - |
| Service Request·SLA·Customer Claim (`service-claim`) | implemented | implemented | - |
