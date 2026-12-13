# AX-CRM 개발 진척 리포트

- 최신 버전: [v0.1.0 · 개발 진척 및 벤치마킹 현황](CRM-development-progress-v0.1.0.md)
- HTML 아티팩트: [v0.1.0 · 외부 브라우저용 대시보드](CRM-development-progress-v0.1.0.html)
- 기준 스냅샷: [crm-progress-v0.1.0.json](snapshots/crm-progress-v0.1.0.json)
- 변경 이력: [CHANGELOG.md](CHANGELOG.md)

## 버전 비교

두 JSON 스냅샷의 지표와 capability 상태 차이를 Markdown으로 생성한다.

```powershell
python tools/compare_crm_report_versions.py `
  --from docs/reports/snapshots/crm-progress-v0.1.0.json `
  --to docs/reports/snapshots/crm-progress-v0.1.0.json
```

스냅샷 규칙은 `report_version`, `as_of`, `commit`, `metrics`, `capabilities`를 유지한다. 과거 버전은 수정하지 않고 새 스냅샷과 새 리포트를 추가한다.

