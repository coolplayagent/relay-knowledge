# Code Repository Basics

[English](./08-code-repository-basics.md) | [中文](../../zh/02-capabilities/08-code-repository-basics.md)

> Document version: 2.2
> Date: 2026-08-27
> Scope: Book 2 capability guide

## Capability Positioning

Code repository basics let users register Git repositories or non-Git source directories as first-class sources, index clean snapshots or filesystem synthetic snapshots, and query code context through the same application service.

## User-visible Behavior

```bash
relay-knowledge repo register /path/to/relay-knowledge --path src
relay-knowledge repo index relay-knowledge --ref HEAD --format json
relay-knowledge repo query relay-knowledge --query retry_policy --kind definition --ref HEAD --path src --language rust --freshness wait-until-fresh --limit 10 --format json
relay-knowledge repo query relay-knowledge --query RetryPolicy --kind symbol --exclude-generated --format json
relay-knowledge repo query relay-knowledge --query serde --kind sbom --ref HEAD --format json
relay-knowledge repo framework frontend --framework angular --kind component --path src/app --freshness wait-until-fresh --limit 50 --format json
relay-knowledge repo graph stone-star --focus knowledge/investment-research/rates.md --path knowledge/investment-research --ref HEAD --format json
relay-knowledge repo update relay-knowledge --format json
relay-knowledge repo status relay-knowledge --format json
```

Pin the commit and authorized paths before comparing stages. Save the JSON result of `repo index` to `index-result.json`. These Bash commands show the complete timings and then the three slowest stages in milliseconds. They produce no output when timings are absent.

```bash
jq '.summary.progress.phase_timings_ms // empty' index-result.json
jq -r '.summary.progress.phase_timings_ms // empty |
  del(.workflow) | to_entries | map(select(.value > 0)) |
  sort_by(-.value) | .[:3][] | [.key, .value] | @tsv' index-result.json
```

`workflow` gives elapsed milliseconds from task claim through maintenance, including all the stages below. Setup, lease renewal and catalog checks can leave a remainder. Time CLI startup, queueing and subsequent checks separately.

| Field | Work measured |
| --- | --- |
| `snapshot` | Full plan preparation or incremental diff and changed-file parsing |
| `parse_and_write` | Full-index parsing and batched writes with overlapping time counted once |
| `incremental_apply` | Incremental snapshot application, including verification and copying of historical facts and search documents |
| `reference_groups` | Paged reference cleanup, group discovery and search document creation |
| `calls_and_search` | Call edges and their full-text index, including the commit |
| `other_finalization` | Remaining finalization steps including reference, type ownership and call target resolution |
| `business_projection`, `software_projection` | Respective business and software graph publication work |
| `maintenance` | Post-publication SQLite maintenance and bounded history cleanup |

Only the current attempt is timed. Stages taking less than one millisecond or skipped on that attempt can show zero. Reuse, queued work, recovered publication receipts and earlier versions can omit the object. Check `task.mode`, `checkpoint.state` and `repo status` for the requested commit to verify completion.

When `--alias` is omitted or blank, registration uses the resolved Git root or
filesystem root directory name as the stable repository alias. Agents should
prefer this default for first-time project registration so later sessions reuse
the same index; `--alias` remains available as an explicit override.

`repo query` supports `--limit`, `--ref`, repeatable `--path`, repeatable `--language`, `--exclude-generated`, and freshness policy. `repo register` rejects language filters so mixed-language repositories keep their full language surface; use query-time `--language` to narrow results.

