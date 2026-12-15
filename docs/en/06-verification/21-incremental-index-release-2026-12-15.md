# 1.2.1 Incremental Index Release Verification 2026-12-15

[English](21-incremental-index-release-2026-12-15.md) | [中文](../../zh/06-verification/21-incremental-index-release-2026-12-15.md)

## Version and scope

This release includes product commit `2ebbd3f6`. Incremental tasks verify historical rows one page at a time, copy contiguous rows in storage order and cluster references by file. The CLI, default indexing strategy, published index format and service paths are unchanged. The [paired measurements](../05-benchmarks/17-incremental-index-reuse-2026-12-15.md) used workspace binaries before the version bump. They distinguish project results, generated repositories and the shuffled reference layout.

## Documentation and release inputs

The [installation guide](../01-user-guide/01-install-and-runtime.md), [upgrade and rollback contract](../03-architecture-specs/19-installation-release-and-upgrade.md), [English release page](../../../pages/en/releases/1.2.1.html) and [Chinese release page](../../../pages/zh/releases/1.2.1.html) cover active tasks before a downgrade. The documentation inventory contains 240 Markdown files, with 131 Chinese files, 108 English files and one shared index. Checks cover navigation, links, anchors, numbering, command fences, English translation and the 1,000-line limit.

The Cargo manifest, local lockfile package, CLI Skill metadata and workflow input all identify 1.2.1. A stable tag enables publication. Manual validation disables it. Run these checks from the repository root.

```bash
python3 tools/docs/check_docs.py --self-test-and-check
python3 -m unittest discover -s tools/release -p test_release_inputs.py
python3 tools/release/update_skill_metadata_version.py --self-test --check skills/relay-knowledge-cli/SKILL.md 1.2.1
python3 tools/release/check_linux_glibc_compat.py --self-test --verify-workflow .github/workflows/release.yml
GITHUB_EVENT_NAME=workflow_dispatch DRY_RUN_TAG=v1.2.1 python3 tools/release/check_release_inputs.py
cargo package --locked
cargo publish --dry-run --locked
```

## Upgrade and publication checks

After verifying its checksum and build attestation, we used the published Linux x64 binary for 1.2.0 to create project indexes with 2,093 files and 167,860 references in both single and partitioned storage. After process exit, we retained the database and all shards as a backup and used independent copies for the upgrade.

- The local 1.2.1 release build read both historical indexes directly. Each incremental task read and parsed 30 files and completed its checkpoint successfully. The new snapshot had 168,372 references, 167,595 calls and 314,673 full-text documents with matching owners. Digests of logical records and BM25 results matched the paired experiment.
- We compared six queries before and after upgrade, with both readers on the new snapshot, and after restoring the backup with 1.2.0. Definitions, references, callers, callees, symbols and hybrid retrieval returned 74 results in total per set. Contents and ordering matched in every pair. SQLite quick checks passed. All three existing degraded files remained visible.
- Linux version, status, service diagnostics, upgrade planning and the installation dry run passed. We did not install a service. Chromium checked both homepages and release pages at widths of 320, 390 and 1,366 pixels. Downloads and language links pointed to the expected targets and pages had no horizontal overflow.

Verify the Pages deployment from `main` before pushing the `v1.2.1` tag for that commit. After publication, check the GitHub release, six platform archives, CLI Skill, SHA-256 checksums, attestations, crates.io and both live Pages editions.
