from __future__ import annotations

import json
from pathlib import Path

import pytest

from relay_knowledge_skill_eval import combined_dashboard
from relay_knowledge_skill_eval.combined_dashboard import (
    _completed,
    _condition_row,
    write_combined_dashboard,
)


def test_combined_dashboard_has_switchable_benchmark_tables(tmp_path: Path) -> None:
    report = {
        "metadata": {"expected_results": 2, "completed_results": 0},
        "conditions": {"baseline": {"count": 1}, "skill": {"count": 1}},
        "paired": {"count": 0, "metrics": {}},
        "results": [],
    }
    swe = tmp_path / "swe.json"
    deep = tmp_path / "deep.json"
    swe.write_text(json.dumps(report), encoding="utf-8")
    deep.write_text(json.dumps(report), encoding="utf-8")

    target = write_combined_dashboard(
        swe_report_path=swe,
        deep_swe_report_path=deep,
        output_dir=tmp_path / "site",
    )
    rendered = target.read_text(encoding="utf-8")

    assert _completed(report) == 0
    assert 'data-target="result-swe"' in rendered
    assert 'data-target="result-deep"' in rendered
    assert rendered.count("<li>") == 3
    assert "text-overflow:ellipsis" not in rendered
    assert "max-height:150px" in rendered


def test_dashboard_counts_every_accepted_repository_query_kind() -> None:
    rendered = _condition_row(
        "Skill 组",
        {
            "count": 1,
            "resolved": 1,
            "pass_rate": 1.0,
            "tools": {
                "relay_commands": {
                    "repo query": 1,
                    "repo context": 2,
                    "repo software": 3,
                    "repo feature-flags": 4,
                    "repo impact": 5,
                    "repo status": 99,
                }
            },
        },
    )

    assert '知识库查询</span><span class="metric-value">15</span>' in rendered


def test_dashboard_watcher_recovers_partial_reports_and_escapes_task_names(
    tmp_path, monkeypatch
):
    swe = tmp_path / "swe.json"
    deep = tmp_path / "deep.json"
    swe.write_text("{", encoding="utf-8")
    target = tmp_path / "site" / "live.html"
    snapshots = []

    def pause(delay):
        assert delay == 15
        snapshots.append(target.read_text(encoding="utf-8"))
        if len(snapshots) == 2:
            deep.write_text(
                json.dumps(
                    {
                        "metadata": {},
                        "results": [
                            {
                                "instance_id": "<task>",
                                "condition": "baseline",
                                "swebench": {"resolved": False},
                            },
                            {
                                "instance_id": "<task>",
                                "condition": "skill",
                                "resolved": True,
                                "tokens": {"total": 1001},
                            },
                            {"instance_id": "partial", "condition": "skill"},
                            {"condition": "other"},
                        ],
                    }
                ),
                encoding="utf-8",
            )
        if len(snapshots) == 3:
            raise StopIteration

    monkeypatch.setattr(combined_dashboard.time, "sleep", pause)
    with pytest.raises(StopIteration):
        combined_dashboard.watch_combined_dashboard(
            swe_report_path=swe,
            deep_swe_report_path=deep,
            output_dir=target.parent,
        )
    assert snapshots[0] == snapshots[1]
    assert "&lt;task&gt;" in snapshots[-1]
    assert "<task>" not in snapshots[-1]
    assert "✓ 通过" in snapshots[-1] and "未通过" in snapshots[-1]
    assert "<code>partial</code>" not in snapshots[-1]
