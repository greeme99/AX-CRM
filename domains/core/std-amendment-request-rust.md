# AX-EP-STD-001 개정 요청서 — AX-CRM Rust 전환

| 항목 | 내용 |
|---|---|
| 요청 번호 | CRM-STD-REQ-001 |
| 요청일 | 2026-12-10 |
| 수신 | AX-IMP 규칙집 관리 담당 |
| 요청자 | AX-CRM (사용자 지시, 2026-12-10 "권장안대로 진행") |
| 대상 규칙 | STD-ARC-02, STD-ARC-10, 3장 플랫폼 레지스트리, 9장 준수 현황 |

## 1. 요청 내용

1. **STD-ARC-10 적용 대상에 AX-CRM 추가.** CRM 도메인 서비스를 NestJS + Prisma(STD-ARC-02) 대신 Rust(Axum·SQLx)로 구현하는 것을 허용한다. Rust 모듈은 STD-ARC-10의 OpenAPI 계약, CloudEvents, Keycloak JWT 검증 조건을 그대로 따른다.
2. **3장 레지스트리 AX-CRM 행 갱신.** 포트는 유지한다.

   | 모듈 | Web | API | Keycloak client | 비고 |
   |---|---|---|---|---|
   | AX-CRM | 3003 | 4060 | `ax-crm-web` | Rust · 정적 UI(`AX-CRM/portal/crm.html`)를 서비스가 3003에서 서빙 · 스키마 `crm` |

3. **9장 준수 현황 CRM 분리.** 현재 "PLM, WMS, CRM, QMS" 묶음 행에서 CRM을 분리하고, Rust 전환 후 실제 코드·런타임 검증 결과로 기록한다. 기존 `crm-web`은 메뉴 미동작·사용자 배지 중복·사이드바 토글 미구현 상태였으므로 "적용" 표기는 사실과 다르다.

## 2. 사유

- 사용자 지시. AX-CRM은 HRP·IMP·AMP와 같은 Rust 방식으로 개발한다.
- 기존 NestJS 구현과 동일한 OpenAPI 경로(`/api/v1/...` 34개 Operation)·포트(4060)·이벤트 타입을 유지하므로 ERP·QMS·Archive 연계 계약 변경은 없다.

## 3. 영향

| 대상 | 영향 |
|---|---|
| `AX-Platform/platform/apps/crm` (NestJS) | 은퇴. 4060 포트를 Rust 서비스가 대체 |
| `AX-Platform/platform/apps/crm-web` (Next.js) | 은퇴. 3003 포트를 Rust 정적 서빙이 대체 |
| `crm` DB 스키마 | 유지. Rust 마이그레이션은 기존 Prisma 테이블과 호환되는 `IF NOT EXISTS` DDL |
| `packages/event-schema/src/crm-events.ts` | 변경 없음 |
| 기동 스크립트(`AX-EP_Loader.bat`, `start-all-servers.ps1`) | CRM API·Web 실행 명령을 `cargo run --release` 1개로 교체 필요 (승인 후 반영) |

## 4. 회신 요청

IMP 담당이 규칙집 10장 개정 이력에 반영한 뒤 회신한다. 회신 전에는 AX-CRM 저장소 내부에서만 구현하고, 플랫폼 공용 파일은 수정하지 않는다.

## 5. 9장 CRM 행 초안 (T6, 2026-12-10)

T4 브라우저 점검(`ui-checklist-evidence.md`) 결과로 채운 초안이다. 묶음 행 "PLM, WMS, CRM, QMS"에서 CRM을 빼고 아래 행을 추가한다. 반영은 IMP 담당이 한다.

| 모듈 | 01 | 02 | 03 | 04 | 05 | 06 | 08 | 09 | 인증 |
|---|---|---|---|---|---|---|---|---|---|
| CRM (Rust) | 적용(`pushState`+`data-ax-current-menu`) | 적용 | 적용(`0.9rem`) | 적용(설정 전용) | 적용(집 SVG) | 적용(공통 사용자 메뉴) | 적용(공통 토글) | 적용(`AX_NOTIFICATIONS`, 로그인 후 확인은 T5) | SSO (`ax-crm-web`, PKCE) — Keycloak 클라이언트·역할 등록 대기 |

함께 알릴 점: 공용 `mother-portal.css`의 탭바 높이(48px), 활성색(`#1565c0`), 사이드바 머리글(`#192957`)이 STD-UI-00과 달라, 원본(AX-Platform)과 AMP·CRM·HRP·IMP 사본을 52px, `#1976d2`, `#1b2a57`로 고쳤다(2026-12-10). AX-CRM 외 저장소는 미커밋 상태다.
