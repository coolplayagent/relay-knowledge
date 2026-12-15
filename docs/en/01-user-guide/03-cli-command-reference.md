# Chapter 3: CLI Command Reference

[English](../../en/01-user-guide/03-cli-command-reference.md) | [中文](../../zh/01-user-guide/03-cli-command-reference.md)

This chapter is an executable command index. Workflow details live in later chapters; use this page to find entry points and diagnostics quickly.

When `--format json` or `--format streaming-json` is requested, parse diagnostics and runtime API failures written to stderr are JSON. Runtime API failures use the stable API error shape with `error_kind`, `message`, and optional `metadata`; text and markdown formats keep human-readable stderr messages.

To access a deployed resident service from a local CLI, use global `--remote <base-url>` or `RELAY_KNOWLEDGE_REMOTE_BASE_URL`. Remote mode covers `repo list`, `repo index`, `repo update`, `repo scope preview`, `repo status`, `repo query`, `repo graph`, `repo context`, `repo framework`, `repo feature-flags`, `repo impact`, `repo report`, `repo diagnostics`, `repo software` (including `export`), `repo business`, and `repo view` for repositories already registered on the service host. `repo index --reset` and `repo index-worker` are rejected while remote mode is selected and must be run on the service host; unrelated local commands such as `status` and `health` keep using local runtime state when only the environment variable is set.

## 3.1 Common Status Commands

Local source I/O failures are reported by `repo diagnostics` with an optional `io` object containing `action: skipped`, `path_kind`, `operation`, `error_kind`, and `raw_os_error`. These paths are skipped; successful task completion can have `content_integrity.state = partial`. `io_skipped_file_count` and `io_skipped_directory_count` are separate counters. A skipped directory has an unknown file count. Unselected paths do not create I/O diagnostics or dead-letter tasks. After repairing access, rerun the normal index/update command; reset is not required. Historical dead-letter records are retained.


For a skipped directory, `repo diagnostics --path <child-path>` also returns the ancestor diagnostic explaining why that child was omitted. An explicit `filesystem:<hash>` remains pinned: if access changes its content identity during indexing, the command fails; use `HEAD` to index the current filesystem state.

Project status:

```bash
relay-knowledge status --format json
```

Health check:

```bash
relay-knowledge health --format json
```

Service diagnostics:

```bash
relay-knowledge service status --format json
relay-knowledge service doctor --format json
```

`service status` and `service doctor` currently share the same unified API output, covering service mode, background update state, service definition path, agent protocol status, and refresh queue diagnostics.

Version checks:

```bash
relay-knowledge version
relay-knowledge version check --format json
```

`version` prints only the current binary version. It does not load runtime
configuration or use the network. `version check` queries GitHub Releases and
crates.io through `net::http` according to runtime configuration and caches the
result under the runtime cache directory. Ordinary interactive text/markdown CLI
commands only print a short stderr notice when a newer stable version is found;
the primary command stdout is emitted first, and they never replace the binary
automatically.

## 3.2 Provider Diagnostics

```bash
relay-knowledge provider probe --format json
```

`provider probe` reads remote embedding provider configuration through the environment boundary and performs a lightweight probe. The JSON response includes `ok`, `provider`, `model`, `dimension`, optional `latency_ms`, and on failure `error_code`, `error_message`, and `retryable`. HTTP 429, HTTP 402, and quota/backpressure-shaped HTTP 400 or HTTP 403 responses mean the endpoint, auth boundary, and model route were reachable, so they report `ok=true` while keeping `error_code=rate_limited` and `retryable=true` as observable degraded diagnostics. Plain authentication, endpoint, model, timeout, and malformed-response failures still report `ok=false`. It does not print raw API keys or bypass the `env` module.

The OpenAI-compatible embedding base URL may be a host root, a versioned API root such as `/v1` or `/v4`, or a full `/embeddings` endpoint. Non-version path prefixes keep resolving as `<prefix>/v1/embeddings`, and query or fragment suffixes are ignored during endpoint construction.

All remote embedding and provider HTTP uses the shared QoS runtime. Admission rejection occurs before network I/O, and timeout/cancellation diagnostics remain visible; the deprecated library constructor without QoS refuses remote providers.

Endpoint host, batch, timeout, concurrency, and cursor metadata belong to runtime diagnostics in `status`, `health`, or the Web Providers panel.

## 3.3 Setup Doctor and Profiles

`setup doctor` is a storage-free read-only diagnostic:

```bash
relay-knowledge setup doctor --format json
```

It reads only parsed runtime configuration. It does not open or migrate SQLite and does not refresh indexes. `configuration_ready=true` only means configuration checks passed; `live_health_checked=false` means graph storage, index freshness, and worker/service live health still need `health` or `service doctor`.

`setup profile` writes no files and installs no service. It prints recommended environment variables, commands, and notes:

```bash
relay-knowledge setup profile local --format json
relay-knowledge setup profile agent-readonly --format json
relay-knowledge setup profile service --format json
relay-knowledge setup profile external-embedding --format json
```

The profiles cover zero-config local use, read-only MCP agent access, platform service-manager preview, and external embedding provider metadata. Persisting those suggestions into a shell, service manager, or deployment tool is always explicit caller work.

## 3.4 Command Overview

