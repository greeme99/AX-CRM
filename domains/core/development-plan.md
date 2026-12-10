# AX-CRM 통합 개발 계획 (확정안, Round 1 결정 완료)

- 작성일: 2026-12-10
- 상태: 계획 확정. **Round 1(D1~D3) 2026-12-10 권장안 확정**, Phase 0 마무리(T1~T6) 착수
- 근거: `crm-prd-v2.md` (v2.1에 이 계획 반영), `rust-migration-plan.md`, AX-CRM 저장소 실제 코드(브랜치 `claude/project-thread-ef4waq`, 커밋 `898041b`)
- 적용 스킬: ① `dev-project-planning`(7단계 산출물 체계) ② `dev-plan-doc-creation`(결정 트리·확인 게이트) ③ `superpowers:writing-plans`(작업 단위·검증 명령)
- 용어: SRS(요구사항 명세서), PRD/FS(기능 명세서), IA(정보구조도), PKCE(브라우저용 OAuth 로그인 방식), CSP(브라우저 스크립트 출처 제한 헤더), RBAC(역할 기반 접근 제어), Projection(타 시스템 원본의 읽기 전용 사본), E2E(종단 간 실제 연동 검증)

---

## 1. 요약

| 항목 | 결론 |
|---|---|
| 지금 위치 | Phase 0(Rust 전환) 구현은 끝났고, **"실제 Keycloak 로그인·공유 DB 관통 검증·UI 점검·PR"만 남았다** |
| 다음 순서(권장) | Phase 0 마무리(T1~T6, 약 3~4일) → 산출물 문서 패키지(01~07) → Phase 1 → 2 → 3 → 4 |
| 결정 필요 | Round 1 세 건(D1 Phase 0 선완료, D2 견적 소유권, D3 Keycloak 속성). 답에 따라 Round 2(D4~D6) 질문이 정해진다 |
| 외부 승인 | Keycloak realm 시드·사용자 속성, 이벤트 레지스트리 등록은 IMP 담당 소관이라 일정이 묶인다 |

---

## 2. 현재 상태 (저장소에서 확인한 사실)

| 영역 | 상태 | 근거 |
|---|---|---|
| Rust API | 34 Operation 구현, `cargo build` 경고 0 | `services/ax-crm/src/*.rs` (약 1,800줄) |
| 단위 테스트 | 9건 통과. `sales.rs`·`service.rs`·`integration.rs`·`idempotency.rs`는 단위 테스트 0건 | `#[test]` 집계 |
| API E2E | 58건 통과. 단 **임시 JWKS + 일회성 PostgreSQL** 기준 | `tests/e2e/run.sh`, 전환 계획 9장 |
| 포털 UI | `crm.html`·`crm-app.js`·`crm-sso.js` 6대 메뉴, `data-ax-tools`, `html.ax-dark` 토큰 반영 | `portal/` |
| 미검증 | 실제 Keycloak PKCE 로그인, `crm:*` 역할 시드, 브라우저 런타임 STD-UI 점검 | 전환 계획 9장 |
| 남은 보안 위험 | `OIDC_AUDIENCE` 미설정 시 경고만(기동 허용), 포털 CSP 없음, 로그아웃 시 Keycloak 세션 미종료 | `main.rs:157`, `main.rs` ponytail 주석, `crm-sso.js:82` |
| PR | 원격 브랜치 푸시됨, PR 미생성. `doc/` 폴더 미추적 | `git status` |

---

## 3. 7단계 산출물 매핑 (dev-project-planning)

> 💡 비유: Phase는 "층", 7단계 산출물은 "층마다 필요한 도면"이다. 층을 올릴 때마다 도면을 새로 그리지 않고 **한 세트를 개정**한다.

| 단계 | 산출물 | 현재 | 계획 |
|---|---|---|---|
| 1 요구사항 | SRS | PRD v2 2~6장에 흩어져 있음 | `01.AX-CRM_SRS.md`로 분리, REQ ID 부여 |
| 2 기능 | PRD/FS | PRD v2 7~9장(Phase 단위) | `02.AX-CRM_PRD_FS.md`, FN·RULE ID와 예외·권한 |
| 3 정보구조 | IA | 6대 메뉴만 존재 | `03.AX-CRM_IA.md`, Phase 1 Account 360·Phase 2 칸반 추가 |
| 4 화면 | 와이어프레임 | 없음 | `04.AX-CRM_wireframe.md`, 신규 화면만 |
| 5 UI | 디자인 시안 | AX-EP 표준(`mother-portal.css`)으로 고정 | `05.AX-CRM_UI.md`는 STD-UI-00~09 준수표로 대체 (자체 디자인 없음) |
| 6 개발 | 소스·개발 계획 | Phase 0 구현 완료 | `06.AX-CRM_development-plan.md` = 이 문서 4·5장 |
| 7 테스트 | 테스트 결과 보고서 | E2E 58건(임시 환경) | `07.AX-CRM_test-plan.md`, 실행 전 항목은 `Not Run` 표기 |

