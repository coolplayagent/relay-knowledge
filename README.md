[English](README.md) | [中文](README.zh-CN.md)

# relay-knowledge

`relay-knowledge` is a local-first knowledge substrate for graph-backed
retrieval. It stores evidence, graph facts, code-repository structure, derived
indexes, freshness state, diagnostics, audit records, and agent-facing context
packs. It is not a general agent runtime or a final-answer generator.

## Quick Start

The default local profile needs no external service: platform defaults select
the runtime directories, SQLite stores local state, and deterministic local
semantic/vector read models are enabled.

New Windows installations default to
`D:\relay-knowledge\users\<user-sid>\data\relay-knowledge.sqlite`, using the Windows
account SID and a protected directory ACL. Profile relocation retains the same
store. Services pinned to this SID path revalidate directory and existing SQLite
payload ACLs on startup, including descendant links and recovery files. Existing
LocalAppData data directories remain selected automatically during upgrades. An administrator must first provision the shared D: ancestors and each account SID directory; ordinary accounts then use their existing private store. Windows services reject linked legacy/custom data paths and recovery files at preflight and startup.
Set `RELAY_KNOWLEDGE_DATA_DIR` to an absolute directory to select the main
database and repository shards together. This overrides `RELAY_KNOWLEDGE_HOME`
and platform defaults; Linux and macOS retain their platform data directories.

```powershell
$env:RELAY_KNOWLEDGE_DATA_DIR = 'E:\KnowledgeData'
relay-knowledge status --format json
```

