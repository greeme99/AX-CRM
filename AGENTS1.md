<!-- hermes-growing-agent:start version=1.1.0 -->
## Hermes Growing Agent

- 세션 시작 시 `memory/MEMORY.md`, `memory/USER.md`, `.Codex/memory/MEMORY.md`와 pending 초안을 읽는다.
- 비단순 작업에는 `project-workflow`를 적용한다. 종료 시 plugin의 `grow` 절차로 저장 가치를 점검한다.
- 사실은 memory, 재사용 절차는 skill로 분류하며 같은 내용을 중복 저장하지 않는다.
- 학습 후보는 pending에만 두고 사용자 승인 후 `Resolve-LearningDraft.ps1`로 반영한다.
- 사용한 프로젝트 skill은 `Record-SkillUsage.ps1`로 기록하고 주 1회 plugin의 `curator` 절차를 실행한다.
- 시크릿, 개인정보, 원시 로그, 미검증 추측을 memory/skill에 저장하지 않는다.
- 구현 전 요구사항과 기존 코드를 먼저 확인하고, YAGNI를 적용해 `reuse → standard library → framework native → installed dependency → one-liner → 최소 신규 코드` 순으로 해결한다.
- 단, 입력 검증·오류 처리·데이터 안전·보안·접근성·사용자의 명시 요구는 코드 절감을 이유로 생략하지 않는다. 비단순 로직은 최소 1개의 실행 가능한 검증으로 고정한다.
- 구현 전에는 `ponytail`, 완료 후에는 `ponytail-review` 스킬로 과잉 구현과 불필요한 추상화를 점검한다.
- 자세한 운영법은 `GROWING-AGENT.md`를 따른다.
<!-- hermes-growing-agent:end -->