- 저장 위치: 저장소 `docs/development/` + 색인 `00.AX-CRM_index.md`(REQ → FN → SCR/API → TC 추적표)
- 작성 시점: Round 1 결정 확정 **후** (dev-plan-doc-creation 확인 게이트). Phase 0 마무리와 병행 가능

---

## 4. 결정 트리 (dev-plan-doc-creation)

선행 결정이 끝난 질문만 한 라운드에 묻는다.

```text
Round 1 (지금)                      Round 2 (Round 1 답 이후)
D1 Phase 0 선완료? ───────────────▶ D6 Phase 0 E2E에 공유 Keycloak·DB 사용 승인 범위
D2 견적 버전 CRM 소유? ───────────▶ D4 환율 원천·기준 통화 (견적·전망 금액 저장 방식이 D2에 의존)
D3 거점·사업부 권한 = Keycloak 속성? ▶ D5 클레임 이름·다중 거점 표현(예: sales_org 배열) / 아니면 CRM 로컬 범위 테이블 설계
독립: Q5 파이프라인 4종 단계 정의 (영업 현업, 비차단)
```

### Round 1 질문과 결정 (2026-12-10 세 건 모두 권장안 채택)

| # | 질문 | 권장안 | 이유 | 다른 답일 때 계획 변화 |
|---|---|---|---|---|
| D1 | 현재 Rust 전환(화면·연동 검증)을 끝낸 뒤 1단계로 넘어갈지 | **예** | 남은 일이 3~4일이고, Phase 1 RBAC는 실제 Keycloak 토큰을 전제로 한다. 미검증 상태 위에 쌓으면 결함 원인이 섞인다 | 병행 시 T5(실 Keycloak E2E)가 Phase 1과 같은 외부 승인을 기다려 둘 다 지연 |
| D2 | 견적 버전 이력은 CRM이 갖고 승인본만 ERP로 넘길지 | **예** | 초안·버전 협상은 영업 업무이고, 기존 `erp-handoff.requested.v1`(QUOTATION) 계약을 그대로 쓸 수 있어 ERP 변경이 없다 | ERP 소유 시 Phase 3가 ERP 견적 API 신설에 묶이고 CRM은 조회 화면만 남는다 |
| D3 | 거점·사업부별 권한을 Keycloak 사용자 속성으로 관리하도록 IMP 담당에 요청할지 | **예** | AX-EP 전 모듈이 같은 토큰 클레임을 쓰게 되고, CRM은 행 필터만 구현하면 된다 | 아니면 CRM에 `user_data_scope` 테이블·관리 화면이 추가되고(약 +3일), 다른 모듈과 범위가 어긋날 수 있다 |

---

## 5. Phase 0 마무리 실행 계획 (writing-plans)

**Goal:** Rust CRM을 실제 Keycloak·공유 DB 위에서 검증하고 PR로 올린다.
**Architecture:** 기존 Axum 단일 서비스(API 4060, 포털 3003) 유지. 코드 변경은 보안 잔여 위험 3건과 테스트 보강에 한정한다.
**Tech Stack:** Rust(axum·sqlx·jsonwebtoken), 정적 HTML + `ax-common.js`, Keycloak, PostgreSQL
**Spec:** `rust-migration-plan.md` 7장, `crm-prd-v2.md` 7장 Phase 0

### Global Constraints
- AX-EP-STD-001 v1.4 공통규칙, OpenAPI 34 ops 응답 동등(소비자 변경 0)
- AX-CRM 밖 파일(Keycloak seed, `AX-EP_Loader.bat`, `start-all-servers.ps1`, 규칙집 9장)은 사용자 승인 후 수정
- 비밀값은 환경변수로만, 테스트 값은 로컬 전용 더미

### Review Focus (테스트가 아직 안 잡는 실패 유형)
1. `companyCode` 클레임이 없는 토큰 → 401/403(전사 조회로 새면 안 됨) → T2 단위 테스트
2. 같은 `Idempotency-Key`에 다른 본문 → 422(첫 응답 재사용 금지) → T2
3. Keycloak 키 교체(kid 변경) 직후 요청 → JWKS 재조회 후 성공 → T5 E2E
4. 역순 버전 이벤트 수신 → 최신 상태 유지 → T2(`integration.rs`)
5. 한글·이모지 입력과 최대 길이 경계 → 저장·조회 동일 → T5 E2E