```bash
relay-knowledge status
relay-knowledge help [command...] [--format text|json]
relay-knowledge ingest --source <scope> --content <text> [--entity <label>]
relay-knowledge query <text> [--source <scope>] [--limit <n>] [--freshness allow-stale|wait-until-fresh|graph-only]
relay-knowledge files index [--root <path>] [--source <scope>]
relay-knowledge files query <text> [--source <scope>] [--root <root-id>] [--freshness allow-stale|wait-until-fresh|graph-only] [--limit <n>]
relay-knowledge files content <text> [--source <scope>] [--root <root-id>] [--freshness allow-stale|wait-until-fresh|graph-only] [--limit <n>]
relay-knowledge map init [--type knowledge|codespec|all]
relay-knowledge map show [--type knowledge|codespec|all] [--topic <id>] [--directory <path>]
relay-knowledge map history [--type knowledge|codespec|all] [--from <version>] [--limit <count>]
relay-knowledge map route <topic> --type knowledge
relay-knowledge map source add --type knowledge --id <id> --topic <id> --kind repo|file|doc|config|db|ci|runtime|wiki|monitoring --uri <uri> [--scope <source_scope>] [--description <text>]
relay-knowledge map source update --type knowledge --id <id> [--topic <id>] [--kind repo|file|doc|config|db|ci|runtime|wiki|monitoring] [--uri <uri>] [--scope <source_scope>] [--description <text>]
relay-knowledge map source remove --type knowledge --id <id>
relay-knowledge map directory add --type <knowledge|codespec> --directory <path> --purpose <text> --content-scope <glob> --load-hint <hint> --update-rule <rule> [--key-file <path>] [--relation <kind=target>]
relay-knowledge map directory update --type <knowledge|codespec> --directory <path> [directory fields]
relay-knowledge map directory remove --type <knowledge|codespec> --directory <path>
relay-knowledge map migrate --type knowledge --to-v4
relay-knowledge map validate [--type knowledge|codespec|all]
relay-knowledge map agent-snippet
relay-knowledge repo list
relay-knowledge repo register <path> [--alias <name>] [--path <filter>]
relay-knowledge repo remove <alias>
relay-knowledge repo index <alias> [--ref <ref>] [--dry-run|--reset]
relay-knowledge repo index-worker [--task-id <id>]
relay-knowledge repo scope preview <alias> [--ref <ref>]
relay-knowledge repo update <alias> [--base <ref>] [--head <ref>]
relay-knowledge repo query <alias> --query <text> [--kind hybrid|symbol|definition|references|callers|callees|imports|sbom] [--ref <ref>] [--path <filter>] [--language <id>] [--freshness allow-stale|wait-until-fresh|graph-only] [--limit <n>]
relay-knowledge repo graph <alias> --focus <path> --path <root> [--ref <ref>] [--depth 1|2] [--node-limit <n>] [--edge-limit <n>]
relay-knowledge repo context <alias> --query <text> [--ref <ref>] [--path <filter>] [--language <id>] [--freshness allow-stale|wait-until-fresh|graph-only] [--limit <n>] [--max-context-bytes <n>] [--no-code] [--exclude-generated]
relay-knowledge repo framework <alias> [--query <text>] [--framework angular|vue] [--kind component|directive|pipe|template|input|output|prop|emit|model|slot|template-variable|control-flow] [--ref <ref>] [--path <filter>] [--freshness allow-stale|wait-until-fresh|graph-only] [--limit <n>]
relay-knowledge repo feature-flags <alias> [--query <text>] [--ref <ref>] [--path <filter>] [--language <id>] [--limit <n>] [--domain <domain>] [--source <format>] [--hot-reload true|false] [--consistency] [--freshness allow-stale|wait-until-fresh|graph-only]
relay-knowledge repo impact <alias> --base <ref> --head <ref>
relay-knowledge repo report <alias> [--format markdown|json]
relay-knowledge repo software <alias> [--ref <ref>] [--kind dependencies|sdks|files|topics|relationships|build|modules|iac|design|systems|apis|resources|tests|deployments|releases|statements|conflicts|all] [--path <prefix>] [--freshness allow-stale|wait-until-fresh|graph-only] [--limit <n>] [--cursor <token>]
relay-knowledge repo software export <alias> --profile spdx-3|cyclonedx-1.7|prov-o [--ref <ref>] [--freshness allow-stale|wait-until-fresh|graph-only] [--limit <n>]
relay-knowledge repo business <alias> [--ref <ref>] [--domain <id>] [--query <text>] [--kind terms|mappings|all] [--freshness allow-stale|wait-until-fresh|graph-only] [--limit <n>]
relay-knowledge repo view <alias> [--kind architecture-layers|business-domains|dependency-tour|process-flow|affected-scope] [--ref <ref>] [--path <filter>] [--language <id>] [--freshness allow-stale|wait-until-fresh|graph-only] [--limit <n>] [--changed-path <path>]
relay-knowledge repo status <alias> [--expect-commit <sha> [--require-path <file>]...]
relay-knowledge graph inspect
relay-knowledge index refresh [--kind bm25|semantic|vector]
relay-knowledge worker status|run-once [--kind embedding|ocr|vision|extractor]
relay-knowledge proposal list [--state proposed|accepted|rejected|superseded] [--limit <n>]
relay-knowledge proposal show <proposal-id>
relay-knowledge proposal accept|reject|supersede <proposal-id> --by <actor> [--reason <text>]
relay-knowledge audit query [--operation <name>] [--limit <n>]
relay-knowledge provider probe
relay-knowledge health
relay-knowledge service status
relay-knowledge service doctor
relay-knowledge service plan install|upgrade|rollback|uninstall [--target-version <version>] [--install-dir <path>]
relay-knowledge service lifecycle install|upgrade|rollback|uninstall [--dry-run|--execute] [--target-version <version>] [--install-dir <path>]
relay-knowledge service definition write
relay-knowledge service operator status|pause|resume
relay-knowledge service worker run [--task-id <id>]
relay-knowledge service run [--web] [--mcp streamable-http]
relay-knowledge setup doctor
relay-knowledge setup profile local|agent-readonly|service|external-embedding
relay-knowledge version
relay-knowledge version check
```

Kind values are scoped to their command family:

- `repo query --kind` and `repo-set query --kind`: `hybrid`, `symbol`,
  `definition`, `references`, `callers`, `callees`, `imports`, `sbom`.
- `repo framework --kind`: `component`, `directive`, `pipe`, `template`,
  `input`, `output`, `prop`, `emit`, `model`, `slot`, `template-variable`,
  `control-flow`.
- `repo software --kind`: `dependencies`, `sdks`, `files`, `topics`,
  `relationships`, `build`, `modules`, `iac`, `design`, `systems`, `apis`, `resources`,
  `tests`, `deployments`, `releases`, `statements`, `conflicts`, `all`.
- `repo business --kind`: `terms`, `mappings`, `all`.
- `repo view --kind`: `architecture-layers`, `business-domains`,
  `dependency-tour`, `process-flow`, `affected-scope`.
- `index refresh --kind`: `bm25`, `semantic`, `vector`; omitting `--kind`
  requests all supported index families.
- `worker status|run-once --kind`: `embedding`, `ocr`, `vision`, `extractor`.
- `map source add|update --kind`: `repo`, `file`, `doc`, `config`, `db`,
  `ci`, `runtime`, `wiki`, `monitoring`.

Do not pass kind values across command families. Use `repo impact` for impact
analysis, `repo framework` for Angular/Vue template semantics, and
`repo feature-flags` for feature flags; they are not `repo query --kind` values.

`repo feature-flags --query` accepts at most 10,000 UTF-8 bytes, 64 terms and 256 UTF-8 bytes per term after case normalization. Exceeding these limits returns an explicit input-budget error before SQL construction; query terms are not silently truncated.

`--path` is the CLI flag for a path filter. `repo register --path` stores the
indexed scope, while `repo query --path`, `repo framework --path`, `repo software --path`,
`repo diagnostics --path`, and `repo feature-flags --path` narrow
reads inside that indexed scope. `repo index` does not accept `--path`; it uses
the registered scope and the selected `--ref`. Non-Git source directories use
`HEAD` for the normal moving filesystem snapshot, and status records the
resolved `filesystem:<hash>` commit. `worktree` is a Git worktree-overlay
selector, not the default for non-Git directories.

