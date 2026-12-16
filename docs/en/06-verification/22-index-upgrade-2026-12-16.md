# 1.2.2 Index Upgrade and Rollback Verification 2026-12-16

[English](22-index-upgrade-2026-12-16.md) | [中文](../../zh/06-verification/22-index-upgrade-2026-12-16.md)

## Scope

Product commit `bc8c8843669917f84d3ba8e3360b7a953cd3c2cc` changes how workers copy large fields, read full-text tables, build reference groups and checkpoint the write-ahead log for large incremental updates. The [benchmark report](../05-benchmarks/18-incremental-index-read-paths-2026-12-15.md) covers 200 commands before the version update and separate recovery experiments. Across 12 project pairs with the database pre-read, median incremental command time fell by 9.6%. Results varied on the small repository.

## Preflight

The test host ran Linux x86-64 and Rust 1.99.0. The Cargo manifest, local lockfile entry, CLI Skill metadata and workflow dry-run tag all identify 1.2.2. Manual validation disables publication. Pushing a matching stable tag enables it. Run these checks from the repository root, using the clean release commit for packaging and the publication dry run.

The initial all-target test command received a termination signal during compilation before tests started. The rerun used the release workflow’s single build job and disabled debug symbols while retaining all targets, features and assertions.

```bash
cargo fmt --all -- --check
cargo check --locked --all-targets --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 RUST_TEST_THREADS=4 \
  cargo test --locked --jobs 1 --all-targets --all-features
cargo build --release --locked --jobs 2
python3 tools/docs/check_docs.py --self-test-and-check
python3 -m unittest discover -s tools/release -p test_release_inputs.py
python3 tools/release/update_skill_metadata_version.py --self-test --check skills/relay-knowledge-cli/SKILL.md 1.2.2
python3 tools/release/check_linux_glibc_compat.py --self-test --verify-workflow .github/workflows/release.yml
GITHUB_EVENT_NAME=workflow_dispatch DRY_RUN_TAG=v1.2.2 python3 tools/release/check_release_inputs.py
GITHUB_EVENT_NAME=push GITHUB_REF_TYPE=tag GITHUB_REF_NAME=v1.2.2 python3 tools/release/check_release_inputs.py
CARGO_PROFILE_DEV_DEBUG=0 cargo package --locked
CARGO_PROFILE_DEV_DEBUG=0 cargo publish --dry-run --locked
```

## Upgrade and rollback

After checking the 1.2.1 Linux x64 archive against its checksum and build attestation, we created project baselines in single and partitioned SQLite stores. We registered only `src/relay_knowledge` and used the two commits in the performance report. The baseline contained 2,093 files and 167,860 references. After writers exited, we kept the main database and every shard together and used independent copies for the checks.

1. Read the original index with 1.2.2 and compare repository status, readiness and six query types with 1.2.1. Run `--reuse-historical` for the target commit and check the task, checkpoint, parse count and target scope.
2. Open the completed index with both versions and compare definitions, references, callers, callees, symbols and hybrid search. Check the database, logical table digests, full-text document owners and BM25 results.
3. Restore the original backup to a separate directory and check status and queries at the previous commit with 1.2.1.

**Finish tasks using new cursors with 1.2.2 before rolling back.** Version 1.2.1 can read completed indexes. Taking over an active task with a new cursor causes `checkpoint_invariant` and `dead_letter`. Check `task.state`, `checkpoint.state` and the target commit. See the [upgrade and rollback guide](../03-architecture-specs/19-installation-release-and-upgrade.md) for recovery steps.

## Local results

- The all-target run passed 4,858 unit tests, 180 integration tests and one benchmark. One Git subprocess fixture is marked ignored in the standalone list and runs through its parent test. The documentation self-test and checks on 244 Markdown files passed.
- Version 1.2.2 read both baselines directly. Each update succeeded on its first attempt with a `completed` checkpoint and read and parsed 30 files. Each target had 2,096 files, 168,372 references, 167,595 calls and 80,195 reference groups.
- Both target snapshots had 314,673 full-text documents. The digests of 25 tables and six BM25 queries matched the benchmark baseline. Separate checks confirmed that the original snapshots were unchanged. Across the old and new snapshots, all 628,463 document owners matched in each store. SQLite integrity, foreign key and FTS5 checks passed.
- When upgrading, opening the new snapshot with both versions and restoring the backup, each set of six query pairs returned 74 results per version with identical order and contents. The status was `fresh` and readiness still reported the same three degraded files.
- Version, status, service diagnostics, upgrade planning and installation dry runs passed. We did not install a system service. The Web build, runtime smoke test and Chromium integration test passed. At 320, 390 and 1,366 pixels, both language editions of the local home and release pages passed navigation, download link and page width checks.

## Checking packaged documentation

The separate `tools/self_iteration` package is outside the main crate. Checking the unpacked documentation exposed eight broken links across the two editions of appendices A.13, A.15 and A.16. The links now point to the commits that introduced them. The target file hashes match GitHub. Run the following check after `cargo package --locked`.

```bash
(cd target/package/relay-knowledge-1.2.2 && python3 tools/docs/check_docs.py --self-test-and-check)
```

## Publication order

Push the release commit to `main`, verify the [English](../../../pages/en/releases/1.2.2.html) and [Chinese](../../../pages/zh/releases/1.2.2.html) deployments, then push `v1.2.2` for that commit. After publication check the workflows, GitHub Release, checksums and attestations for six platform archives and the CLI Skill, installation from crates.io and ClawHub contents. Windows ARM64 is cross-compiled.
