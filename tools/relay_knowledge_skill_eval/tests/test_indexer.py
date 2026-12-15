from __future__ import annotations

import asyncio
import io
import json
import subprocess
from pathlib import Path
from types import SimpleNamespace

import pytest

from relay_knowledge_skill_eval.deep_swe_agent import PiDeepSweAgent
from relay_knowledge_skill_eval.indexer import (
    IndexPoll,
    RepositoryIndexer,
    _active_task,
    _has_indexed_scope,
)
from relay_knowledge_skill_eval.security import SecretRedactor


def test_real_status_shape_is_recognized_as_completed_index() -> None:
    status = {
        "status": {
            "last_indexed_scope_id": "git_snapshot:123",
            "last_indexed_commit": "abc",
            "tree_hash": "def",
            "state": "fresh",
            "indexed_file_count": 1837,
        },
        "checkpoint": {"state": "completed"},
    }
    assert _active_task(status) is None
    assert _has_indexed_scope(status) is True


def test_nested_active_task_is_found() -> None:
    task = {"task_id": "task-1", "state": "queued"}
    assert _active_task({"nested": {"active_task": task}}) == task


def test_retrying_index_task_waits_until_retry_window_before_worker(
    monkeypatch,
) -> None:
    wall_clock = [1.0]
    monotonic_clock = [0.0]
    sleeps: list[float] = []

    def sleep(delay: float) -> None:
        sleeps.append(delay)
        wall_clock[0] += delay
        monotonic_clock[0] += delay

    class Runtime:
        def __init__(self) -> None:
            self.status_calls = 0
            self.worker_calls = 0

        def exec(self, _container, command, **_kwargs):
            if "status" in command:
                self.status_calls += 1
                state = "retrying" if self.status_calls < 3 else "succeeded"
                task = {
                    "task_id": "task-1",
                    "state": state,
                    "next_retry_at_ms": 2000,
                }
                return subprocess.CompletedProcess(
                    command,
                    0,
                    json.dumps({"active_task": task}),
                    "",
                )
            if "index-worker" in command:
                self.worker_calls += 1
                return subprocess.CompletedProcess(command, 0, "{}", "")
            raise AssertionError(command)

    runtime = Runtime()
    monkeypatch.setattr(
        "relay_knowledge_skill_eval.indexer.time.time", lambda: wall_clock[0]
    )
    monkeypatch.setattr(
        "relay_knowledge_skill_eval.indexer.time.monotonic",
        lambda: monotonic_clock[0],
    )
    monkeypatch.setattr("relay_knowledge_skill_eval.indexer.time.sleep", sleep)
    indexer = RepositoryIndexer(
        runtime,  # type: ignore[arg-type]
        timeout_seconds=10,
        redactor=SecretRedactor(),
    )

    indexer._drain_task("container", 10.0, io.StringIO())

    assert sleeps == [1.0]
    assert runtime.worker_calls == 1


@pytest.mark.parametrize("deep_swe", [False, True])
@pytest.mark.parametrize("deadline", [205, 600, 900])
def test_running_leases_wait_for_deadline_without_spending_worker_claims(
    tmp_path: Path,
    monkeypatch,
    deep_swe: bool,
    deadline: int,
) -> None:
    now = [0.0]
    claims: list[float] = []

    def advance(seconds):
        assert 0 < seconds <= 2.0
        now[0] += seconds

    async def pause(seconds):
        advance(seconds)

    clock = SimpleNamespace(monotonic=lambda: now[0], sleep=advance)
    monkeypatch.setattr("relay_knowledge_skill_eval.indexer.time", clock)
    monkeypatch.setattr("relay_knowledge_skill_eval.deep_swe_agent.time", clock)
    monkeypatch.setattr(
        "relay_knowledge_skill_eval.deep_swe_agent.asyncio",
        SimpleNamespace(sleep=pause),
    )

    def reply(command, timeout):
        if "status" in command:
            assert timeout == deadline - now[0]
            state = "running" if now[0] < 256 else "succeeded" if claims else "queued"
            return json.dumps({"active_task": {"state": state, "task_id": "task-a"}})
        if "index-worker" in command:
            assert "task-a" in command
            claims.append(now[0])
        return "{}"

    class Runtime:
        def exec(self, _container, command, *, timeout, **_kw):
            return subprocess.CompletedProcess(command, 0, reply(command, timeout), "")

    class Environment:
        async def exec(self, command, *, timeout_sec, **_kw):
            return SimpleNamespace(
                return_code=0, stdout=reply(command, timeout_sec), stderr=""
            )

    def run():
        if deep_swe:
            agent = PiDeepSweAgent(
                logs_dir=tmp_path,
                model_name="deepseek/deepseek-v4-flash",
                condition="skill",
                index_timeout_seconds=deadline,
            )
            asyncio.run(agent.setup(Environment()))
            return agent.preindex_seconds
        indexer = RepositoryIndexer(
            Runtime(), timeout_seconds=deadline, redactor=SecretRedactor()
        )
        return indexer.prepare("container", tmp_path / "relay-index.jsonl")

    if deadline < 256:
        with pytest.raises(TimeoutError, match="pre-index timeout"):
            run()
        assert now[0] == deadline
        assert not claims
    else:
        assert run() == 256
        assert claims == [256]
        assert "succeeded" in (tmp_path / "relay-index.jsonl").read_text(
            encoding="utf-8"
        )


def test_final_status_is_observable_after_last_bounded_claim(monkeypatch) -> None:
    monkeypatch.setattr(
        "relay_knowledge_skill_eval.indexer.time",
        SimpleNamespace(monotonic=lambda: 0.0, time=lambda: 1.0),
    )
    poll = IndexPoll(10.0)
    for _ in range(100):
        action = poll.next_action('{"active_task":{"state":"pending"}}')
        assert "index-worker" in action.worker
    assert poll.next_action('{"active_task":{"state":"running"}}').wait_seconds == 2
    assert (
        poll.next_action(
            '{"active_task":{"state":"retrying","next_retry_at_ms":20000}}'
        ).wait_seconds
        == 10
    )
    assert poll.next_action('{"status":{"last_indexed_scope_id":"new"}}') is None
    with pytest.raises(RuntimeError, match="100 worker attempts"):
        poll.next_action('{"active_task":{"state":"queued"}}')
    with pytest.raises(TimeoutError):
        IndexPoll(0).next_action('{"active_task":{"state":"running"}}')


@pytest.mark.parametrize(
    ("status", "message"),
    [
        ("oops", "invalid JSON"),
        ("[]", "not an object"),
        ("{}", "without an indexed scope"),
        ('{"active_task":{"state":"failed"}}', "terminal state"),
        ('{"active_task":{"state":"other"}}', "Unsupported"),
    ],
)
def test_invalid_index_status_cannot_trigger_worker(status: str, message: str) -> None:
    poll = IndexPoll(float("inf"))
    with pytest.raises(RuntimeError, match=message):
        poll.next_action(status)
    assert poll.workers == 0
