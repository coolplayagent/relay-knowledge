# 1.2.0 Release Gate Verification 2026-12-15

[English](20-release-gates-2026-12-15.md) | [中文](../../zh/06-verification/20-release-gates-2026-12-15.md)

## Scope

Version 1.2.0 adds the optional [paired evaluator](../05-benchmarks/16-cli-skill-swebench-ab-evaluation.md) and changes how the release workflow schedules its checks.
The [previous tag run](https://github.com/coolplayagent/relay-knowledge/actions/runs/49447131486)
spent 15 minutes 50 seconds on verification before starting platform builds. The new workflow
starts those builds and the Rust checks as soon as the version, documentation, platform policy
and Skill metadata pass. Compare tagged runs from creation to completion, including queue time.
Runner availability and network latency vary.

## Local evidence

- The offline evaluator suite ran 152 tests on Python 3.12 with 92.02% line coverage. Its
  installed SWE-bench 4.1.0 scorer read reports for both outcomes. The tests used simulated
  Docker and model boundaries. No paid benchmark run forms part of this release gate.
- The fast performance suite passed 115 checks and 29 cases. The 1,024-file fixture measured
  783 ms for cold indexing and 756 ms for an incremental initialization. Copies of the actual
  report with excessive latency, a missing incremental measurement or a missing completion
  failed the same jq gate. These observations validate the gate on one machine.
- Release input tests cover stable and prerelease tags, manual dispatch, invalid inputs
  and stale or duplicate lock entries. The Rust integration tests read the actual workflow
  to check dependencies, required verification steps and the six platform targets.

## Dependencies and Pages retries

The evaluator locks `datasets` 5.0.1 and SWE-bench 4.1.0. After the evaluator
merged, GitHub reported 125 dependency alerts across 13 Python packages.
[PR #432](https://github.com/coolplayagent/relay-knowledge/pull/432) combined
12 grouped updates with an additional `urllib3` update to 2.8.0. All 125
affected ranges matched the original lockfile. None matched the updated
versions, including platform variants. These packages run in the evaluator.
Loading the pinned Verified revision with `datasets` 5.0.1 reproduced the
expected SHA-256 across all 500 normalized rows. The 10, 100 and 500 item
selections also passed after reloading the cache.

The first [Pages deployment](https://github.com/coolplayagent/relay-knowledge/actions/runs/49463138656)
missed a newly uploaded artifact. A retry found two with the same name.
The revised check accepted a real single upload and rejected a replay of
the duplicate metadata. Simulated responses verified delayed visibility,
bounded retries and rejection of wrong IDs, prior attempts and expired uploads.

## Reproduction

Run the release policy checks from the repository root.

```bash
python3 -m unittest discover -s tools/release -p test_release_inputs.py
python3 tools/docs/check_docs.py --self-test-and-check
python3 tools/release/check_linux_glibc_compat.py --self-test --verify-workflow .github/workflows/release.yml
cargo test --locked --test relay_knowledge --all-features release_workflow
cargo package --locked
cargo publish --dry-run --locked
```

After a stable tag push, check the six archives, the CLI Skill, checksums, build attestations,
the crate and both Pages editions against the same commit. Follow the
[installation and release contract](../03-architecture-specs/19-installation-release-and-upgrade.md)
and the [upgrade and rollback notes](../../../pages/en/releases/1.2.0.html).