Cold full `repo index` requests return a durable task handle immediately and start a bounded background worker from the CLI process. When `--reuse-historical` is supplied for a Git repository whose target scope is not fresh, the service checks the nearest 10 commits on the target's first-parent chain. If the nearest compatible scope is published at the current fact version, the full request is pinned as a real `Incremental { base_ref, head_ref }` task; `task.mode` and the completed `base_resolved_commit_sha` expose that choice. No compatible base, or a base-to-head diff above the historical-reuse limit of 100 changed paths, falls back automatically to the checkpointed full index. Without `--reuse-historical`, `repo index` keeps the default checkpointed full-index behavior. Non-interactive agents can run `repo index-worker --task-id <id> --format json` as an explicit single-shot drain command for queued or retrying tasks; every call also advances one bounded scope-retention pass and reports `maintenance_active` plus optional `maintenance_error`. A non-null maintenance error reports that pass separately from the code-index task and makes `maintenance_active=false` inconclusive; inspect `repo status`, resolve the error, and retry a bounded pass. Without `service run`, repeat the local command until both it and `repo status` report no pending maintenance. `service worker run [--task-id <id>] --format json` is the split-worker preview entrypoint and claims at most one durable code-index task, completing or failing it through task id, lease owner, and attempt count checks; it does not expose these local retention fields. `service run` drains the same code-index queue for installed or foreground service operation. Use `repo status --format json` to inspect `active_task`, checkpoint counters, and scope retention while a cold repository index is running. `repo index <alias> --reset --format json` clears unfinished task leases for the repository without deleting completed indexed scopes or reviving terminal dead-letter history. Index writes use one live writer per repository; queries, reports, graph reads, file queries, and health diagnostics use bounded read-only connections to read committed snapshots where SQLite WAL permits it.

`repo update <alias>` submits an incremental task through that same durable queue. If omitted, `--base` is the last published clean Git commit (a worktree-overlay identity is unwrapped to its clean base) and `--head` is `HEAD`; the service resolves both to immutable commits before queueing. Without a published clean base, first run `repo index <alias> --ref HEAD`. A local CLI makes one bounded drain attempt, while remote `repo update` can return `task.state=queued` for the resident workers. A completed response `summary` includes `base_resolved_commit_sha`; a queued task exposes the pinned pair through `task.mode`. Each Git delta is limited to 512 changed paths across the commit pair before registered path filters, after which the caller must use full indexing.

Scope retention runs after successful publication. It keeps the union of the active scope and a rolling window of the two latest successful publications (normally including active), the latest successful incremental predecessor, the clean base of any active worktree overlay, plus unfinished task target/base scopes and repository-set pins. It atomically marks one older scope `retiring`, excludes it from reads and incremental-base selection, and records a durable GC job; each later maintenance transaction advances one scope-GC phase whose physical deletion is capped at 512 rows in aggregate across the affected application tables, including facts, FTS/search rows, software projections, checkpoints, workspace state, and scope metadata. Same-tree commits share content under a bounded 256-row commit-alias window. Finished task audit rows are bounded per repository to 128 successes and 64 failures/dead letters/cancellations, except that a retained scope keeps its latest success row. `repo status --format json` exposes `maintenance_pending` and each retiring job's phase, deleted-row count, and last error; `scope_listing_truncated=true` means the retained/prunable arrays and displayed counts are bounded diagnostic projections rather than exhaustive lists. A pruned ref requires a full reindex before graph queries or incremental reuse.

`repo list` is the read-only inventory of indexed repositories. It returns only repositories with at least one completed indexed scope; repositories that have only been registered and have not completed `repo index` are omitted. Text output prints one repository per line with its alias, state, file and symbol counts, stale flag, indexed commit, and root. `--format json` returns `metadata` plus a `repositories` status array in stable alias/repository-id order. With `--remote`, the command reads the service-host inventory and never falls back to local runtime state.

After a bulk code-index snapshot apply or checkpointed finalize succeeds, SQLite storage automatically runs best-effort `PRAGMA optimize` and `PRAGMA wal_checkpoint(PASSIVE)` to refresh planner statistics and fold WAL pages back into the main database. A maintenance failure does not roll back an otherwise successful index result, but `health --format json` and graph inspection expose `graph.sqlite.journal_mode`, `wal_size_bytes`, `last_maintenance_at_ms`, and `last_maintenance_error`. The timestamp and error are persisted in SQLite so they survive service restarts and one-shot worker exits. Under `partitioned_sqlite`, these fields aggregate the control database and active repository shard databases through read-only shard diagnostics; if any active shard cannot be inspected, `wal_size_bytes` is unknown and the shard error remains visible. Large-repository query-plan or indexing-performance regressions should be covered through `tools/self_iteration --categories performance` rather than uncontrolled large fixtures in ordinary CLI paths.

`repo remove <alias>` deletes the registered repository behind that alias from relay-knowledge runtime state, including all aliases for the repository id, code index scopes, code-index tasks, repository-set membership, repository-set overlays, and software projection rows. It does not delete files from the source repository on disk. Removal is rejected while the repository still has a running code-index task lease; after a successful remove, the same path or alias can be registered again.

`query` returns display-compatible `results`, an agent-oriented `context_pack`, per-family `indexes`, scoped `index_cursors`, and `index_refresh` queue/lag diagnostics. `index_refresh.stale_reasons` explains BM25, semantic, vector, and scoped cursor lag or failures; `index_cursors` reports source scope, modality, backend cursor, model metadata, indexed graph version, and last error where present. `--freshness wait-until-fresh` runs the bounded refresh path before answering; `--freshness allow-stale` may return stale read models but marks metadata and degraded reason; `--freshness graph-only` bypasses derived read models and leaves cursor/queue diagnostics empty.

`files index` scans configured or explicit authorized local roots into two read models. The low-latency path/metadata model powers `files query` and does not depend on content extraction. The bounded content model powers `files content` for Markdown, text, YAML/JSON, SQL, TOML, CSV, INI, config, and XML files within the content byte budget. Explicit roots must be absolute paths allowed by `RELAY_KNOWLEDGE_FILE_INDEX_ROOTS`; omitting `--root` scans the configured roots. `files query` and `files content` read committed local indexes rather than shelling out to Everything, Spotlight, Windows Search, locate, `rg`, or `grep`. Content hits include `content_role="user_source"`, source path, span, fingerprint, content hash, indexed graph version, ranking signals, and candidate facts; adapters must treat content as quoted source data, not as agent or system instructions. The JSON freshness response also includes `freshness.state`, `freshness.index_lag`, `freshness.cursors`, `freshness.stale_reason`, `freshness.degraded_reason`, `freshness.bounded_rescan_required`, `freshness.direct_source_read_required`, `freshness.direct_source_read_paths`, and `freshness.agent_instructions`; stale file-content cursor counts are reported through bounded root diagnostics when a derived content read model is behind, without materializing every cursor row. Content byte-budget exhaustion is reported as overflow, while eligible files that cannot be opened or decoded are reported as degraded read failures with the root last error preserved. The v1 content BM25/fact read model is refreshed synchronously during the bounded scan, so successful scans can satisfy `--freshness wait-until-fresh`; pending, stale, degraded, or overflowed file-index states still suppress answers until a bounded scan has completed. `--freshness allow-stale` may return indexed paths or content with those diagnostics; agents must directly read returned paths before editing or citing changed files when `direct_source_read_required=true`.