| Task | 내용 | 파일 | 검증 (명령 → 통과 기준) |
|---|---|---|---|
| T1 | 운영 모드에서 `OIDC_AUDIENCE` 없으면 기동 거부 (`APP_ENV=production`일 때 `Cfg::validate() -> Result<(), String>`) | `src/main.rs` | `cargo test cfg_requires_audience_in_production` → PASS |
| T2 | 단위 테스트 보강: Review Focus 1·2·4 + 상태전이 정책 케이스 NestJS `crm.policy.spec` 전수 이식 | `src/auth.rs`, `src/idempotency.rs`, `src/integration.rs`, `src/policy.rs` | `cargo test` → 9건 → 이식 후 전부 PASS, 실패 0 |
| T3 | 포털 CSP 추가 (`default-src 'self'`; `connect-src`에 API·Keycloak 출처) 및 `AX_LOGOUT`에서 Keycloak `end_session` 호출 | `src/main.rs`, `portal/crm-sso.js` | `curl -I :3003/crm.html` → `Content-Security-Policy` 존재, 브라우저 콘솔 CSP 위반 0, 로그아웃 후 재로그인 시 비밀번호 요구 |
| T4 | STD-UI-00~09 브라우저 점검 (최근 5개 탭, AX-EP 가기, 다크 모드, 사용자 메뉴, 사이드바 토글, 알람 센터) | `portal/*` (결함 시) + 증적 `domains/core/ui-checklist-evidence.md` | 점검표 10/10, 화면 캡처 첨부 |
| T5 | 실 Keycloak PKCE + 공유 DB 관통 E2E: 로그인 → Lead→WON → ERP Handoff → Archive 200, Claim → QMS | `tests/e2e/run.sh`(환경변수만 교체) | `RESULT fail=0`, Archive 수신 로그, Review Focus 3·5 확인 |
| T6 | 정리·PR: `doc/` 커밋 여부 결정, 규칙집 9장 CRM 행 갱신 초안, PR(draft) 생성 | `docs`, PR 본문 | PR 링크, CI 통과 |

- T5는 IMP 담당의 `ax-crm-web` PKCE 클라이언트·`crm:*` 역할 시드가 선행 조건이다. **오늘 요청을 보내면** T1~T4와 기다리는 시간이 겹친다.
- 실행 방식 권장: **Native**(이 세션이 직접 구현 후 마지막에 전체 리뷰 1회). 작업 6개가 서로 인터페이스를 거의 공유하지 않고, 이미 보안 검토를 한 번 거친 코드다.

---

## 6. Phase 1~4 로드맵 (Round 1 권장안 기준)

| Phase | 핵심 | 착수 조건 | 완료 기준 | 추정 |
|---|---|---|---|---|
| 1 거래처 계층·데이터 범위 RBAC | `account_hierarchy` overlay, MDM partner Projection, `sales_org`·`business_unit` 행 필터, Account 360, i18n(ko·en) | Phase 0 PR 머지, D3·D5 확정, IMP 클레임 매퍼 반영 | 교차 거점 침투 테스트 누출 0, 계층 순환 거부 | 2주 |
| 2 멀티 파이프라인·영업활동 | `pipeline_definitions` 4종, `policy.rs` 일반화, 칸반, 영업일보 | Q5 초기값 합의(비차단) | 유형별 전이·필수 필드 테스트 100%, STANDARD 무손실 이관 | 2주 |
| 3 견적·물량 전망·다통화 | `quotes`·`quote_lines`(버전 불변), 다통화 6필드, `sales-forecast.submitted.v1` | D2·D4 확정, SCM 이벤트 IMP 등록 | 승인 후 수정 불가, 환산 정확도, SCM 계약 테스트 | 2~3주 |
| 4 실적 연동·경영 대시보드 | 출하·매출 Projection 확대, 기준 통화 대시보드 | ERP 채권 이벤트 협의(선택) | 대시보드 합계 = 원장 합계 | 1.5주 |

> 추정은 1인 + AI 페어 기준이며 외부 승인 대기 시간은 포함하지 않았다.

---

## 7. 다음 행동

1. ~~사용자: D1~D3 답변~~ 완료 (권장안 채택)
2. IMP 요청서 `imp-request-keycloak-crm.md` 초안 → 사용자가 IMP 담당에 전달 (T5·Phase 1 선행 조건)
3. T1~T4 진행 (외부 승인 불필요), T5는 IMP 반영 후
4. 사용자: Round 2(D4~D6) 답변
