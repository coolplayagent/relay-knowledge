# 1.1.23 Release Documentation Verification 2026-12-15

[English](19-release-documentation-2026-12-15.md) | [中文](../../zh/06-verification/19-release-documentation-2026-12-15.md)

## Scope

This audit covers the 1.1.23 release candidate following product commit `fca00090`, including code indexing, query evidence, the CLI skill and the upgrade path. The performance figures come from [the paired A.15 trials](../05-benchmarks/15-code-index-build-performance-2026-12-14.md). Those trials used workspace binaries before and after optimization. Their results cannot predict differences between all devices or between two published packages.

## Local documentation checks

The commands below ran from the repository root on Linux x86-64. Both the documentation self-test and the scan passed. The inventory contains 232 Markdown files under `docs/`, including 127 under `zh/`, 104 under `en/` and one shared index. The checker covered local links, anchors, indexes, numbering, fenced commands and the 1,000-line limit. Historical English translation gaps retain their original record numbers. Skill metadata matches Cargo. The snapshot and evidence guide is required in the source and in the packaged skill.

```bash
python3 tools/docs/check_docs.py --self-test-and-check
python3 tools/release/update_skill_metadata_version.py --self-test --check skills/relay-knowledge-cli/SKILL.md 1.1.23
git diff --check
```

## Installation and Pages

The [installation entry point](../01-user-guide/01-install-and-runtime.md), [release and upgrade contract](../03-architecture-specs/19-installation-release-and-upgrade.md) and [English release page](../../../pages/en/releases/1.1.23.html) describe the same upgrade path. Opening older stores adds the nullable `okf_projection_v1` column. An `invalid_scope` result for an older fact version requires rebuilding within the authorized scope. An exact rollback restores the previous binary and a consistent backup together.

Playwright on Ubuntu 26.04 used its Ubuntu 24.04 compatibility build of Chromium to load both local homepages and both release pages. At widths of 320, 390 and 1,366 pixels no page overflowed horizontally. Checks covered language navigation, download and checksum targets, versions and paths to repository files. The hosted browser job installs its dependencies directly on Ubuntu 24.04.

## Upgrade and rollback checks

The published 1.1.22 binary built isolated single-database and partitioned indexes over a Rust file and a Markdown document linking to that file. After the process exited, the test backed up the entire data directory. For each topology, the candidate initially returned `invalid_scope` when asked to verify `src/lib.rs` at the same commit. Rebuilding produced a `completed` checkpoint, `complete` content integrity and a positive readiness result. A repeat index reused both files with zero changed paths. A query for `Cache::new` returned its definition and owning type at the requested commit.

After restoring the backup and opening it with 1.1.22, SQLite quick checks passed. Status and definition results matched their pre-upgrade values after excluding per-request identifiers and feedback metadata.

## Toolchains

Clippy in Rust 1.100.1 flags redundant branches that return boolean literals early. Index refresh still matches the default scope or a scope affected by the mutation. C/C++ declaration recovery still requires every token preceding the type to satisfy the existing rules. Both predicates now return the condition directly and the gate retains `-D warnings`.

Cross-platform builds, live Pages, crates.io, checksums and attestations require separate verification during publication.