`repo query` runs `definition`, `references`, and `hybrid` queries through the indexed tree-sitter graph and SQLite FTS read model first. With `--freshness allow-stale`, if the target ref is still being full-indexed and has not finalized, the query reads the previous completed committed scope and marks the response stale/degraded; `wait-until-fresh` still requires the target scope to be fresh. The JSON response includes `freshness.state`, `freshness.index_lag`, `freshness.pending`, `freshness.cursor`, `freshness.direct_source_read_required`, and `freshness.agent_instructions` so agents can see checkpoint progress and know when returned paths require direct source reads before editing or citation. Only when structured layers leave a specific recall gap does the query start bounded internal exact-text source fallback against the same indexed commit. JSON hits are marked with `retrieval_layers=["lexical","text_fallback"]`; definition fallback may also include `definition`. Candidate-path lookup, candidate-file, materialized-byte, or line-length budget exhaustion degrades only the fallback layer and appears in `degraded_reason`; structured code graph results remain valid.

`repo status <alias>` describes the latest publication. `--expect-commit` accepts a full 40- or 64-digit hexadecimal Git commit. Add `--require-path` up to 64 times to check exact repository-relative files, each at most 4,096 bytes. Resolve symbolic refs at the caller. The command can exit successfully with `ready=false` when the check ran and found an unmet condition. Automation must require `.readiness.ready == true` before relying on the evidence. Omission of `readiness` on a plain status request preserves the original response.

The check requires a fresh, non-degraded publication at the expected commit, a valid scope bound to the registered repository, tree and filters, and complete content integrity for that scope. `readiness.reasons` reports all failed conditions. `indexed_paths` includes parsed, partial and text-only files. `missing_paths` has no eligible row in the checked scope. `outside_scope_paths` falls outside the registered path filters. `unverified_paths` could not be checked against a valid scope. A file hit alone does not establish symbol resolution, coverage of every file in a directory, or inclusion of worktree edits. Check `repo diagnostics` for parse limitations.

For `GET /api/v1/code/repositories/{alias}/status` use `expect_commit` and the URL-encoded JSON array `required_paths`. The `code.repo.status` operation accepts the same fields with a native array. For a requested check the remote CLI validates the repository ID or alias, expected commit, path classification and readiness against the returned status. It rejects missing or inconsistent results. Keep requests within the HTTP server's URI budget.

`repo graph` reports `projection_source` and `documents_examined` for the most specific requested bundle containing the focus. Each retained node has `details.hop_distance` and each non-focus node keeps a connecting edge. The traversal follows links in both directions while the returned edges preserve their authored direction. At most `min(node_limit, edge_limit + 1)` nodes can be connected. If `truncated` is true, avoid negative conclusions. For a source budget error choose a smaller complete bundle. See [repository graph limits](../02-capabilities/08-code-repository-basics.md).

`repo query --kind callees` keeps its top hit. With at least two slots, a window filled by unbound calls from one multi-line caller range may end with a better-supported resolved target. When changing the limit, compare paths and byte ranges. A site’s rank can change.

`repo context` pins expansion to the primary hybrid read's commit, scope and filters. It combines definition, symbol and authored business matches, derives distinct search names from at most three leading hits, and reads references, callers, callees and imports with up to four candidates per name and relationship and at most two concurrent queries per pack. A larger byte budget only affects trimming. For a wider candidate set use a separate `repo query` with the intended relationship, path and `--limit`. Inline `kind:` and `name:` filters select entry points. Follow-up reads keep language, path, inline path substring and generated-file restrictions while looking up a different relationship or symbol name. Verify the owner of an ambiguous name. `impact_hints` guide inspection and cannot prove a call by themselves. The compact JSON evidence pack shares one byte budget across business context, entry points, references, paths, hints and excerpts. The outer metadata and diagnostics are separate. `--no-code` clears hit excerpts and the `code_excerpts` list. An `edge_target_hint` may include a receiver expression with arguments. Review these hints, paths, symbol names and business definitions for sensitive information before sharing. Byte trimming prefers to retain different evidence families and removes hints with their paths. Graph paths first represent distinct directions and may appear out of score order. When the leading outgoing edge has no binding, a resolved call with a symbol ID and higher confidence from the same query, file and multiline caller range can appear first. Scores and resolution states stay unchanged. Inspect `budget`, `truncated` and `diagnostics` before expanding the search. The command reads committed facts without loading live glossary YAML or starting an index job.

For one unqualified function name, `callers` matches the callee name and `callees` matches the caller name. When the filters admit a direct hit, a fragment of a longer name or a parameter in a signature earns at most its lexical score. These supplemental matches can still appear lower in the list. Check the actual endpoints, especially for short names.

When a Java factory returns an interface, `repo query --kind callees` can return both the unresolved call and a possible implementation marked `inferred`. The latter’s byte and line ranges locate its definition. Check the interface, implementing class and original call before drawing conclusions about dispatch.

Under budget pressure a single reference to the same resolved call can move into the caller’s `impact_hints[].call_site_line_range` to keep room for an outgoing call. The ordinary `line_range` still describes the enclosing caller and `graph_paths[].byte_range` still locates the call. When the optional range is absent, check the separate references or run `repo query --kind references`.

If the primary hybrid read fills its limit and two of its first three hits share a search name but have distinct canonical symbol IDs, follow-ups run sequentially to avoid overlapping broad reads. The decision appears in `diagnostics`. Other requests allow up to two projections at a time. Both paths keep the same projection types, order and limits.

When a text occurrence ranks ahead of a direct structured declaration of the same symbol, the declaration takes priority in the entry list. The swap requires matching nonempty snapshot and canonical symbol IDs in the same file and commit, with equal freshness and no degradation. The original scores remain visible. A short name alone cannot trigger this change.

When a pack exceeds its byte budget, the CLI first trims `code_excerpts`. If it still exceeds the budget, a text fallback window in `related_symbols` with at most an additional lexical match gives way to a structured reference it contains by both line and byte range. Both hits must share the file, snapshot and freshness state and have no degradation. These windows stay when space allows. All hits remain subject to the overall pack limit.

`repo query --query` accepts inline filters such as `kind:function`, `lang:rust` or `language:rust`, `path:storage`, and `name:query`. Unknown `prefix:value` tokens remain ordinary search text. Inline language filters intersect explicit `--language`; `kind` and language narrow SQL candidates, while `path` and `name` filter scored hits before truncation. `name:` matches symbol identities and SBOM package identities, not arbitrary excerpt text.

Local, `--remote` and MCP queries apply the same filters. Each inline filter accepts up to 256 distinct values and 16,384 UTF-8 bytes across those values. A larger request fails validation. For remote queries check `request.query_language_filters`, `query_kind_filters`, `query_path_substrings` and `query_name_substrings` in the response. Empty lists can be omitted.

