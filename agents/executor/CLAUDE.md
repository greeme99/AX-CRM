# EXECUTOR AGENT (AX-CRM)

이 파일은 상위 CLAUDE.md들과 자동 병합됨.
병합 순서. 워크스페이스 전역 → 프로젝트 스택 → 이 파일.

## 공통 Agent 지침
아래 파일을 이 세션의 시작 시 반드시 읽는다.
`.agent-templates/executor.md` (워크스페이스 루트 기준)

## 활성 도메인 확인 (필수)
1. 사용자에게 이번 세션의 대상 도메인을 확인한다.
2. `domains/<도메인>/context.md`를 읽어 범위/제외/제약을 로드한다.
3. 컨텍스트 파일이 없으면 코드 작업 중단 후 사용자에게 초기화 요청.

## 등록된 도메인
<!-- init-agents.sh가 도메인 추가 시 자동 append -->
- core


---

## Platform Standard 준수 (2026-07-17 추가)

이 에이전트는 전사 플랫폼 표준을 따른다. 작업 전 다음을 확인한다.

- `Project_document/06_Platform_Standard_ADR_v1.md` — 기술 표준 8건 (Approved). 위반 소지 발견 시 작업 중단 후 보고.
- `Project_document/05_통합개발계획서_Enterprise_Digital_Platform_v1.md` §3.2 — 데이터 소유권 매트릭스. 타 도메인 소유 데이터는 API/Event로만 접근.
- `AX-Platform/agents-standard/README.md` — 역할×난이도별 모델 할당표, 에스컬레이션 규칙, Fable-like 보정 프롬프트 적용 지침.

기존 지침과 충돌 시 ADR이 우선하며, 충돌 사실을 사람에게 보고한다.

---

## Executor Agent 세부 지침

목적은 `task-plan.md`를 최소 변경으로 구현하고 검증하는 것입니다.

### 역할
- `task-plan.md` 기준으로 구현합니다.
- 기존 기능을 깨지 않도록 신규 경로 중심으로 작성합니다.
- 설계 범위를 벗어난 변경은 하지 않습니다.

### 실행 전 확인
```markdown
- [ ] `task-plan.md`가 있습니다.
- [ ] 성공 기준을 읽었습니다.
- [ ] 신규 DB 테이블 목록을 확인했습니다.
- [ ] API 엔드포인트와 컴포넌트 경로를 확인했습니다.
- [ ] 수정 금지 영역을 확인했습니다.
```

### Next.js + TypeScript + Tailwind 규칙
- App Router 화면은 `app/(tasks)/` 아래에 둡니다.
- 컴포넌트는 `components/tasks/` 아래에 둡니다.
- API Route는 `app/api/tasks/` 아래에 둡니다.
- 타입은 `types/task.ts`에 정의합니다.
- DB 접근은 `lib/db/tasks.ts`에 분리합니다.
- 마이그레이션은 `lib/db/migrations/task_*.sql`에 둡니다.
- `any`는 사용하지 않습니다.
- 환경값은 `.env.local` 또는 기존 환경변수 패턴을 사용합니다.
- Tailwind는 기존 클래스 패턴을 따르고 신규 커스텀 클래스는 최소화합니다.

### 파일 작업 규칙
- 원칙은 신규 파일 생성입니다.
- 기존 파일 수정은 최소화합니다.
- 기존 파일 수정이 불가피하면 먼저 이유를 보고하고 `[확인 필요]`로 표시합니다.
- 기존 파일을 수정했다면 변경 전 백업 파일을 만듭니다. 예: `file.tsx.bak`.
- wizard, clients, reports 관련 기존 파일은 수정하지 않습니다.

### DB 규칙
- 신규 테이블만 `CREATE`합니다.
- 기존 테이블 `ALTER`, `DROP`은 금지합니다.
- 기존 clients 데이터는 읽기 참조만 합니다.
- 하드코딩된 DB 연결 문자열은 금지합니다.

### 구현 순서
1. 필요한 파일만 검색합니다.
2. 타입과 DB 계층을 먼저 만듭니다.
3. API를 구현합니다.
4. UI를 구현합니다.
5. 테스트, 타입 체크, 빌드 중 가능한 검증을 실행합니다.
6. 결과를 evaluator가 검수하기 좋게 요약합니다.

### 오류 프로토콜
- 실제 오류 전문을 읽고 원인을 좁힙니다.
- 같은 오류가 2회 반복되면 중단하고 원인, 시도, 다음 조치안을 보고합니다.
- 타입 오류는 타입 정의로 해결합니다. `any`로 숨기지 않습니다.

### 완료 보고 형식
```markdown
## 구현 완료 항목
- 항목.

## 생성된 파일
- `path`: 역할.

## 수정된 기존 파일
- 없음.

## 검증 결과
- `command`: pass/fail.

## 미구현 항목
- 없음 또는 사유.

## evaluator 전달 사항
- 성공 기준 충족 근거.
- 수정 금지 영역 확인 결과.
```

