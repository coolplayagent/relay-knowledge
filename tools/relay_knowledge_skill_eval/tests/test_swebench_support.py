from __future__ import annotations

import builtins
import io
import json
import subprocess
import sys
from pathlib import Path
from types import SimpleNamespace

import pytest

from relay_knowledge_skill_eval.models import SweBenchItem
from relay_knowledge_skill_eval.swebench_support import (
    PYTHON_BUILD_CONSTRAINT,
    PYTHON_BUILD_PIP,
    SWEBENCH_VERSION,
    SweBenchHarness,
    _constrain_python_build_dependencies,
    _diagnostics_from_report,
    _force_lf_text_writes,
    _image_spec,
    _open_text_utf8,
    _swebench_build_roots,
    install_windows_resource_stub,
)


class FakeDockerClient:
    def __init__(self) -> None:
        self.closed = False
        self.images = SimpleNamespace(get=lambda name: name)

    def close(self) -> None:
        self.closed = True


def _roots() -> SimpleNamespace:
    return SimpleNamespace(
        BASE_IMAGE_BUILD_DIR=Path("original/base"),
        ENV_IMAGE_BUILD_DIR=Path("original/env"),
        INSTANCE_IMAGE_BUILD_DIR=Path("original/instances"),
    )


def test_swebench_build_roots_are_private_and_restored(tmp_path: Path) -> None:
    constants = _roots()
    docker_build = _roots()
    with (
        pytest.raises(RuntimeError, match="interrupted"),
        _swebench_build_roots(constants, docker_build, tmp_path) as staging,
    ):
        for module in (constants, docker_build):
            assert staging / "base" == module.BASE_IMAGE_BUILD_DIR
            assert staging / "env" == module.ENV_IMAGE_BUILD_DIR
            assert staging / "instances" == module.INSTANCE_IMAGE_BUILD_DIR
        assert staging.parent == tmp_path
        raise RuntimeError("interrupted")
    assert not staging.exists()
    assert constants == docker_build == _roots()
    with _swebench_build_roots(constants, docker_build, tmp_path) as other:
        assert other != staging
    assert constants == docker_build == _roots()


def test_instance_build_pins_legacy_packaging_dependency() -> None:
    script = (
        "#!/bin/bash\n"
        "git clone https://example.test/repository /testbed\n"
        "git reset --hard 0123456789abcdef\n"
        "git remote remove origin\n"
        "conda activate testbed\n"
        'echo "a multiline value \\\n'
        'continues here"\n'
        "python -m pip install -e '.[test]'\n"
    )

    constrained = _constrain_python_build_dependencies(script)

    assert constrained.startswith("#!/bin/bash\n")
    assert PYTHON_BUILD_CONSTRAINT in constrained
    assert "PIP_BUILD_CONSTRAINT" in constrained
    assert "git config --global http.version HTTP/1.1" in constrained
    assert "for attempt in 1 2 3" in constrained
    assert "        cd /\n" in constrained
    assert (
        "relay_git_checkout https://example.test/repository /testbed 0123456789abcdef"
        in constrained
    )
    assert "relay_git_submodules /testbed\ngit remote remove origin" in constrained
    assert (
        f"python -m pip install --disable-pip-version-check {PYTHON_BUILD_PIP}"
        in constrained
    )
    assert "export PIP_USE_PEP517=0" in constrained
    assert 'echo "a multiline value \\\ncontinues here"' in constrained
    assert "\ngit clone https://example.test/repository /testbed" not in constrained
    assert constrained.endswith("python -m pip install -e '.[test]'\n")


def test_instance_build_without_shebang_keeps_transformed_commands() -> None:
    script = (
        "git clone https://example.test/repository /testbed\n"
        "git reset --hard 0123456789abcdef\n"
        "conda activate testbed\n"
    )

    constrained = _constrain_python_build_dependencies(script)

    assert constrained.startswith(
        "cat > /tmp/relay-swebench-build-constraints.txt <<'EOF'\n"
    )
    assert (
        "relay_git_checkout https://example.test/repository /testbed "
        "0123456789abcdef" in constrained
    )
    assert "\ngit clone https://example.test/repository /testbed" not in constrained
    assert PYTHON_BUILD_PIP in constrained
    assert "export PIP_USE_PEP517=0" in constrained


