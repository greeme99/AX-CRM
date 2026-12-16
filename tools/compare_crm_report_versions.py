#!/usr/bin/env python3
"""CRM 진척 스냅샷 두 버전의 지표와 capability 차이를 Markdown으로 출력한다."""

from __future__ import annotations

import argparse
import json
from pathlib import Path
from typing import Any


def load(path: Path) -> dict[str, Any]:
    with path.open(encoding="utf-8") as stream:
        value = json.load(stream)
    if not isinstance(value, dict):
        raise ValueError(f"snapshot must be an object: {path}")
    for key in ("report_version", "metrics", "capabilities"):
        if key not in value:
            raise ValueError(f"snapshot is missing {key}: {path}")
    return value


def capability_map(snapshot: dict[str, Any]) -> dict[str, dict[str, Any]]:
    result: dict[str, dict[str, Any]] = {}
    for item in snapshot["capabilities"]:
        if not isinstance(item, dict) or not isinstance(item.get("id"), str):
            raise ValueError("each capability must have a string id")
        result[item["id"]] = item
    return result


def compare(before: dict[str, Any], after: dict[str, Any]) -> str:
    before_capabilities = capability_map(before)
    after_capabilities = capability_map(after)
    lines = [
        f"# CRM 버전 비교: {before['report_version']} → {after['report_version']}",
        "",
        f"- 기준일: {before.get('as_of', '-')} → {after.get('as_of', '-')}",
        f"- 커밋: `{before.get('commit', '-')}` → `{after.get('commit', '-')}`",
        "",
        "## 지표 변경",
        "",
        "| 지표 | 이전 | 이후 | 변화 |",
        "|---|---:|---:|---:|",
    ]
    keys = sorted(set(before["metrics"]) | set(after["metrics"]))
    for key in keys:
        old = before["metrics"].get(key, "-")
        new = after["metrics"].get(key, "-")
        if isinstance(old, (int, float)) and isinstance(new, (int, float)):
            change = f"{new - old:+g}"
        else:
            change = "changed" if old != new else "-"
        lines.append(f"| `{key}` | {old} | {new} | {change} |")

    lines.extend(["", "## Capability 변경", "", "| capability | 이전 | 이후 | 판정 |", "|---|---|---|---|"])
    for key in sorted(set(before_capabilities) | set(after_capabilities)):
        old = before_capabilities.get(key, {})
        new = after_capabilities.get(key, {})
        old_status = old.get("status", "added") if old else "added"
        new_status = new.get("status", "removed") if new else "removed"
        verdict = "-" if old_status == new_status else "changed"
        name = new.get("name") or old.get("name") or key
        lines.append(f"| {name} (`{key}`) | {old_status} | {new_status} | {verdict} |")
    return "\n".join(lines) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description="Compare AX-CRM progress snapshots")
    parser.add_argument("--from", dest="before", required=True, type=Path)
    parser.add_argument("--to", dest="after", required=True, type=Path)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    result = compare(load(args.before), load(args.after))
    if args.out:
        args.out.write_text(result, encoding="utf-8")
    else:
        print(result, end="")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

