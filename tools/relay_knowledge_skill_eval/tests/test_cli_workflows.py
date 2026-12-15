from __future__ import annotations

import json
import shutil
import subprocess
import sys
from pathlib import Path

import pytest
from typer.testing import CliRunner

from relay_knowledge_skill_eval import cli, deep_swe_runner, live_dashboard
from relay_knowledge_skill_eval.checkpoint import CheckpointStore
from relay_knowledge_skill_eval.deep_swe_reporting import write_deep_swe_report
from relay_knowledge_skill_eval.docker_runtime import DockerRuntime
from relay_knowledge_skill_eval.models import (
    Condition,
    EvalResult,
    RunOutcome,
    SweBenchItem,
)
from relay_knowledge_skill_eval.security import SecretRedactor


def run_cli(*args):
    result = CliRunner().invoke(cli.app, list(map(str, args)))
    assert result.exit_code == 0, (result.output, result.exception)
    return result.output


@pytest.fixture
def offline(tmp_path, monkeypatch):
    calls = []
    item = SweBenchItem(
        instance_id="offline",
        repo="org/repo",
        base_commit="abc",
        problem_statement="fix it",
    )

    def dataset(path):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(item.model_dump_json(), encoding="utf-8")
        return [item]

    def run(self, command, **_kwargs):
        calls.append(command)
        if "inspect" in command:
            return subprocess.CompletedProcess(command, 1, "", "")
        return subprocess.CompletedProcess(command, 0, "24.0", "")

    def evaluate(self, selection):
        checkpoint = self._checkpoint
        if not checkpoint.load_results():
            for instance in selection:
                for condition in Condition:
                    checkpoint.append(
                        EvalResult(
                            instance_id=instance.instance_id,
                            condition=condition,
                            outcome=RunOutcome.COMPLETED,
                        )
                    )
        return list(checkpoint.load_results().values())

    skill = tmp_path / "skill"
    skill.mkdir()
    monkeypatch.setenv("DEEPSEEK_API_KEY", "temporary-test-credential")
    monkeypatch.setattr(cli, "ensure_dataset", dataset)
    monkeypatch.setattr(cli, "prepare_skill", lambda **_: (skill, "a" * 64))
    monkeypatch.setattr(DockerRuntime, "run_command", run)
    monkeypatch.setattr(
        cli.SweBenchHarness, "ensure_instance_image", lambda *_: ("pinned", 0.5)
    )
    monkeypatch.setattr(cli.SkillEvaluator, "run", evaluate)
    return calls


def test_prepare_run_resume_and_offline_report(tmp_path, offline, monkeypatch):
    output = tmp_path / "output"
    common = ["--cache-dir", tmp_path / "cache", "--suite", "verified-full"]
    assert "Prepared 1" in run_cli("prepare", *common)
    args = ["run", *common, "--output-dir", output]
    assert "paired=1" in run_cli(*args)
    signature = CheckpointStore(output).load_meta().signature
    assert signature.runtime_image.endswith("skill-" + "a" * 64)
    assert signature.runtime_image in offline[-1]
    assert CliRunner().invoke(cli.app, list(map(str, args))).exit_code != 0
    assert "paired=1" in run_cli(*args, "--resume")
    assert "1 complete pairs" in run_cli("report", "--output-dir", output)
    assert len(CheckpointStore(output).load_results()) == 2

    monkeypatch.setattr(
        sys,
        "argv",
        [
            "live-dashboard",
            "--output-dir",
            str(output),
            "--expected-results",
            "2",
            "--site-url",
            "",
        ],
    )
    live_dashboard.main()
    report = json.loads((output / "report.json").read_text(encoding="utf-8"))
    assert report["metadata"]["completed_results"] == 2
    assert report["metadata"]["active_suite"] == "verified-full"
    assert "temporary-test-credential" not in json.dumps(report)
    monkeypatch.setattr(cli, "prepare_skill", lambda **_: (tmp_path, "b" * 64))
    failed = CliRunner().invoke(cli.app, [*map(str, args), "--resume"])
    assert isinstance(failed.exception, ValueError)
    assert "signature differs" in str(failed.exception)