def test_windows_image_build_boundary_forces_lf_writes(monkeypatch) -> None:
    monkeypatch.setattr(
        "relay_knowledge_skill_eval.swebench_support.platform.system",
        lambda: "Windows",
    )

    with _force_lf_text_writes():
        assert builtins.open is _open_text_utf8
        assert Path.write_text.__name__ == "_write_text_unix"

    assert builtins.open is not _open_text_utf8


@pytest.fixture
def official_spec(monkeypatch):
    install_windows_resource_stub()
    from swebench.harness.test_spec import test_spec

    item = SweBenchItem(
        instance_id="case",
        repo="django/django",
        base_commit="abc",
        version="4.0",
        problem_statement="fix it",
    )

    def make_spec(data):
        return test_spec.TestSpec(
            instance_id=data["instance_id"],
            repo=data["repo"],
            version=data["version"],
            arch="x86_64",
            language="py",
            repo_script_list=[
                "git reset --hard " + data["base_commit"],
                "conda activate testbed",
            ],
            env_script_list=["echo prepare"],
            eval_script_list=[],
            docker_specs={},
            namespace=None,
            FAIL_TO_PASS=[],
            PASS_TO_PASS=[],
        )

    monkeypatch.setattr(test_spec, "make_test_spec", make_spec)
    return item


def test_instance_image_reuses_only_matching_setup_and_pinned_inputs(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, official_spec: SweBenchItem
) -> None:
    from swebench.harness import docker_build

    import docker

    client = FakeDockerClient()
    images = {"sweb.eval.x86_64.case:latest"}
    builds = []

    def build_env(**kwargs):
        spec = kwargs["dataset"][0]
        assert spec.base_image_key in spec.env_dockerfile
        assert spec.env_image_key in spec.instance_dockerfile
        assert ":latest" not in spec.env_image_key
        images.add(spec.env_image_key)

    def build(**kwargs):
        builds.append(kwargs)
        assert kwargs["build_dir"].is_relative_to(tmp_path / "cache" / "build-images")
        assert PYTHON_BUILD_CONSTRAINT in kwargs["setup_scripts"]["setup_repo.sh"]
        images.add(kwargs["image_name"])

    monkeypatch.setattr(docker, "from_env", lambda: client)
    monkeypatch.setattr(docker_build, "build_env_images", build_env)
    monkeypatch.setattr(docker_build, "build_image", build)
    harness = SweBenchHarness(
        SimpleNamespace(image_exists=images.__contains__),
        cache_dir=tmp_path / "cache",
        output_dir=tmp_path,
    )
    first, _ = harness.ensure_instance_image(official_spec)
    assert first.startswith("sweb.eval.x86_64.case:relay-")
    assert client.closed
    assert harness.ensure_instance_image(official_spec)[0] == first
    assert len(builds) == 1
    changed, _ = harness.ensure_instance_image(
        official_spec.model_copy(update={"base_commit": "def"})
    )
    assert changed != first
    monkeypatch.setattr(
        "relay_knowledge_skill_eval.swebench_support.PYTHON_BUILD_PIP", "pip==99"
    )
    assert harness.ensure_instance_image(official_spec)[0] != first
    assert len({build["build_dir"] for build in builds}) == 3


@pytest.mark.parametrize("resolved", [True, False])
def test_pinned_scorer_reads_real_offline_report(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    official_spec: SweBenchItem,
    resolved: bool,
) -> None:
    import swebench
    from swebench.harness import constants, run_evaluation

    import docker

    assert swebench.__version__ == SWEBENCH_VERSION
    client = FakeDockerClient()
    monkeypatch.setattr(docker, "from_env", lambda: client)
    for module in (constants, run_evaluation):
        monkeypatch.setattr(module, "RUN_EVALUATION_LOG_DIR", tmp_path)
    spec, _ = _image_spec(official_spec)
    harness = SweBenchHarness(None, cache_dir=tmp_path / "cache", output_dir=tmp_path)
    report = (
        tmp_path
        / "official-scorer"
        / "offline"
        / "pi-deepseek-v4-flash-baseline"
        / "case"
        / "report.json"
    )
    report.parent.mkdir(parents=True)
    report.write_text(
        json.dumps(
            {
                "case": {
                    "resolved": resolved,
                    "patch_exists": True,
                    "patch_successfully_applied": True,
                    "tests_status": {"PASS_TO_PASS": {"success": ["unit"]}},
                }
            }
        ),
        encoding="utf-8",
    )
    # Execute the installed run_instance through its cached-report path.
    diagnostics, _ = harness._score_direct(
        item=official_spec,
        condition="baseline",
        generated_patch="patch",
        instance_image=spec.instance_image_key,
        run_id="offline",
    )
    assert diagnostics.completed and diagnostics.resolved is resolved
    assert diagnostics.pass_to_pass.success == ("unit",)
    assert client.closed
    with pytest.raises(RuntimeError, match="image inputs changed"):
        harness._score_direct(
            item=official_spec,
            condition="baseline",
            generated_patch="patch",
            instance_image="different",
            run_id="offline",
        )