`repo graph` reads [OKF v0.2](https://github.com/GoogleCloudPlatform/open-knowledge-format/blob/ad30107c31c06aec8a7d5636e0d1058118604e6f/SPEC.md) relationships from a fresh indexed snapshot at the current or a retained revision. The focus file must be inside an explicit bundle root. Use `--path .` for the repository root. This request neither reads the live worktree nor initiates indexing. A concept requires parseable YAML frontmatter with a nonempty string `type`. The files `index.md` and `log.md` are reserved.

| Authored evidence | Graph representation |
| --- | --- |
| Body link to a known concept in the bundle | `concept_link` preserves the original direction. Reverse traversal can find backlinks |
| Resource in `sources` that identifies a concept | `cites_source` points to the concept. Source `id` is optional |
| External URL or scope identifier | `cites_source` points to an `external_source`. No external fetch is performed |
| Path-shaped resource without a matching concept | `cites_source` points to an `unresolved_source` with resolution state and target hint |

The parser accepts inline links and used full, collapsed and shortcut reference links. It ignores fenced code, inline code, image destinations and unused reference definitions. It handles angle brackets, titles, query and fragment removal, ASCII punctuation escapes and UTF-8 percent decoding. Each concept admits up to 256 distinct body destinations and 256 source records. Look for `details.link_extraction_truncated` and `details.source_extraction_truncated` on returned nodes to identify extraction limits.

CLI and HTTP allow two concept hops, 100 nodes and 200 edges. Breadth-first traversal and node and edge assembly bound candidate sets by the request limits before cloning response objects. A bounded pool of blocking workers performs the projection.

MCP access policy can further limit nodes and edges in `relay_repository_graph`. The `max_context_bytes` budget applies to the compact JSON for the entire `structuredContent` object, including metadata, scope, echoed request, nodes, edges and truncation state. It excludes the outer text summary, `isError` and JSON-RPC envelope. Serialization and near-linear trimming use a separate blocking pool with four permits. If the minimal structured object cannot fit, the tool returns `limit_exceeded`. Timeout or cancellation stops waiting for the response. An active worker retains its permit until it finishes.

The request admits up to 256 roots. Rust callers should use `RepositoryGraphNeighborhoodRequest::new` to normalize paths. Both read paths recheck traversal bounds and canonical roots for deserialized or modified requests before assembling the neighborhood. The focus and each path must fit in 4,096 UTF-8 bytes. Storage selects the most specific matching bundle root and uses case-sensitive, parameterized path ranges.

`projection_source=indexed_okf_v1` reads compact facts from the selected snapshot. The input admits at most 16,384 Markdown files and 16 MiB of UTF-8 paths and facts, with 256 KiB per encoded value. `documents_examined` includes non-concepts. The parser stores raw link destinations so `/` binds to the requested root even when the same file is queried in nested bundles.

SQL NULL on an eligible row invokes `projection_source=indexed_markdown` for the entire bundle, including upgraded or mixed snapshots. This path checks at most 2,049 metadata rows before admitting up to 2,048 files and 8 MiB of indexed source. Lossless source windows must cover `0..file.byte_len` in order. Invalid projection data, discontinuous chunks or an exhausted input budget fail the read. No prefix can establish the absence of a reverse link.

A `text_only` Markdown file can retain OKF links past the 512 KiB lexical window. The parser worker uses the complete valid UTF-8 document only within an 8 MiB input limit and a 512 KiB YAML header limit. The code index still reports the size diagnostic. Verify `content_integrity` and `truncated` separately. An unavailable projection requires a lossless source read within the smaller document limits. Two numeric amounts in the same paragraph no longer suppress intervening links when their dollar signs were mistaken for an inline formula.

Both readers limit the total size of normalized relationship targets to 32 MiB, charging each target’s byte length and one Rust `String` header. This bounds the cost of many short links that expand under a long directory name. Exceeding a link or source count limit or the 4,096-byte resource limit sets `truncated`. Distinguish this partial evidence from a failed read.

Depth counts concept hops from the focus. Cited resource leaves can be one hop farther out. Each returned node has `details.hop_distance`. With either a small edge limit or MCP byte compaction, every retained non-focus node keeps a connecting edge to a node one hop closer to the focus. Edge directions preserve the authored links. A truncated extraction anywhere in the bundle can hide a backlink, so inspect `truncated` and `content_integrity` even if the focus appears complete. An unreached file is insufficient evidence of absence.

A retained commit with the same tree as a newer publication can reuse the same scope. The query, impact and feature-flag readers bind evidence to the revision that owns the requested scope, including retained commit aliases. An unknown commit cannot inherit an unrelated publication's evidence. Use [snapshot readiness](../01-user-guide/03-cli-command-reference.md) to check the latest publication separately.

`definition`, `references`, and `hybrid` queries use the indexed code graph and SQLite FTS first. When those layers leave a specific recall gap, the query may run bounded internal exact-text source fallback over candidate files from the indexed commit. Fallback results are exposed through `lexical` and `text_fallback` layers and do not replace resolved reference, call, or import edges.

Generated files such as protobuf stubs, swagger/OpenAPI clients, minified bundles, root-level build/dist outputs, and `target/generated/` outputs remain indexed for graph completeness. The index records generated-file metadata from path and header signals, report totals split handwritten and generated symbol counts, and default retrieval demotes generated-file hits. `--exclude-generated` removes generated files from structured retrieval and bounded source fallback results.

Cold full `repo index` returns a queued task handle and lets the background code-index worker write under a lease and transaction-time publication generation. `repo update` uses the same durable path; omitted base/head default to the last published clean Git commit and `HEAD`, pinned before queueing. Native Git ref changes are hints plus a five-second bounded HEAD reconciliation backstop for linked worktrees, missed events, and restarts. Admission allows at most 32 unfinished tasks per repository and 256 globally, returning retryable `qos_rejected` overload. `service run` recovers expired leases. `repo status` exposes tasks, checkpoints, finalization, and retention. Publication keeps the union of active and the latest-two-success window (normally overlapping), plus the latest incremental predecessor, active-worktree clean base, unfinished-task scopes, and repository-set pins; older fact/search/software state is logically retired, then durable GC advances one scope-GC phase whose physical deletion is capped at 512 rows in aggregate across affected application tables per maintenance transaction. Finished task history is bounded separately.

Repository-level retention separately limits indexed repositories outside user-managed repository sets to 10 by default. After successful publication and during bounded maintenance, it selects the oldest eligible successful publication, records a durable repository-retention parent job, and retires that repository's scopes through the same phased scope GC. It preserves repository registration and aliases, does not stop new index admission, and protects unfinished task targets/bases plus publications newer than the job cutoff. Automatic-workspace membership does not exempt a repository; user-managed repository-set membership does.

## Competitive Features

Repository indexing binds repository id, resolved commit, tree hash, and path filters. Query-time language filters narrow an indexed full-language scope. Equal trees can reuse scopes, rebased or force-moved heads require new indexes, and dirty worktrees are represented through explicit worktree overlays.

Code source layout detection is not limited to a top-level `src/` directory.
The indexer and import resolver also recognize real source under roots such as
`external_deps/`, `packages/`, `modules/`, `plugins/`, `extensions/`,
`Sources/`, and `lib/`, including nested JVM roots like
`modules/<name>/src/main/java`. When the registered scope covers the whole
repository, the Git tree decides which directories are source evidence:
tracked `.cloudbuild/`, `.cid/`, `.build_config/`, `build/`, `dist/`,
`vendor/`, and `third_party/` paths are eligible instead of being rejected by
name. File-level safeguards still skip binary/media assets and `*.jsonl`
dataset dumps unless an explicit path filter opts in. Dirty worktree overlays
still use Git status for untracked files and do not recursively expand
untracked broad dependency/cache/build directories unless an explicit path
filter opts in.

Non-Git source directories have no tracked tree authority, so their default scan
is whitelist based: supported source/config/docs files at the root and
source-like roots such as `src/`, `include/`, `lib/`, `Sources/`, `packages/`,
`modules/`, `plugins/`, `extensions/`, `docs/`, and `config/` are eligible.
`build/`, `dist/`, `target/`, `node_modules/`, `vendor/`, `third_party/`,
cache, virtualenv, and coverage directories are skipped by default and scanned
only when an explicit `--path` opts in. For non-Git sources, `HEAD` or any other
ref selector resolves to the current filesystem synthetic snapshot, and full,
incremental, and worktree-overlay modes share filesystem fingerprint semantics.

For example, a mixed-layout repository can register
`--path external_deps/python_sdk`,
`--path plugins/example.com/nonstandard/session`, or
`--path modules/payment/src/main/java` to index those authorized source trees.
If a registration is intentionally narrowed to `--path src`, paths under
`vendor/pkg`, `third_party/pkg`, or `build/` remain outside that registered
scope until the user widens the path filters.

## Command/API Entry Points

Narrow query kinds include `symbol`, `definition`, `references`, `callers`, `callees`, `imports`, and `sbom`. `--kind hybrid` searches symbols, definitions, references, imports, calls, and chunks together. `--kind sbom` searches dependency inventory facts extracted at index time from Cargo, npm, Go, Python, Maven effective `pom.xml`/BOM, Gradle, and Conan manifest or lock files; it is local inventory, not package-manager execution, transitive resolution, vulnerability analysis, or license compliance. Import resolution covers same-repository local import/use/module edges for the parser-supported languages, including JavaScript/JSX, Kotlin, Scala, C#, PHP, Rust, and Swift; package-manager or SDK imports without authorized indexed source remain unresolved edge metadata rather than parser degradation. Call-graph retrieval normalizes cross-language targets: C/C++ calls, Go cgo `C.*` calls, and Rust FFI/bindings paths resolve to C/C++ symbols in the same repository; when a header declaration, FFI scoped declaration, and implementation share a leaf name, the unique implementation is preferred as the resolved call target, and signature-only declarations do not block later implementation candidates. `C.*` leaf fallback is limited to Go cgo files, and call targets only resolve to callable symbols. Ordinary namespace calls are not collapsed to leaf names, so `module::connect` or `module::sys::connect` is not treated as an FFI alias for `connect`; resolved FFI calls keep the original scoped hint so both `rk_c_decode` and `ffi::rk_c_decode` queries can match the call edge.

To look up a Rust inherent method, run `repo query core --kind definition --query 'lang:rust Cache::new' --ref <commit> --format json`, or use `--kind symbol`. For a `type_owner` result, the symbol ID and byte range belong to the method. `edge_target_hint` gives the type spelling. `edge_resolution_state=resolved` confirms the indexed type declaration. Other states only establish the method on the written `impl`. Narrow the path to distinguish modules. Query the caller separately before reporting a call. The two-part form also supports enum variants such as `Phase::Waiting`.

Rust enum variants and C/C++ enumerators are indexed as structured `enum_member` symbols under their enum owner, so `--kind symbol` and `--kind definition` can resolve identities such as `Color.Red` or `Direction.kForward` without relying on text fallback. Other language enum-case forms should be added language by language with parser fixtures before they are treated as structured enum-member coverage.

`repo feature-flags` is a separate read-only entry point for enumerating or filtering configuration-driven feature-flag graph facts in an indexed scope. It returns flags grouped with configuration sources and `defines_config`, `reads_config`, and `guards_code` relationships instead of adding feature flags as a normal `repo query --kind` value.

`repo framework` is the corresponding independent graph view for Angular and Vue component/template semantics. Angular extraction records component, directive, pipe, template, input, and output nodes from decorators and HTML templates. Vue single-file components retain their ordinary TypeScript/JavaScript symbols and imports while also recording props, emits, models, slots, template variables, and control-flow nodes. Typed edges cover template ownership, declarations, component rendering, input binding, output handling, reads/writes, directive use, and slot provision. Repeatable `--framework`, `--kind`, and `--path` filters are pushed into bounded storage queries; the response returns graph nodes and edges with explicit truncation rather than folding these facts into a normal `repo query --kind` result.

Framework facts are derived state inside the same durable repository snapshot and publication fence as the ordinary code graph. Indexing caps framework nodes and edges per file, query-time target resolution is bounded, and external packages or components outside the authorized indexed scope remain unresolved metadata. A database upgraded from an index written before framework facts existed creates the additive tables and marks legacy code scopes stale; run a normal full `repo index` to rebuild them before requiring fresh framework results.

General configuration and documentation files enter the same code graph rather than a separate documentation index. `.conf` reuses the INI/key-value surface and emits section, config, and boolean feature-flag facts; Markdown emits heading symbols and writes local inline links, image links, and reference link definitions as import facts; JSON emits stable dot-separated configuration paths with arrays normalized to `[]`. These files also keep file-level chunks so body text, config values, and local partial-parse content remain reachable through `hybrid` and BM25 retrieval.

## Degradation and Diagnostics

Unsupported, invalid UTF-8, binary, or oversized files degrade to text-only chunks. Syntax trees with unrecoverable error nodes are indexed as partial and record file diagnostics; C/C++ macro-heavy files may remain parsed when errors are isolated to macro expansions, bounded preprocessor directives, or decorator-bearing declarations and reliable symbols, references, or imports are still extracted. Missing external dependency source is exposed as unresolved edge coverage metadata, not `degraded_reason`. Source fallback candidate-path, candidate-file, materialized-byte, or line-length budget issues degrade only query-time exact-text fallback; responses keep `degraded_reason` while existing structured hits remain usable.

## Related Architecture Chapters

- [Source Scope Model](../03-architecture-specs/04-source-scope-model.md)
- [Tree-sitter Extraction and Incremental Indexing](../03-architecture-specs/12-tree-sitter-extraction-and-incremental-indexing.md)
- [Code Retrieval Ranking and Impact Analysis](../03-architecture-specs/13-code-retrieval-ranking-and-impact-analysis.md)

---

Navigation: Previous: [7. Multimodal Evidence Capability](07-multimodal-evidence-capability.md) | Next: [9. Code Graph Competitive Features](09-code-graph-competitive-features.md)