def test_deep_swe_preserves_runtime_provenance_when_regenerating_report(
    tmp_path, offline, monkeypatch
):
    tasks = tmp_path / "tasks"
    output = tmp_path / "deep"
    monkeypatch.setattr(
        deep_swe_runner, "validate_deep_swe_tasks", lambda folder: folder
    )

    def run_deep(folder, destination, **inputs):
        assert folder == tasks
        return write_deep_swe_report(destination / "tasks", **inputs)

    monkeypatch.setattr(deep_swe_runner, "run_deep_swe", run_deep)
    paths = cli.resolve_paths(
        cache_dir=tmp_path / "cache", output_dir=tmp_path / "output"
    )
    monkeypatch.setattr(cli, "resolve_paths", lambda **_: paths)
    run_cli("deep-swe-run", "--tasks-dir", tasks, "--output-dir", output)
    assert "report.json" in run_cli("deep-swe-report", "--output-dir", output)
    report = json.loads((output / "report.json").read_text(encoding="utf-8"))
    assert report["metadata"]["runtime_image"] in offline[-1]
    destination = tmp_path / "combined"
    run_cli(
        "combined-dashboard",
        "--swe-report",
        tmp_path / "pending.json",
        "--deep-swe-report",
        output / "report.json",
        "--output-dir",
        destination,
    )
    assert (destination / "live.html").is_file()


@pytest.mark.parametrize("command", ["run", "deep-swe-run"])
def test_agent_run_requires_key_before_pulling_inputs(command, monkeypatch):
    monkeypatch.delenv("DEEPSEEK_API_KEY", raising=False)
    result = CliRunner().invoke(cli.app, [command], color=False)
    assert result.exit_code == 2
    assert "DEEPSEEK_API_KEY" in result.output


def test_runtime_tag_tracks_build_inputs_but_ignores_unrelated_files(
    tmp_path: Path, monkeypatch
):
    paths = cli.resolve_paths(cache_dir=tmp_path, output_dir=tmp_path)
    root = tmp_path / "copy"
    shutil.copytree(paths.tool_root / "docker", root / "docker")
    for name in ("pyproject.toml", "uv.lock"):
        shutil.copyfile(paths.tool_root / name, root / name)
    source = root / "src" / "relay_knowledge_skill_eval" / "cli.py"
    source.parent.mkdir(parents=True)
    source.write_bytes(Path(cli.__file__).read_bytes())
    monkeypatch.setattr(cli, "__file__", str(source))
    paths = paths.model_copy(update={"tool_root": root})

    def tag():
        return cli.make_runtime(
            paths, "1.0.0", skill_sha256="a" * 64, redactor=SecretRedactor(), api_key=""
        ).runtime_image

    original = tag()
    (root / ".env").write_text("private", encoding="utf-8")
    assert tag() == original
    for path in (source, root / "uv.lock", *sorted((root / "docker").iterdir())):
        previous = path.read_bytes()
        path.write_bytes(previous + b"\n# changed\n")
        assert tag() != original
        path.write_bytes(previous)
        assert tag() == original


def test_installed_cli_uses_selected_checkout_and_diagnoses_missing_metadata(
    tmp_path: Path, monkeypatch
):
    monkeypatch.setattr(cli, "__file__", str(tmp_path / "dist" / "package" / "cli.py"))
    project = Path(__file__).resolve().parents[1]
    monkeypatch.chdir(project / "tests")
    assert cli.resolve_paths(cache_dir=None, output_dir=None).tool_root == project
    monkeypatch.chdir(tmp_path)
    with pytest.raises(cli.typer.BadParameter, match="checkout"):
        cli.resolve_paths(cache_dir=None, output_dir=None)
    (tmp_path / "Cargo.toml").write_text("[package]\n", encoding="utf-8")
    with pytest.raises(RuntimeError, match=r"package\.version"):
        cli.repository_version(tmp_path)
    with pytest.raises(RuntimeError, match="repository commit"):
        cli.repository_commit(tmp_path)