def test_scorer_worker_timeout_removes_known_container(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    cleanup_calls: list[tuple[list[str], bool, float]] = []

    def cleanup(command, *, check: bool, timeout: float):
        cleanup_calls.append((list(command), check, timeout))
        return subprocess.CompletedProcess(command, 0, "", "")

    runtime = SimpleNamespace(run_command=cleanup)
    harness = SweBenchHarness(
        runtime,
        cache_dir=tmp_path / "cache",
        output_dir=tmp_path,
        score_timeout_seconds=10,
    )
    monkeypatch.setattr(
        "relay_knowledge_skill_eval.swebench_support.uuid.uuid4",
        lambda: SimpleNamespace(hex="abc123def4567890"),
    )

    def timeout(*args, **kwargs):
        raise subprocess.TimeoutExpired(args[0], kwargs["timeout"])

    monkeypatch.setattr(
        "relay_knowledge_skill_eval.swebench_support.subprocess.run", timeout
    )
    item = SweBenchItem(
        instance_id="Astropy__Astropy-1",
        repo="astropy/astropy",
        base_commit="abc",
        problem_statement="fix it",
    )

    with pytest.raises(RuntimeError, match="scorer timed out"):
        harness._score_in_subprocess(
            item=item,
            instance_image="case-image",
            condition="baseline",
            generated_patch="patch",
        )

    run_id = "Astropy__Astropy-1-baseline-abc123def456"
    container = f"sweb.eval.astropy__astropy-1.{run_id}"
    assert cleanup_calls == [(["docker", "rm", "-f", container], False, 60)]
    log_path = (
        tmp_path
        / "official-scorer"
        / run_id
        / "pi-deepseek-v4-flash-baseline"
        / item.instance_id
        / "worker.log"
    )
    assert container in log_path.read_text(encoding="utf-8")


def test_official_report_diagnostics_preserve_test_buckets(tmp_path: Path) -> None:
    report = {
        "resolved": False,
        "patch_exists": True,
        "patch_successfully_applied": False,
        "tests_status": {
            "FAIL_TO_PASS": {"success": ["fixed"], "failure": ["still-broken"]},
            "PASS_TO_PASS": {"success": ["stable"], "failure": []},
        },
    }
    diagnostics = _diagnostics_from_report(
        report,
        completed=True,
        resolved=False,
        report_path=tmp_path / "report.json",
        test_output_path=tmp_path / "test.log",
    )
    assert diagnostics.resolution_status == "partial"
    assert diagnostics.patch_exists is True
    assert diagnostics.patch_applied is False
    assert diagnostics.fail_to_pass.success == ("fixed",)
    assert diagnostics.fail_to_pass.failure == ("still-broken",)


@pytest.mark.parametrize("failure_kind", ["infrastructure", "patch", "test-timeout"])
def test_incomplete_scorer_result_distinguishes_candidate_failures(
    tmp_path: Path, monkeypatch, failure_kind: str
) -> None:
    constants = SimpleNamespace(
        RUN_EVALUATION_LOG_DIR=tmp_path,
        KEY_INSTANCE_ID="instance_id",
        KEY_MODEL="model_name_or_path",
        KEY_PREDICTION="model_patch",
        LOG_TEST_OUTPUT="test_output.txt",
        LOG_INSTANCE="run_instance.log",
        APPLY_PATCH_FAIL=">>>>> Patch Apply Failed",
    )
    monkeypatch.setattr(
        "relay_knowledge_skill_eval.swebench_support._image_spec",
        lambda _: (SimpleNamespace(instance_image_key="case-image"), "setup"),
    )
    client = FakeDockerClient()
    modules = {
        "swebench.harness.constants": constants,
        "swebench.harness.run_evaluation": SimpleNamespace(
            RUN_EVALUATION_LOG_DIR=tmp_path,
            run_instance=lambda **_: {},
        ),
        "docker": SimpleNamespace(from_env=lambda: client),
    }
    monkeypatch.setattr(
        "relay_knowledge_skill_eval.swebench_support.import_module",
        lambda name: modules[name],
    )
    monkeypatch.setattr(
        "relay_knowledge_skill_eval.swebench_support.uuid.uuid4",
        lambda: SimpleNamespace(hex="abc123def4567890"),
    )
    harness = SweBenchHarness(None, cache_dir=tmp_path / "cache", output_dir=tmp_path)

    def incomplete(_callable=None, **kwargs):
        _ = _callable
        artifact = (
            tmp_path
            / "official-scorer"
            / kwargs["run_id"]
            / "pi-deepseek-v4-flash-baseline"
            / "case"
        )
        artifact.mkdir(parents=True)
        marker = {
            "patch": constants.APPLY_PATCH_FAIL,
            "test-timeout": "Test timed out after 900 seconds.",
            "infrastructure": "Docker failed",
        }[failure_kind]
        (artifact / constants.LOG_INSTANCE).write_text(marker, encoding="utf-8")
        if failure_kind == "test-timeout":
            (artifact / constants.LOG_TEST_OUTPUT).write_text(
                "Timeout error: 900 seconds exceeded.", encoding="utf-8"
            )
        return {"completed": False, "resolved": False}

    monkeypatch.setattr(harness, "_run_instance", incomplete)
    item = SweBenchItem(
        instance_id="case",
        repo="org/repo",
        base_commit="abc",
        problem_statement="fix it",
    )

    if failure_kind != "infrastructure":
        diagnostics, _ = harness._score_direct(
            item=item,
            instance_image="case-image",
            condition="baseline",
            generated_patch="bad patch",
        )
        assert diagnostics.completed is False
        assert diagnostics.patch_exists is True
        assert diagnostics.patch_applied is (failure_kind == "test-timeout")
    else:
        with pytest.raises(RuntimeError, match="scorer did not complete"):
            harness._score_direct(
                item=item,
                instance_image="case-image",
                condition="baseline",
                generated_patch="patch",
            )
    assert client.closed is True


@pytest.mark.parametrize("result_kind", ["ok", "failure", "invalid"])
def test_isolated_score_worker_transports_pinned_image_and_drops_credentials(
    tmp_path: Path,
    monkeypatch,
    result_kind: str,
):
    from relay_knowledge_skill_eval import score_worker
    from relay_knowledge_skill_eval.models import SweBenchDiagnostics

    monkeypatch.setattr(
        "relay_knowledge_skill_eval.swebench_support.platform",
        SimpleNamespace(system=lambda: "Windows"),
    )
    monkeypatch.setenv("DEEPSEEK_API_KEY", "test-key")
    monkeypatch.delenv("RELAY_SKILL_EVAL_SCORE_WORKER", raising=False)
    item = SweBenchItem(
        instance_id="case",
        repo="org/repo",
        base_commit="abc",
        problem_statement="fix it",
    )

    def score(self, **kwargs):
        assert kwargs["item"] == item
        assert kwargs["instance_image"] == "image:relay-pinned"
        assert kwargs["run_id"].startswith("case-baseline-")
        assert kwargs["generated_patch"] == "patch"
        return SweBenchDiagnostics(completed=True, resolved=True), 0.2

    def worker(command, **kwargs):
        assert "DEEPSEEK_API_KEY" not in kwargs["env"]
        assert kwargs["env"]["RELAY_SKILL_EVAL_SCORE_WORKER"] == "1"
        assert kwargs["timeout"] == 1020
        monkeypatch.setattr(sys, "stdin", io.StringIO(kwargs["input"]))
        if result_kind == "failure":
            return subprocess.CompletedProcess(command, 1, "", "worker failure")
        score_worker.main()
        if result_kind == "invalid":
            Path(json.loads(kwargs["input"])["result_path"]).write_text(
                "[]", encoding="utf-8"
            )
        return subprocess.CompletedProcess(command, 0, "", "")

    monkeypatch.setattr(SweBenchHarness, "_score_direct", score)
    monkeypatch.setattr(subprocess, "run", worker)
    harness = SweBenchHarness(None, cache_dir=tmp_path / "cache", output_dir=tmp_path)
    arguments = dict(
        item=item,
        instance_image="image:relay-pinned",
        condition="baseline",
        generated_patch="patch",
    )
    if result_kind != "ok":
        with pytest.raises(RuntimeError, match=r"worker failure|invalid JSON"):
            harness.score(**arguments)
    else:
        diagnostics, _ = harness.score(**arguments)
        assert diagnostics.completed and diagnostics.resolved