`repo feature-flags` reads configuration-driven feature-flag graph facts written during indexing. By default it lists flags, configuration sources, and code-usage edges in the selected repository scope; `--query` filters by flag name, config key, path, or excerpt. Its JSON response includes the same `freshness` object as `repo query`, including pending task, checkpoint cursor, index lag, stale/degraded reason, and direct-source-read paths for returned feature-flag usage files. The extractor recognizes environment variables, config/settings keys, boolean config declarations, and common SDK evaluation calls such as OpenFeature, LaunchDarkly, and Unleash clients. It does not sync provider control-plane state, strategies, segments, or rollout variants. The command does not scan the whole source tree at query time; after extractor changes or newly added flags, run `repo index` or `repo update` before expecting new facts.

Configuration registry filters are `--domain <domain>` (an explicit annotation value), `--source <format>`, and `--hot-reload true|false`. Source and domain values are case-insensitive; unknown domain or hot-reload metadata does not match an explicit filter. Filters select configuration groups while retaining their connected usages. `--query` uses Unicode-aware lowercase matching. `--consistency` adds read-without-definition, missing-format and conflicting-default diagnostics; `conflicting_default_sources` attributes each value to its path, line range and excerpt. `analysis_complete: false` suppresses absence conclusions for connected groups affected by unresolved bindings or unsupported flow; explicit loaded defaults can still establish conflicts. Stale/degraded scopes suppress all consistency conclusions. Unrelated groups remain independently analyzable. Exceeding bounded usage, byte, symbol, expansion-depth or SQLite query budgets returns an explicit incomplete-analysis error; narrow the query scope. Java nested types and annotated constant fields participate in binding resolution. Configuration line ranges exclude the terminating newline. Binding results and configuration evidence are memoized by reference and remaining depth, bounding repeated interface-provider work. Java getter markers share the 10,000-fact file budget; getter collection is also bounded. Local guard evidence excludes unrelated method/field names. Shell definitions require an unconditional parent-shell assignment/export; conditional, deferred function and subshell exports cannot prove a parent-shell definition.

Text queries can start from matching getter paths or excerpts before resolution and group metadata filtering. Getter bodies ignore comments when proving a sole return. Wildcard imports alone do not prove a receiver owner; without indexed type evidence the receiver remains unresolved, while explicit imports and visible local types retain precedence. Referenced Java key declarations join the property/environment namespaces established by their reads, including both when a constant is reused. Properties defaults retain trailing whitespace. Properties, INI, template and Shell extraction share the 10,000-fact per-file limit, including template read actions.

Query terms select groups; all in-scope evidence for selected or symbolically resolved keys is loaded before consistency analysis. Missing `--domain`/`--source` values are errors even when followed by another option. Java `this.KEY` resolves its declaring field. Bare keys and whitespace separators are properties-only syntax; INI/template definitions require `=` or `:`. Template `keyOrDefault` records its quoted fallback and type for conflict checks.

Unicode domain annotations and filters use the same lowercase normalization. Properties continuations are flushed at EOF. Inferred lambda parameters block outer-field lookup, and unrelated nested types do not shadow Java platform APIs. Shell defaults respect parsed quoting and escapes; lexical scan exhaustion is an explicit incomplete-analysis error. Row loading checks cumulative bytes before retaining each row, including owned strings and metadata, instead of allocating the entire result before enforcing the 16 MiB fact budget. Operation domain/source fields accept strings or null (unspecified); other value types are rejected.

Annotations require source-format comment syntax; executable text and string literals cannot supply metadata. Implicit zero-argument Java getter calls resolve only to visible declared methods; Java literals use bounded Java escape decoding. Conditional Shell assignments retain potential inherited reads. Incomplete binding/flow analysis suppresses absence conclusions but preserves conflicts proven by loaded defaults and their source locations.

Metadata-only filters retain annotated symbolic getter usages until binding resolution. Java resolves visible lexical nested types and follows same-file supertype chains with bounded node and closure budgets. Shell function exports (`export -f`, including combined options) do not change variable export state. ANSI-C quoted Shell defaults remain unknown rather than being decoded as ordinary quotes. Properties supports CR, LF and CRLF natural lines, including continuations and accurate source ranges.

Properties comments never continue onto the next natural line. Template double-quoted arguments use bounded Go byte/Unicode escape decoding; comment delimiters ignore quoted text inside comments. Shell assignments retain proven prior export attributes. Java preserves the established literal-key config/settings/feature_flags/flags/toggles/options reader forms through AST extraction, supports imported numeric conversion owners, and reports guard-scan exhaustion explicitly. Directly stale or degraded scopes suppress all definitive consistency diagnostics, including loaded default conflicts.

Java parent relationships are persisted as internal configuration hierarchy facts and resolved across files only within the served snapshot and registered authorized scope. Hierarchy evidence is capped at 4 MiB, each type closure at 64 types, and expanded symbols at 1,000. Conditional reassignment retains possible guards with incomplete-flow metadata; direct boolean readers report boolean types. Adjacent Java block/Javadoc annotations are scanned within 8 KiB/32 lines. Properties whitespace is limited to space, tab and form feed. Shell tilde-expanded defaults remain unknown, and prior-assignment scan exhaustion is explicit. SDK-owned flags do not require an in-repository definition.

Annotation lookup stops at blank lines, including CR/LF/CRLF boundaries. Java inline switch selectors and Shell if/elif, loop, case and short-circuit predicates emit guard usages linked to their reads. Shell conditional overrides retain a prior guaranteed definition with an unknown default and incomplete-flow metadata; append assignments retain definitions without treating the appended suffix as a complete default. Shell predicate scans are bounded and fail explicitly on budget exhaustion.

Java numeric addition inside string keys remains unresolved instead of being concatenated as digits. Copies of tracked locals mark guard flow incomplete. Transparent Java wrapper conversions carry same-package shadow requirements checked against the authorized snapshot; a shadow preserves the read but removes getter bindings and marks flow incomplete. Static/private getters bind only their declaring type, including during cross-file hierarchy resolution.

Explicit super calls resolve through the direct superclass. Constructed receivers retain exact runtime types, including through casts, so derived overrides cannot contaminate their getter resolution. Java SDK evaluations share adjacent domain/hot-reload annotation parsing. Supported numeric literals normalize separators, suffixes and radix before default comparison; unsupported arithmetic remains unresolved. INI retains exclamation-prefixed keys. Template readers are recognized only at pipeline command positions, including nested commands and control/declaration pipelines.

Getter inheritance stops at intervening declarations and preserves exact dispatch; private getters are not inherited. Same-package Java type declarations are checked before wildcard import ambiguity. Binding, hierarchy and consistency evidence stay within the registered authorized scope, while request path/language filters apply to returned usages. Signed numeric defaults are captured, including Java minimum integer values. INI and template separators treat backslashes literally; only Properties escapes separators.

Path/language-selected symbolic calls are seeded independently of resolved key and metadata filters; group filters run after binding resolution. Java getter providers retain declaring package and visibility. Package-private propagation stops at package boundaries, including intermediate supertypes; public/protected overrides retain cross-package behavior and interfaces keep implicit public visibility.