def test_local_deep_swe_checkout_is_verified_before_dedicated_cache_repair(
    tmp_path: Path,
    monkeypatch,
) -> None:
    origin = tmp_path / "fixture"
    origin.mkdir()
    task = origin / "tasks" / "fixture-task"
    task.mkdir(parents=True)
    (task / "task.toml").write_text("[metadata]\n", encoding="utf-8")
    checkout = tmp_path / "cache"
    monkeypatch.setattr(deep_swe_runner, "EXPECTED_TASKS", 1)
    monkeypatch.setattr(deep_swe_runner, "DEEP_SWE_REPOSITORY", str(origin))

    def commit():
        subprocess.run(["git", "add", "tasks"], cwd=origin, check=True)
        subprocess.run(
            [
                "git",
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-m",
                "Add fixture",
            ],
            cwd=origin,
            check=True,
        )
        monkeypatch.setattr(
            deep_swe_runner, "DEEP_SWE_COMMIT", cli.repository_commit(origin)
        )

    subprocess.run(["git", "init"], cwd=origin, check=True)
    commit()
    tasks = deep_swe_runner.ensure_deep_swe_tasks(checkout)
    assert deep_swe_runner.validate_deep_swe_tasks(tasks) == tasks
    scratch = tasks / "scratch.txt"
    scratch.write_text("manual change", encoding="utf-8")
    with pytest.raises(RuntimeError, match="untracked"):
        deep_swe_runner.validate_deep_swe_tasks(tasks)
    assert scratch.exists()
    (task / "task.toml").write_text("[next]\n", encoding="utf-8")
    commit()
    with pytest.raises(RuntimeError, match="expected"):
        deep_swe_runner.validate_deep_swe_tasks(tasks)
    deep_swe_runner.ensure_deep_swe_tasks(checkout)
    assert not scratch.exists()
    assert cli.repository_commit(checkout) == cli.repository_commit(origin)
    assert deep_swe_runner.validate_deep_swe_tasks(tasks) == tasks
    monkeypatch.setattr(deep_swe_runner, "EXPECTED_TASKS", 2)
    with pytest.raises(RuntimeError, match="task count"):
        deep_swe_runner.ensure_deep_swe_tasks(tmp_path / "other")
    assert not (tmp_path / "other").exists()
    with pytest.raises(RuntimeError, match="expected 2"):
        deep_swe_runner.validate_deep_swe_tasks(tasks)
    with pytest.raises(RuntimeError, match="not a Git checkout"):
        deep_swe_runner.ensure_deep_swe_tasks(task)
    with pytest.raises(RuntimeError, match="does not exist"):
        deep_swe_runner.validate_deep_swe_tasks(tmp_path / "absent")
    with pytest.raises(RuntimeError, match="root"):
        deep_swe_runner.validate_deep_swe_tasks(checkout)
    with pytest.raises(RuntimeError, match="Git command failed"):
        deep_swe_runner._run_git(["rev-parse", "missing-ref"], cwd=checkout)


def test_failed_docker_invocations_are_redacted_and_cleanup_is_idempotent(
    tmp_path: Path, monkeypatch
):
    key = "fake-credential"
    runtime = DockerRuntime(
        tool_root=tmp_path,
        cache_dir=tmp_path,
        runtime_image="tag",
        api_key=key,
        redactor=SecretRedactor(key),
    )
    calls = []

    def failure(command, **kwargs):
        calls.append((command, kwargs))
        return subprocess.CompletedProcess(command, 1, "", key)

    monkeypatch.setattr(subprocess, "run", failure)
    with pytest.raises(RuntimeError, match="REDACTED"):
        runtime.check_ready()
    with pytest.raises(RuntimeError, match="REDACTED") as exc:
        runtime.exec("test", ["status"], environment=("EXAMPLE=1",), timeout=10)
    assert key not in str(exc.value)
    assert "EXAMPLE=1" in calls[-1][0]
    assert calls[-1][1]["timeout"] == 10
    runtime.runtime_container = "container"
    runtime.egress_proxy = "proxy"
    runtime.network_name = "network"
    runtime.close()
    assert [entry[0][-1] for entry in calls[-3:]] == ["proxy", "container", "network"]
    count = len(calls)
    runtime.close()
    assert len(calls) == count