The directory must be writable. Existing databases are not moved automatically;
see [storage configuration and migration](docs/en/01-user-guide/01-install-and-runtime.md#14-zero-config-defaults).

```bash
cargo build
target/debug/relay-knowledge status
target/debug/relay-knowledge ingest --source docs \
  --content "Rust async services isolate blocking SQLite work" \
  --entity Rust
target/debug/relay-knowledge query SQLite --source docs \
  --freshness wait-until-fresh
```

Use JSON for scripts and agent integrations:

```bash
target/debug/relay-knowledge status --format json
target/debug/relay-knowledge health --format json
target/debug/relay-knowledge help --format json
```

Proxies accept `host:port`; invalid values produce a diagnostic warning and fall back to a direct connection. Configure the bounded health wait with `RELAY_KNOWLEDGE_HEALTH_STORAGE_BUDGET_MS`; see [advanced configuration and maintenance diagnostics](docs/en/01-user-guide/12-advanced-configuration.md#125-network-and-qos).

## Installing Releases

Version 1.2.2 reduces the cost of copying historical data and rebuilding
reference groups. When 30 of this project's 2,096 files changed, median
indexing time with `--reuse-historical` fell from 20.765 to 18.765 seconds
compared with 1.2.1 ([12 paired runs](https://github.com/coolplayagent/relay-knowledge/blob/v1.2.2/docs/en/05-benchmarks/18-incremental-index-read-paths-2026-12-15.md), 9.6% less).
Published 1.2.1 indexes need no rebuild. Back up the database and all shards
together before upgrading. Finish active tasks with 1.2.2 before downgrading.
See the [1.2.2 release notes](https://coolplayagent.github.io/relay-knowledge/en/releases/1.2.2.html).

[GitHub Releases](https://github.com/coolplayagent/relay-knowledge/releases)
provide prebuilt archives for Linux x64/ARM64, macOS Intel/Apple Silicon, and
Windows x64/ARM64. Verify the selected archive with `checksums.txt` before
putting the binary on `PATH`; GitHub artifact attestations cover the same
archive digests. Linux GNU archives target a glibc 2.28 baseline.

Rust users can install from crates.io:

```bash
cargo install relay-knowledge
relay-knowledge --version
relay-knowledge service doctor
```

Each release also publishes `relay-knowledge-cli-skill-<tag>.tar.gz` for agents
that use the CLI instead of MCP/ACP. See the
[CLI skill package](skills/relay-knowledge-cli/README.md) and the
[installation, release, and upgrade contract](docs/en/03-architecture-specs/19-installation-release-and-upgrade.md)
for platform details, verification, service installation, upgrade, rollback,
and uninstall behavior.

Builds using software projection schema 8 derive compatibility relationships
from indexed facts without storing duplicate edge payloads. Existing scopes
require a durable projection refresh. Before downgrading to a schema-7 reader,
stop the service and restore the pre-upgrade database and shards, or reindex in
a separate runtime home; the old reader requires its own materialized edges.

## Capability Snapshot

- [Software experience feedback](docs/en/01-user-guide/10-workers-proposals-audit.md#106-software-experience-feedback)
  keeps local evidence and, after explicit opt-in, submits GitHub issues through
  a durable outbox with conservative crash recovery and regression evidence.

- Hybrid GraphRAG context packs combine BM25, local or external semantic/vector
  retrieval, graph evidence, freshness, bounded context, and ranking
  explanations.
- Structured evidence, entities, relations, claims, events, source spans,
  confidence, graph versions, and accepted/proposed grounding remain
  traceable.
- Repository workflows cover registration, tree-sitter indexing, full and
  incremental refresh, worktree overlays, symbols, references, calls, imports,
  context, impact, feature flags, SBOM evidence, and multi-repository sets.
- Durable bounded queues, leases, checkpoints, backpressure, recovery, and
  observable maintenance protect long-running indexing and background work.
- Remote embedding and provider HTTP always pass through shared QoS admission;
  rejection, timeout, cancellation, and permit release remain observable.
- Software-wide projections and authorized local-file indexing expose typed
  systems, APIs, resources, tests, build/deployment/release evidence,
  provenance statements, conflicts, and legacy-compatible slices without
  query-time repository scans. The Web Software page reads that same bounded,
  snapshot-pinned application service.
- CLI, Web, MCP Streamable HTTP, and local ACP modes share the same application
  behavior, scope policy, QoS, cancellation, audit, and diagnostics.

Detailed behavior, limits, and implementation ownership belong in the linked
responsibility-specific documentation, not in this navigation page.

## Documentation

| Area | Entry point |
| --- | --- |
| Complete bookshelf | [English documentation](docs/en/README.md) |
| User workflows | [User Guide](docs/en/01-user-guide/README.md) |
| Implemented behavior | [Capabilities](docs/en/02-capabilities/README.md) |
| Architecture contracts | [Architecture Specifications](docs/en/03-architecture-specs/README.md) |
| Mandatory engineering rules | [Engineering Hard Constraints](docs/en/03-architecture-specs/02-engineering-hard-constraints.md) |
| Research and external evidence | [Research](docs/en/04-research/README.md) |
| Performance and self-iteration contracts | [Benchmarks](docs/en/05-benchmarks/README.md) |
| Auditable verification records | [Verification](docs/en/06-verification/README.md) |

Two development-loop chapters have distinct responsibilities:

- [Chapter 24: Code-Map-Backed Knowledge Development Loop](docs/en/03-architecture-specs/24-code-map-backed-knowledge-development-loop.md)
- [Chapter 27: Business Knowledge to Technical Graph Mapping](docs/en/03-architecture-specs/27-business-knowledge-technical-mapping.md) — author and commit the glossary before indexing; `map init` and `repo business` provide bootstrap guidance and empty-result diagnostics.
  is the executable operating contract.
- [Chapter 26: Git Commit + Knowledge Development Philosophy and Iteration Loop](docs/en/03-architecture-specs/26-git-commit-knowledge-development-loop.md)
  explains the commit fact boundary, derived knowledge, decision context,
  recovery model, and human-agent handoff philosophy.

## Essential CLI Workflows

The machine-readable help surface is the command contract:

```bash
relay-knowledge help --format json
relay-knowledge help repo query --format json
```

Create and query knowledge:

```bash
relay-knowledge ingest --source docs \
  --content "Rust async services isolate blocking SQLite work" \
  --entity Rust
relay-knowledge query SQLite --freshness wait-until-fresh --format json
relay-knowledge graph inspect --format json
```

Register, index, and query a code repository:

```bash
relay-knowledge repo register /path/to/repository --path src --format json
relay-knowledge repo index repository --ref HEAD --format json
relay-knowledge repo status repository --format json
relay-knowledge repo query repository --query retry_policy \
  --kind definition --ref HEAD --path src --freshness wait-until-fresh \
  --limit 10 --format json
relay-knowledge repo framework repository --framework vue --kind component \
  --ref HEAD --path src --freshness wait-until-fresh --format json
relay-knowledge repo software repository --kind relationships \
  --ref HEAD --format json
relay-knowledge repo software repository --kind statements \
  --ref HEAD --format json
relay-knowledge repo software export repository --profile cyclonedx-1.7 \
  --ref HEAD --format json
```

Software responses retain stable entity identity, snapshot occurrences,
statement provenance, freshness, completeness, and conflicts. Dockerfiles and
CI jobs are build surfaces rather than IaC resources, and ordinary README
headings remain documentation unless controlled metadata promotes them.

Indexing returns a durable task and makes progress observable through
`repo status`. If a one-shot CLI cannot finish a large cold index before the
caller times out, inspect status and use the bounded task worker or managed
service recovery path documented in
[Code Repository Graph Workflow](docs/en/01-user-guide/05-code-repository-graph-workflow.md).
Do not start unmanaged loops or competing writers.

For an agent that needs a specific Git revision, check the published commit and
exact files first. This example assumes the repository contains `src/lib.rs` and
uses `jq` to stop on a missing or negative readiness result. Replace the example
path with a file you need. Inspect `readiness.reasons` and `repo diagnostics`
when a check fails. Plain `repo status` still reports the latest publication.

```bash
set -o pipefail
commit="$(git -C /path/to/repository rev-parse --verify 'HEAD^{commit}')" || exit 1
relay-knowledge repo status repository --expect-commit "$commit" \
  --require-path src/lib.rs --format json | jq -e '.readiness.ready == true' || exit 1
relay-knowledge repo context repository --query retry_policy \
  --ref "$commit" --path src --limit 8 --max-context-bytes 8192 --format json
```

This version changes how the index records Rust calls such as `Cache::new()`
and extracts OKF links from long Markdown files.
`call-sites-v6` also corrects excerpt ranges in long functions. Indexes built
with v5 or earlier can report `fresh` and still fail the check
with `invalid_scope`. Rebuild the authorized scope with
`repo index repository --ref "$commit"` and repeat the check. See the
[upgrade and rollback guide](docs/en/03-architecture-specs/19-installation-release-and-upgrade.md).

To locate a slow build, inspect `summary.progress.phase_timings_ms` in the
`repo index` JSON output. `workflow` gives the worker total. `parse_and_write`
counts the overlapping pipeline once. Compare `reference_groups` with
`calls_and_search` for reference grouping and call edges including full-text
search. Reuse, queued work and recovered receipts can omit timings. See the
[build and incremental measurements](docs/en/05-benchmarks/15-code-index-build-performance-2026-12-14.md).

The [historical reuse comparison](docs/en/05-benchmarks/17-incremental-index-reuse-2026-12-15.md)
also measures `incremental_apply`, which includes base validation, copying
and delta writes. The [follow-up measurements](docs/en/05-benchmarks/18-incremental-index-read-paths-2026-12-15.md)
separate the costs of copying facts, copying full-text documents and building
reference groups. Storage-order paging reuses existing progress columns.
Before returning to 1.2.1, finish tasks using the new cursors and back up the index as described in the [upgrade and rollback guide](docs/en/03-architecture-specs/19-installation-release-and-upgrade.md).

For an inherent Rust method, use `repo query repository --kind definition --query 'lang:rust Cache::new' --ref "$commit" --format json`. Inspect the
method's file and `type_owner` state independently of any calling edge.
A resolved owner identifies the type declaration. It cannot establish which
caller invoked the method. See [Rust member checks](skills/relay-knowledge-cli/references/evidence-workflows.md#distinguish-definitions-with-the-same-name).

For linked Markdown, use `repo graph` with a committed focus file and an explicit
bundle root. The [snapshot and evidence guide](skills/relay-knowledge-cli/references/evidence-workflows.md)
explains graph limits, conflicting revisions and when to withhold a conclusion.

Query a resident service without opening unrelated local state:

```bash
relay-knowledge --remote http://127.0.0.1:8791 \
  repo query repository --query retry_policy --kind definition \
  --freshness wait-until-fresh --format json
```

The full grammar, command-local `--kind` values, JSON schemas, read/write
effects, and environment precedence are in the
[CLI Command Reference](docs/en/01-user-guide/03-cli-command-reference.md).

## Resident Service and Agent Access

Start the shared Web/API service and opt into MCP Streamable HTTP:

```bash
RELAY_KNOWLEDGE_MCP_ALLOWED_SCOPES=docs \
  relay-knowledge service run --web --mcp streamable-http
```

The default Web endpoint is `http://127.0.0.1:8791/`; the MCP endpoint is
`http://127.0.0.1:8791/mcp`. MCP is disabled unless requested, and graph tools
require an allowed scope or an explicitly registered repository alias.

See [Web Workspace](docs/en/01-user-guide/06-web-workspace.md),
[MCP and Agent Access](docs/en/01-user-guide/07-mcp-agent-access.md), and
[Resident Service](docs/en/01-user-guide/09-resident-service.md) for session,
authorization, cancellation, audit, service-manager, and diagnostics guidance.

## Development

Use the repository scripts by responsibility:

```bash
./setup.sh
./build.sh
./run.sh start --port 8791 --daemon
./run.sh status
./run.sh stop --force
./check.sh
./check.sh --deep
```

The principal local quality gates are:

```bash
cargo fmt --all -- --check
cargo check --all-targets --all-features
cargo clippy --all-targets --all-features -- -D warnings
cargo test --lib --bins --all-features
cargo test --test relay_knowledge --all-features
cargo test --test benchmarks --all-features
cargo test --test relay_knowledge architecture_boundaries --all-features
cargo llvm-cov --all-targets --all-features --fail-under-lines 90
python3 tools/docs/check_docs.py --self-test-and-check
```

The default `./check.sh` profile uses the stable toolchain and is suitable for
routine changes. The deep profile additionally runs the deterministic benchmark,
Miri over the FFI-free core-domain invariants, and AddressSanitizer over the
library and binaries. Install its nightly prerequisites first:

```bash
rustup toolchain install nightly --profile minimal --component miri,rust-src
./check.sh --deep
```

Miri and sanitizer checks also run as Linux pull-request jobs. They stay out of
the ordinary commit hook because they require nightly, rebuild instrumented
artifacts, and are materially slower than the stable check/Clippy/test loop.

Architecture boundaries, async and resource-budget requirements, unit-test
coverage, documentation completeness, and the requirement that hand-written
files stay below 1,000 lines are mandatory in
[Engineering Hard Constraints](docs/en/03-architecture-specs/02-engineering-hard-constraints.md).

### Self-Iteration Harness

The [Rust evaluation harness](https://github.com/coolplayagent/relay-knowledge/blob/v1.2.2/tools/self_iteration/README.md) is a separate package in the source repository. Run these commands from a checkout.

```bash
./self-iterate.sh
./self-iterate.sh once
./self-iterate.sh loop --strategy unattended-layered
./self-iterate.sh chart
```

The default `fast` profile builds and evaluates the release product binary with
focused gates and workload guardrails. Use
`./self-iterate.sh once --profile full` for the complete rails and workloads.
Run history, reports, patches, and resume state stay under
`.git/relay-knowledge-self-iteration/`. The harness documentation also records
the exact pinned commits and reproducible detached-checkout preparation for
external repositories.

### CLI Skill evaluation

The [paired evaluator](tools/relay_knowledge_skill_eval/README.md) compares Pi
with and without the published CLI Skill on SWE-bench Verified and DeepSWE.
See the [protocol and historical results](docs/en/05-benchmarks/16-cli-skill-swebench-ab-evaluation.md)
before interpreting a change in pass rate. Offline tests need no model credentials.

### Browser Checks

```bash
./build.sh
./run.sh start --port 8791 --daemon
curl http://127.0.0.1:8791/api/health
uv sync --extra dev --no-default-groups
uv run --extra dev python -m playwright install --with-deps chromium
uv run --extra dev pytest tests/browser
```

Runtime data, configuration, indexes, logs, and caches belong in the documented
platform directories, not in the repository. Do not commit secrets, local
databases, private datasets, or generated build output. See
[Installation and Runtime Directories](docs/en/01-user-guide/01-install-and-runtime.md).

Optional local hooks: `pre-commit install` and
`pre-commit run --all-files`. Rust changes run `cargo check`, Clippy, and tests
before the commit is accepted; the test command includes the deterministic
benchmark target through `--all-targets`.

The initial [Qualitygate policy](qualitygate.yaml) is a reviewable generated
candidate whose required rule currently checks line endings. It supplements the
Cargo, documentation, coverage and architecture gates above. Bind final checks
to the staged/delivered snapshot; `.gitattributes` intentionally gives Windows
scripts CRLF working-tree files while Git stores their normalized content.

Research workflows: [map transactions and local capture audits](docs/en/01-user-guide/14-research-workflow.md).