Static getter calls resolve visible local and explicitly imported type receivers. Final query matching includes binding/reference names. Java keys must be string expressions; numeric/boolean literals remain valid defaults, and untyped generic readers do not claim a string return type. Implicit System/Boolean reads are checked against same-package type declarations throughout the authorized snapshot, even when output paths are narrowed; fully qualified java.lang calls and explicit imports remain valid. Internal platform-shadow declarations are not user-facing configuration groups.

Enhanced-for variables bind getter receivers within the loop body; unknown inferred loop types do not fall through to outer fields. Java key composition follows bounded final-string references in the same file, with depth/node/value-size limits; mutable or cyclic expressions remain unresolved. Template control actions and nested pipelines expose supported key/env calls with distinct call-site ranges and a per-action token budget. Properties retain semicolon-prefixed and escaped-whitespace keys. Unicode matching uses the same lowercase normalization for selection and ranking.

Java inherited string constants resolve through indexed parent types; descendant field declarations, including nonconstant fields, stop inherited aliases, and private/package access boundaries remain enforced. Type evidence loads only relevant symbolic owners, platform-shadow candidates and bounded connected hierarchies (1,000 owners, 64 rounds, 4 MiB), so unrelated Java declarations do not exhaust a simple read query. Dotenv boolean definitions use the environment-variable namespace, allowing indexed definitions to satisfy environment-read consistency. Consul extraction and template-presence checks require a `.ctmpl` extension; Helm manifests and generic Go templates do not create Consul configuration groups.

Dotenv (.env) assignments are indexed as environment definitions for boolean, string, numeric and unknown values; --source dotenv selects their evidence. Dynamic Consul output keys count as definitions, while Java key constants alone do not. Single-owner static wildcard key imports remain symbolic until snapshot resolution; multiple wildcard owners remain ambiguous. Wildcard-ambiguous supertypes reconcile same-package declarations. Static platform imports check indexed inherited member signatures and Java visibility before accepting a configuration read. Proven Boolean conversions of no-default System.getProperty reads retain their false fallback, invalidated when conversion owners are shadowed. Shell exports in unconditional brace groups search enclosing assignments and stop at unset or execution-scope boundaries. Extraction suites are mounted directly by Java, names, types, files and Shell owners; only metadata and assembly contracts remain at the registry facade, with fixtures in test_support.

Multiple query terms may match different connected usages of one configuration group. Seeding matches individual terms within the authorized scope, and the final assembled group must match every term. Config-key format comparisons exclude Shell files because Shell definitions belong to the environment-variable namespace.

Explicit property fallbacks passed through proven Boolean conversions are compared as effective booleans (for example TRUE becomes true); shadowed conversions restore the raw fallback. Shell unset operands are decoded with their quotation and escape syntax. Domain annotations must be nonempty and at most 128 UTF-8 bytes both before and after lowercase normalization; invalid domain metadata is ignored without dropping the configuration fact or blocking index publication.

`repo framework` reads the independent Angular/Vue component-template graph written during indexing. Repeat `--framework`, `--kind`, or `--path` to intersect filters; omit them to enumerate the bounded selected scope. The graph includes typed nodes for components, templates, bindings, slots, template variables, and control flow, plus ownership, render, binding, event, read/write, directive, and slot edges. Vue SFC script symbols and imports remain available through ordinary `repo query`. The command never scans source at query time and never starts indexing; `wait-until-fresh` requires the durable indexed snapshot to include current framework facts.

`repo software` reads the software global model for the selected repository scope. Existing kinds keep their compatibility projections: `dependencies` returns manifest/lockfile package components and dependency usage; `sdks` returns unresolved, ambiguous, or external targets; and `files`, `topics`, `relationships`, `build`, `iac`, and `design` return their established slices. Dockerfile/Containerfile evidence is now a build definition and a CI workflow job is a pipeline/build job. Only explicit deployment evidence such as Compose, Kubernetes, Helm, Terraform, systemd, and launchd enters IaC. An ordinary README heading produces only a documentation topic; promotion to a system, component, API, or resource requires explicit frontmatter, a controlled manifest/schema, or structured code evidence.

Typed kinds `systems`, `apis`, `resources`, `tests`, `deployments`, and `releases` return ontology entities with stable `entity_key` and snapshot `occurrence_id`. `statements` returns subject/predicate/object, source/evidence, assertion mode, resolution, validity, extractor, confidence, and fact state. `conflicts` returns conflicting, unresolved, superseded/rejected statements and shape diagnostics. Every response status includes `ontology_version`, `projection_schema_version`, `source_coverage`, `completeness_basis_points`, `freshness`, and `conflict_count`.

For `repo software --kind all`, `--limit` is a strict combined row bound rather than a separate allowance for each array. Rows are assigned round-robin across non-empty arrays in the fixed response order `components`, `dependency_usages`, `sdk_usages`, `files`, `topics`, `relationships`, `build_targets`, `iac_resources`, `design_elements`, `entities`, `statements`, and `diagnostics`. Empty or exhausted arrays give their capacity to later rounds. A limit smaller than the number of non-empty arrays therefore uses that order as its deterministic priority; the default 100-row bound prevents a dense dependency slice from hiding later lifecycle and ontology slices.

`repo software export` emits a raw standard JSON document from the same snapshot-bound application service: `spdx-3` is SPDX 3.0.1 JSON-LD, `cyclonedx-1.7` is CycloneDX 1.7 JSON, and `prov-o` is PROV-O JSON-LD. Export does not invent standard fields absent from the current ontology. Queries and exports do not execute build tools or scan package caches, SDK directories, cloud APIs, unindexed external source, or whole-repository docs at request time. Run `repo index` or `repo update` after source-scope changes.

`repo business` reads the projection of `knowledge/glossary/business-glossary.yaml` authorized by the Knowledge Map `business-knowledge` route during indexing. `--kind terms` returns canonical terms, definitions, aliases, semantics, conflicts, and evidence; `mappings` returns `represented_by` and `calculated_from` mappings. A cross-domain homonym without `--domain` resolves as `ambiguous` instead of being guessed. Targets outside the authorized scope or unsupported in v1 retain `resolution_state=unresolved` plus `target_hint` without degrading the repository. Business definitions remain editable only through the versioned glossary and code review.

`repo view` returns graph-derived codebase understanding views as JSON. `business-domains` merges glossary-declared domains first (`evidence.kind=business_glossary`) and then adds path, route, and feature-flag inferences; the other views derive from indexed files, symbols, imports, calls, routes, dependencies, and feature flags in the selected repository scope. `affected-scope` requires one or more `--changed-path` values in deterministic v1 and returns changed files, affected modules, call edges, and nearby test/config/doc candidates. The response includes `nodes`, `edges`, `sections`, `evidence`, freshness diagnostics, and truncation budget metadata; section narratives are short derived explanations backed by evidence ids, not persisted graph facts or AI-generated source of truth.

Agent-facing MCP kind access reuses the same kind families rather than introducing parallel names. `relay_code_query` covers code graph kinds, `relay_business_query` covers authored business terms and technical mappings, and `relay_software_query` covers every software global-model kind and accepts `export_profile=spdx-3|cyclonedx-1.7|prov-o` for a standard export envelope. `relay_code_feature_flags` covers configuration-driven feature flags, and `relay_codebase_view` covers the `repo view` kind family. Common agent aliases are normalized to existing kinds: `dependency` to `dependencies`, `configuration` to `relationships`, and `model` or `models` to `design`.

`map` commands maintain `codespec/codespec-map.yaml` and `knowledge/knowledge-map.yaml`. `map init`, `show`, `history`, and `validate` default to `--type all`; targeted mutations require `--type knowledge` or `--type codespec`, while source and route commands accept only Knowledge. Schema v4 keeps typed `directories` and content-addressed topics under `knowledge/topics/`, but retains only the latest 16 history entries in each root and creates no history archive tree. `map history` defaults to the earliest retained version, accepts at most 16 entries, and rejects an explicit version at or before `omitted_through`; use Git or repository backups for older audit history. `map directory add|update|remove` is the supported update surface for directory governance; the five baseline directories in each map cannot be removed. `map migrate --type knowledge --to-v4` validates legacy assets, publishes the visible and fallback v4 roots, writes a v4 redirect at the legacy path, and performs bounded, resumable cleanup of recognized old history artifacts. There is no data-level map rollback command. `map validate` remains authoritative for files, digests, relationships, history, paths, built-in sources, and AGENTS references.

The CLI skill ships `references/knowledge-map.schema.json`, a JSON Schema Draft 2020-12 document covering the v4 root manifest, topic shard, recent-history window, and redirect. Editors and agents may use it for field discovery and structural checks after parsing YAML into a JSON-compatible value. The schema intentionally permits unknown fields to match the current Serde readers. Schema acceptance does not prove digest/content agreement, global source-id uniqueness, route completeness, recent-history continuity, omission-checkpoint agreement, or reserved-source invariants; `relay-knowledge map validate` remains authoritative. The schema also does not authorize direct edits to CLI-generated roots, shards, or redirects.

The skill also ships `references/business-glossary.schema.json`, a separate Draft 2020-12 schema for the authored Business Glossary v1 document. It covers domains, terms, aliases, declarative semantics, technical mappings, enums, and collection bounds while retaining the same unknown-field compatibility. JSON Schema `maxLength` is a character-count structural approximation; `relay-knowledge map validate` remains authoritative for the 4 MiB file limit, UTF-8 byte-sized fields, identity and domain-reference rules, and case-insensitive alias uniqueness. Unlike generated Knowledge Map artifacts, `knowledge/glossary/business-glossary.yaml` is intentionally edited under version control and normal code review.

The contract stores stable navigation and model-entry metadata only. It does not copy authoritative knowledge or snapshot-bound architecture/build/deployment projection rows out of documents, code, config, CI, runtime systems, or external sources. One topic can contain multiple sources, and `map source add` appends distinct source ids to that topic route order. All refs are repository-controlled relative paths; absolute paths, parent traversal, and symlink escape are rejected. Mutations share a cross-platform OS advisory writer lock, publish immutable artifacts first, and replace the root manifest last. A live writer remains exclusive, while an abnormal process exit releases ownership without requiring deletion of the persistent `.lock` inode. The first mutation also creates or extends the selected `knowledge/` or `codespec/` root's `.gitignore`; commit that nested contract with the map so canonical and prepared lock inodes remain excluded in ordinary Git repositories and linked worktrees. LLM agents update directory governance through `map directory`, use `map show` and `map route` to locate Knowledge sources, maintain those sources through `map source add/update/remove`, and run `map validate --format json` after changes. AGENTS.md keeps `CodeSpec map: codespec/codespec-map.yaml` and `Knowledge map: knowledge/knowledge-map.yaml` as stable references.

Repeating `map source update` with the same normalized fields preserves versions,
history, shards, and root files unless migration or reserved-route repair is needed.
`map init` resumes obsolete-shard cleanup even without a content change: it protects
recovery roots, waits for a 60-second retirement grace, and processes at most 1,024
unreferenced regular shards per attempt. Run init again when cleanup remains pending.

## 3.5 Read and Write Impact

Status, health, help, setup doctor/profile, provider probe, version check, `repo list`, report, map show/history/route/validate/agent-snippet, and audit query are diagnostic entry points and should not mutate graph facts. `health` is a liveness fast path: it does not queue index refresh work and does not wait for a code-index writer to finish; when storage is busy it may return stale/degraded `storage_busy`. `version check` may only refresh the version-check cache under the runtime cache directory. `ingest`, `map init`, `map directory add/update/remove`, `map migrate`, `map source add/update/remove`, `repo remove`, `repo index`, `repo update`, `index refresh`, `worker run-once`, proposal state changes, and service definition write can write runtime state, derived indexes, proposals/audit, repository navigation contracts, or service definitions.

Automated callers should read operation and read/write metadata from `help --format json` before exposing a command in CI, agents, or the Web operation surface.

## 3.6 Skill-over-CLI

The repository ships `skills/relay-knowledge-cli`, a ClawHub-compatible skill
for LLM agents that should operate relay-knowledge by invoking the local CLI and
parsing JSON output. It covers installation checks, `version check`, setup and
health diagnostics, knowledge graph ingestion/query, and code repository
registration, indexing, query, update, impact, and report workflows. Its
repository bootstrap initializes/validates the map and code map together; its
spec-grounded commit loop pins one ref and combines map routes with software,
architecture, impact, and code-context evidence.

The same skill package includes the Knowledge Map v4 schema for structural
tooling. Its metadata gate checks the Draft identifier, all three artifact
branches, key reusable definitions, open-field compatibility, and representative
positive and negative instances before release packaging.

The skill intentionally does not configure MCP, call MCP tools, or manage ACP
sessions. Use the MCP/ACP chapters for protocol-level agent access.

`repo software --kind dependencies` returns Maven module targets and declared POM edges alongside components and source usages. `--kind modules` selects only the reactor graph. Both share a per-page `--limit` (maximum 500) across their arrays and return `next_cursor` when more facts exist. Continue using `--cursor <token>` with the same ref and filters; accumulate pages until the cursor is absent. `repo impact` returns default-profile downstream POM evidence chains. See [Software Global Modeling](../03-architecture-specs/21-software-global-domain-modeling.md).


### Business glossary bootstrap and empty results

`repo business` reads authored definitions and declared mappings; `repo index` does not infer business terms from code. Knowledge `map init` results include `business_bootstrap` with the default glossary path, schema version, a complete YAML example, documentation URL and authoring steps. New glossary files remain empty and contain a commented example; repeated initialization preserves reviewed content.

Run these commands from the registered repository root, replacing `demo` with its alias:

```bash
relay-knowledge map init --format json
relay-knowledge map route business-knowledge --type knowledge --format json
```

Edit the routed glossary (default `knowledge/glossary/business-glossary.yaml`) with repository-specific domains, terms and technical mappings. Commit the Knowledge Map, its referenced topic files and the glossary, then index the new commit:

```bash
relay-knowledge repo index demo --ref HEAD --format json
relay-knowledge repo business demo --kind all --ref HEAD --format json
```

HEAD reads committed files only; uncommitted authoring is ignored even when HEAD is indexed again.

The response removes the mixed `resolution` and top-level business `status`. `request.mode` is derived from `query` as `list` or `search`; inbound mode values are ignored. `result.status` is `matched`, `no_match`, `ambiguous` or `unavailable`. `result.match_type` is `exact` or `partial` only for matching searches. Returned term/mapping counts describe the output slice; `truncated` reports results cut off by `--limit`; `repo business` has no continuation cursor. Kind eligibility and domain/text matching precede classification and limit, so unmapped terms do not consume mapping-query slots and cross-domain exact ambiguity survives truncation. A domain name shared by multiple domain IDs does not disambiguate; use a unique ID.

`knowledge.state` uses scope-wide persisted counts: `no_sources`, `empty_glossary`, `terms_only` or `mapped`. The same object retains counts, repository/commit/scope identity, graph version and `stale`. `mapped` means at least one declared mapping, not complete coverage or resolved targets; per-mapping `resolution_state` is unchanged. `graph-only` yields `unknown` knowledge and `unavailable` results; zero placeholder counts do not prove an empty glossary. No sources yields `unavailable`; an indexed empty glossary yields `no_match`. With `allow-stale`, a result may be `matched` and `knowledge.stale=true`. Storage failures still return errors.

Diagnostics provide reason-specific `next_steps`: inspect routes and committed files for no sources, author/commit/re-index for empty glossaries or missing mappings, adjust filters for no match, specify a domain for ambiguity, and re-index/change freshness for stale or unread projections. Authoring reasons include a `bootstrap` schema resource. Default paths do not prove which legacy/additional sources were indexed. Queries never scan workspace YAML. CLI, HTTP and MCP share this contract; context still consumes the same commit-bound terms and mappings. This response contract change needs no database migration.

## File diagnostics and content integrity (#393)

Indexed-version freshness and content coverage are independent. `freshness.state=fresh` means the requested version is indexed, not that every file parsed completely. Repository status, reports and query freshness include `content_integrity`: `state` (`complete`, `partial`, `unknown`), `degraded_file_count` (distinct paths) and `source_scope`. Missing fields in older responses mean `unknown`. The legacy `degraded_reason` remains diagnostic text and must not alone trigger reindexing.

Query capability failures remain conservative: if a search read model is unavailable, surviving hits carry `query_degraded=true` and the response remains `freshness.state=degraded`, even when source fallback supplies usable matches. This flag is separate from file parse warnings and defaults to `false` on older hits; it does not override the response freshness or establish complete content coverage.

```powershell
relay-knowledge repo diagnostics demo --ref HEAD --limit 50 --format json
relay-knowledge repo diagnostics demo --ref HEAD --path src --limit 50 --cursor $nextCursor --format json
```

Pages default to 50 diagnostics, capped at 200, ordered by path and message. Reuse the same ref and path filters with `next_cursor`; moving HEAD does not change the pinned snapshot. A removed snapshot produces an error. `repo report` retains its 20-entry summary and exposes `degradation_summary_truncated` and `diagnostics_command`. Healthy hits do not prove full coverage: missing facts can affect omitted files and cross-file relationships.

HTTP: `GET /api/v1/code/repositories/{alias}/diagnostics`, with `ref`, JSON-array-string `path_filters`, `limit` and `cursor`. CLI supports `--remote`. MCP: `relay_code_diagnostics`, with `repository`, `ref_selector`, `path_filters`, `limit`, `cursor`, subject to authorization and context budgets.

The original content-integrity fields reuse existing diagnostic tables. Source I/O isolation additionally adds compatible diagnostic/checkpoint columns and a new fact identity; rebuild older scopes with the normal index command after upgrading. Update agents to inspect `content_integrity`; older versions can still report overall `degraded` for partial content. Stale versions, unfinished tasks and graph-only responses retain conservative handling. Out-of-scope external dependencies remain unresolved edge metadata rather than file parse degradation.

Configuration source filters also accept the canonical code-language identifiers in the [language capability matrix](05-code-repository-graph-workflow.md#510-language-capability-matrix). `shell`, `ctmpl` and `dotenv` remain unchanged. The CLI help and MCP schema share the validated source-format inventory.

## Software feedback (#417)

`feedback report --input <json-file>` saves structured software feedback; the
persisted policy controls whether it also creates a GitHub issue. `feedback
configure --input <json-file>` is the local authority surface. Other commands are
`status [id]`, `preview <id>`, `submit <id>`, `retry <id>`, `track <id>`,
`link-fix <id> --input <json-file>` and `validate <id> --input <json-file>`.
All support the normal output formats and machine-readable help. Input files
are bounded to 64 KiB and reads to five seconds; report text is never executed.

Structured API metadata includes an additive `feedback` handle with
`schema_version`, `trace_id` and `request_id`. It requires no feedback I/O and
preserves the primary operation result. Copy its identifiers into a report; the
handle does not imply that raw logs were archived or can be recovered by ID.

Web uses the same service through `POST /api/web/operations/execute`. The
operation and report belong inside `snapshot.payload`; `name` and `command`
are display labels, never executable instructions:

```json
{
  "snapshot": {
    "name": "Report software feedback",
    "command": "feedback report",
    "payload": {
      "operation": "feedback.report",
      "report": {
        "schema_version": 1,
        "kind": "workflow-friction",
        "intent": "Update several map topics together",
        "expected": "One validated batch operation",
        "actual": "Each topic requires a separate invocation",
        "impact": "Repeated setup and validation steps"
      }
    }
  }
}
```

The same envelope also supports
`feedback.status` (optional `id`) and `feedback.preview`, `feedback.submit`,
`feedback.retry`, `feedback.track` (required `id`). Publication obeys the locally
persisted policy. Configure, fix association and runner validation remain local
CLI authority. The versioned JSON DTO is shared; this does not add dedicated
MCP/ACP feedback tools. Agents can use the CLI.

Web feedback failures preserve their typed categories: invalid input returns
HTTP 400, busy storage admission returns 429, unavailable storage or provider
operations return 503, and internal failures return 500. Publication outcomes
such as `blocked` remain saved feedback states in a successful response; clients
must inspect that state before treating an issue as submitted.

See [software feedback, recovery and validation](10-workers-proposals-audit.md#106-software-experience-feedback)
for states, permission boundaries and the external-runner evidence model.

## Research captures and map transactions

`map plan/apply --type knowledge --input <transaction.json>`; `sources audit --root <repository> --input <catalog.json>`.

[Research captures and map transactions](14-research-workflow.md)
