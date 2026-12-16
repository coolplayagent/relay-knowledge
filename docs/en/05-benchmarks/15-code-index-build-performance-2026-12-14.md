# Code Index Build Times and Incremental Updates (2026-12-14)

[English](15-code-index-build-performance-2026-12-14.md) | [中文](../../zh/05-benchmarks/15-code-index-build-performance-2026-12-14.md)

On fixed commits, median cold index time fell by 15.4% for the project source and 37.6% for the mixed directory. With historical reuse, incremental time fell by 48.4% for a 30-file project change and 71.5% for 64 changed generated files. Reusing history still requires copying unchanged facts and rebuilding the projections for the target snapshot. With the same historical database, a full rebuild was faster on both of these inputs. Reusing the same published commit at a matching fact version took about 0.155 seconds.

The [historical copy and rebuild follow-up](17-incremental-index-reuse-2026-12-15.md) repeats the comparison with a common historical database and tests lease takeover.

## End-to-end results

The first ten rows start with empty databases. The optimized binary was faster in all 78 build pairs across the first twelve rows. The last row measures reuse of the same published commit. Each time is a median with the minimum and maximum in parentheses. Time change compares the two medians. Negative values indicate a shorter run. Faster runs count strictly faster pairs. The final columns show median CPU time and median peak resident memory for the two builds.

| Input | Pairs | Before (s) | After (s) | Time change | Faster runs | CPU (s) | Peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust, 2,093 files | 6 | 21.050 (20.81–21.89) | 17.960 (17.60–18.61) | -14.7% | 6 | 40.61 → 37.62 | 745 → 726 |
| Python, 360 files | 6 | 4.570 (4.44–4.86) | 3.975 (3.89–4.13) | -13.0% | 6 | 10.19 → 9.79 | 318 → 311 |
| Project source, 2,096 files | 6 | 21.260 (20.92–21.34) | 17.980 (17.16–18.27) | -15.4% | 6 | 40.78 → 37.69 | 754 → 734 |
| Mixed, 1,550 files | 6 | 21.745 (21.28–22.04) | 13.560 (12.95–13.82) | -37.6% | 6 | 32.63 → 25.24 | 916 → 834 |
| Markdown, 4,618 files | 12 | 16.745 (16.21–17.10) | 13.940 (13.54–14.09) | -16.8% | 12 | 65.76 → 62.61 | 1112 → 784 |
| 257 calls | 4 | 0.950 (0.92–1.00) | 0.760 (0.70–0.82) | -20.0% | 4 | 1.07 → 0.99 | 64 → 67 |
| 40,961 calls | 6 | 3.105 (3.02–3.27) | 2.680 (2.58–2.77) | -13.7% | 6 | 4.72 → 4.40 | 196 → 185 |
| 163,841 calls | 4 | 11.645 (11.33–11.87) | 10.415 (9.98–10.82) | -10.6% | 4 | 19.57 → 18.97 | 710 → 691 |
| 9,000 calls in one file | 4 | 2.640 (2.50–2.76) | 2.480 (2.39–2.50) | -6.1% | 4 | 2.39 → 2.42 | 132 → 131 |
| 65,536 headings | 12 | 8.825 (8.57–9.05) | 5.270 (5.09–5.57) | -40.3% | 12 | 10.50 → 7.04 | 733 → 592 |
| Project delta, 30 files | 6 | 47.840 (46.88–49.49) | 24.700 (23.97–25.82) | -48.4% | 6 | 46.80 → 24.39 | 704 → 609 |
| Generated delta, 64 files | 6 | 14.300 (13.59–15.04) | 4.070 (3.84–4.22) | -71.5% | 6 | 13.78 → 4.72 | 279 → 264 |
| Published project commit | 6 | 0.215 (0.18–0.23) | 0.155 (0.13–0.18) | -27.9% | 6 | 0.16 → 0.15 | 39 → 44 |

## Main time costs

These are per-column medians in seconds from [`summary.progress.phase_timings_ms`](../02-capabilities/08-code-repository-basics.md) in each optimized run. Full builds count parsing and writing once where they overlap. Incremental parsing occurs during snapshot preparation. Group and call times include the respective full-text documents. Worker time runs from just after claim through maintenance. It also covers work such as checkpoint checks, lease renewal and catalog handoff. The individual medians are not additive.

| Input | Worker total | Snapshot | Parse and write | Apply delta | Reference groups | Calls | Other finalization | Business | Software | Maintenance |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Project source | 17.718 | 0.049 | 5.152 | 0.000 | 3.566 | 5.995 | 1.808 | 0.029 | 0.774 | 0.162 |
| Project delta | 24.377 | 0.394 | 0.000 | 10.230 | 3.340 | 8.399 | 1.006 | 0.030 | 0.832 | 0.046 |
| Mixed | 13.171 | 0.170 | 7.649 | 0.000 | 0.492 | 0.720 | 2.433 | 0.071 | 1.082 | 0.361 |
| Rust only | 17.686 | 0.081 | 5.095 | 0.000 | 3.628 | 5.935 | 1.845 | 0.021 | 0.707 | 0.170 |
| Python only | 3.824 | 0.030 | 1.360 | 0.000 | 0.481 | 0.754 | 0.464 | 0.021 | 0.269 | 0.336 |
| Markdown | 13.591 | 0.143 | 7.740 | 0.000 | 0.011 | 0.001 | 1.107 | 0.024 | 4.363 | 0.070 |
| 40,961 calls | 2.546 | 0.018 | 0.739 | 0.000 | 0.187 | 0.869 | 0.353 | 0.021 | 0.060 | 0.184 |
| 64-file delta | 3.869 | 0.421 | 0.000 | 1.635 | 0.201 | 0.968 | 0.313 | 0.022 | 0.054 | 0.175 |
| 65,536 headings | 5.074 | 0.019 | 1.391 | 0.000 | 0.014 | 0.002 | 0.322 | 0.021 | 2.829 | 0.423 |

We divided the relevant stage times by `workflow` in each run, then took the median share across runs.

- For a cold project build, calls, reference groups and their full-text documents accounted for 54.4%. In the 30-file incremental update, applying the delta and rebuilding calls and their search documents accounted for 76.6%.
- For the mixed directory, parsing and writing took 58.3%. Check the number of symbols and their search documents first for similar inputs.
- For Markdown, parsing and writing took 57.3% and software graph publication took 32.1%. The software graph share reached 55.9% in the generated heading workload.

### Inside the stages

Separate instrumented release builds sampled monotonic time inside batch writes, finalization transactions, full-text insertion, historical copying and software graph projection. The numbers below are medians of three independent measurements for each input. Instrumentation and run variation affect these values. The parent stages above already include their substeps.

- For **project source**, building call edges and their search documents took 6.06 seconds, down from 7.53 seconds. Edge generation took 2.49 seconds, full-text documents and ownership took 2.61 seconds, and commit took 0.97 seconds. Reference group discovery took 2.49 seconds and building the corresponding documents took 1.13 seconds, both including their commits.
- The **project update** parsed only 30 files again. Copying and verifying historical data still cost 10.44 seconds, including 5.21 seconds of full-text work. The time to build call edges and search documents for the target fell from 12.88 to 8.67 seconds. Baseline size and total call volume still drive much of the cost.
- For the **mixed input**, writing 166,571 symbols took 4.75 seconds, including 3.42 seconds for full-text search. Type ownership continuation steps fell from 651 to 21. Type ownership and call target resolution together fell from 2.71 to 0.61 seconds.
- Parsing the **document collection** took 6.45 seconds in total. Chunk writes with their search documents took 3.93 seconds. These activities overlap. Creating and persisting ontology entities and statements took 2.24 seconds before the phase commit.

For references and calls, a scoped density check selects bounded rowid windows inside the transaction. A gap selects scoped primary-key pages instead. Caller ranges are cached per file, with exact lookups on overlap or overflow. Call documents are projected in bounded batches. All bulk full-text writes check that the entire batch fits in the remaining consecutive rowid space before writing, then verify the inserted counts and ownership. Reference groups accumulate occurrences across pages while keeping established identifiers stable.

## Full and incremental updates with an existing index

The first table times empty databases and historical reuse separately. A second experiment started both update strategies from the same published base. After closing all connections we copied the database, WAL and SHM to isolated homes. We ran the optimized binary alone with and without `--reuse-historical` on the same target commit. Six pairs per input alternated the order, checking `task.mode`, target scope, reference totals and parsed file counts. Copying the test directories was outside the timer. Full builds finished first in every pair on both inputs.

| Input | Full (s) | Incremental (s) | Files parsed | CPU (s) | Peak MiB | Filesystem output (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Project source | 19.045 | 25.055 | 2,096 → 30 | 38.59 → 24.48 | 637 → 609 | 1,695 → 1,880 |
| Generated source | 2.745 | 4.045 | 128 → 64 | 4.59 → 4.70 | 214 → 264 | 85 → 177 |

Filesystem output estimates multiply Linux `/usr/bin/time` field `%O` by 512 bytes. Physical writes at the storage device can differ. In the separate before-and-after trials the project incremental median fell from 4,676 to 2,113 MiB of filesystem output.

For this project input the default full build minimized elapsed time. Historical reuse saved CPU and Git blob reads. Half of the generated files changed, and reuse cost both more time and more CPU. The result depends on parser cost, the share of changed files and the size of the base. When the fact version and commit already match, check readiness with `repo status` and reuse the published snapshot.

## Many configuration keys on one line

A Java field declaration can define many string constants. Previously, each record searched backwards for the line break and an adjacent configuration annotation. Later variables on a wide line rescanned longer prefixes. Each lookup now finds the line start by binary search over the existing on-demand line index. Each input caches only the domain and hot-reload evidence from the two most recently used lines, including negative results. Alternating declaration and declarator lookups can hit both entries. The same rules apply at file, line and annotation limits.

A separate experiment ran three release builds in all six orders for each input. The intermediate build includes the other indexing optimizations and the original annotation lookup. All values are median seconds. The first three columns measure elapsed time from CLI startup through index publication. The final two columns use the corresponding parse and write stage from those runs.

| Input | Initial | Intermediate | Final | Parse and write, intermediate | Parse and write, final |
| --- | ---: | ---: | ---: | ---: | ---: |
| One line, 4,096 keys | 1.165 | 0.890 | 0.800 | 0.374 | 0.286 |
| One line, 8,192 keys | 1.825 | 1.565 | 1.255 | 0.839 | 0.507 |
| No annotation, 8,192 keys | 1.835 | 1.585 | 1.245 | 0.829 | 0.492 |
| One declarator per line, 8,192 keys | 1.530 | 1.320 | 1.280 | 0.554 | 0.558 |
| Separate declarations, 4,096 keys | 1.045 | 0.855 | 0.855 | 0.347 | 0.326 |
| Long comment, 4,096 keys | 3.045 | 2.810 | 0.810 | 2.306 | 0.284 |

Relative to the intermediate build, the 8,192-key single-line and long-comment workloads finished faster in all six runs. The two line-oriented workloads each improved in three pairs, with equal medians for separate declarations. Neither showed a consistent additional speedup.

Each trial indexed one Java file into an empty database. The class name ends in `Keys`. A `public static final String` field uses zero-based variable names and string values. The default annotation is `// @config domain=Routing hot-reload=true` immediately before the field. The long-comment workload inserts 127,008 spaces after the slash pair and space to amplify repeated reads. Separate declarations have a single comment before the first declaration and only the first key should inherit the annotation.

All 108 databases were checked. The intermediate and final builds matched on configuration facts, bindings, search content and ownership. Evidence from the initial and final builds agreed when compared by source position. One separate unoptimized run of the Rust test `java_registry_and_sdk_share_the_per_file_fact_budget` took 77.93 seconds on the intermediate build and 1.47 seconds on the final build. This test checks both sides of the shared per-file limit with 9,998 or 9,999 declarators and an SDK call. CLI times exclude this test.

The intermediate Rust source digest was `24458afa629fffb6d29e7990d36f0f206d59142de2dd0043d97329b692f09c2c` and the release binary SHA-256 was `2f7f5814b08fb5e1f039d373f257e7887a43f5799e9376c368ae9ba61441d170`.

## Memory during software graph publication

The 4,618 Markdown documents showed another rise in resident memory after publication. The leased task had persisted the entities, statements, dependencies and diagnostics. Indexing then loaded the full result to consume only its status. Indexing and publication recovery now use the same phase transactions, lease checks and catalog handoff as before. The final snapshot reads the scoped status and checks repository identity and freshness. Explicit full requests still retrieve the details.

A separate experiment ran three intermediate builds in all six possible orders on each input. The table shows medians. The first build already included the call and heading optimizations. The end-to-end results already account for the gains below.

| Input and measure | Full readback | Status readback | With fewer validation allocations |
| --- | ---: | ---: | ---: |
| Markdown time (s) | 14.915 | 14.000 | 13.945 |
| Markdown peak (MiB) | 1,222 | 822 | 776 |
| 65,536 headings (s) | 6.210 | 5.315 | 5.220 |
| 65,536 headings peak (MiB) | 729 | 600 | 592 |

The third build releases deduplication and path maps before validation, borrows entity keys and first scopes and allocates additional set nodes only for identities in multiple scopes. It also includes the whole-batch full-text rowid check. Relative to status readback alone, peak memory fell in all six Markdown pairs and five heading pairs. Elapsed time fell in only two and three pairs respectively, so the additional speedup was inconsistent.

For each workload, one set of three closed database copies was compared across all 13 `software_*` tables using row counts and `EXCEPT` in both directions, including status and diagnostics. The Markdown results matched on all 37,049 topics, 68,182 entities and 105,230 statements. The heading workload matched on all 65,536 topics, 65,793 entities and 131,328 statements.

### Memory on same-commit reuse

Median peak resident memory on same-commit reuse changed from 39.37 to 43.58 MiB. In 12 separate pairs we alternated the binaries on copies of the two closed indexes while sampling Linux `/proc/<pid>/status` and `smaps`. Near the peak, median resident pages mapped from the executable went from 20.08 to 23.98 MiB and anonymous resident memory went from 14.79 to 14.81 MiB. Most of the increase came from the executable mapping. Both builds reported zero Git object reads, parses and index writes on every run.

## Checks on paging and Git

Historical reuse validates the base, copies reusable facts, applies changes, resolves references and builds projections for the target. Each attempt shares an immutable delta, a digest compatible with the previous encoding and admitted partition boundaries. Records ordered by path support binary search. Each page still checks the attempt's lease and checkpoint in storage. Call IDs depend on the scope and reference groups depend on the resolved targets. Cloning validates their sources and finalization materializes those projections once for the new scope.

The new 64-file case exposed a boundary error. After checkpoint 8, the first 14,456 call rows measured 5,592,070 bytes. At three times that size plus 986 bytes for the old control records, the 16 MiB budget had 20 bytes left. The new cursor took 21 bytes, exceeding the limit by one. The order of primary keys varies by scope, so other trials could miss this boundary. A single scan now keeps a running summary and the longest prefix that fits the next checkpoint, including counter widths, cursor and phase. We reproduced the failure with the same repository path and commits. A copy of the closed failed database resumed at checkpoint 8. The same task succeeded on attempt 2, released the lease and passed readiness. All 99,338 search documents across both snapshots and their ownership metadata matched a fresh run of the fixed build.

A separate Git trace using `GIT_TRACE2_EVENT` covered historical base selection and indexing for the same 64 ordinary edits. Both diff checks read the old and new file modes from the bounded raw diff. Git invocations fell from 302 to 46, with per-path `ls-tree` calls falling from 256 to zero. The other 11 tree queries remained. Renames, submodules and ambiguous identities retain their existing checks. Parsing verified, prefetched edits uses the same worker bounds as a full build. The merge preserves diff order.

Two intermediate builds that differed only in how they waited for Git ran 24 paired trials on the same published commit. Median time from spawning the command through collecting its output fell from 129.7 ms to 80.9 ms. All 24 trials improved, with zero blobs read, files parsed or index writes. In three more pairs the 64-file incremental median changed from 4.28 s to 4.31 s. Those results show no consistent gain for long incremental builds from this change alone.

## Correctness and upgrades

We checked task success, completed checkpoints, commits and counts on every build. Reusing a published commit can return without a new task. After each CLI process exited, we copied the closed databases and their WAL and SHM files into isolated directories and audited the copies through read-only connections.

- File, symbol, reference and chunk counts matched the checkpoint. Group occurrence totals matched raw references, groups agreed with the manifest, and there was one call per call-shaped reference.
- Each full-text row matched its metadata by row ID, scope, document kind, record ID and path. Document counts agreed with the counts of symbols, calls, imports, reference groups and chunks.
- For one pair per input we compared multisets of files, diagnostics, symbols, references, calls, groups, manifests, imports, feature flags, configuration bindings, dependencies and non-chunk search content. We excluded scope-derived row identifiers, matched endpoints by canonical symbol, path and byte range, and matched configuration usages by source location and key. We also compared the incremental project result with the cold target including chunks and their text. All comparisons agreed.

The main trials covered 180 scopes across 156 databases with 25,459,812 full-text documents, 11,588,648 references and 11,501,576 calls. The separate strategy comparison covered 50 scopes across 26 databases with 9,097,071 full-text documents, 5,226,669 references and 5,207,283 calls. These totals include independent repetitions and historical snapshots. All 78 measured builds of the optimized binary reported timings. The stage sums fit within each worker total, and none of the 12 same-commit reuse runs returned earlier timings.

For seven pairs of databases with the same fact version, we sampled 16 queries per pair that returned distinct nonempty result sets. Up to 50 results per query were compared in BM25 order. The 112 rankings matched across 4,804 hits including record, path and score. Separate SHA-1 and SHA-256 Git repositories with Chinese names, spaces, permission changes, renames, deletions and additions matched their respective full builds.

Check task success and readiness separately. Project source retained 3 files with diagnostics, the mixed input retained 117 and the document set retained 9. These inputs reported `degraded` and `incomplete_content`. For the 30-file update, both builds reported 0 in `summary.degraded_file_count` for the current work, while `repo status` still reported 3 in `status.content_integrity.degraded_file_count`. Use that snapshot count together with `readiness.reasons` to assess the entire index. Rust-only, Python-only and generated inputs passed readiness checks. No unreadable files or directories were skipped.

The project target contains 20,058 symbols, 168,372 references, 167,595 calls and 80,195 reference groups. Chunk counts rose from 26,199 to 26,247. Search document counts rose from 314,625 to 314,673. All pre-existing file-level chunks remained. We corrected the spans of 40 clipped declarations and added 48 source windows. The mixed directory had 35 corrected chunks and 96 extra windows. We checked the exact UTF-8 bytes, line numbers and text of every changed chunk against the Git blobs. The change in document count can affect BM25 scores and ranking.

Long declarations keep their full symbol spans. A chunk covers only the text it retains. The file first spends its 64 supplemental windows on gaps outside declarations and then uses the remaining allowance for clipped tails. Each supplemental window holds at most 8,000 bytes and 200 lines. Some very large files can still lack excerpts for individual calls.

This persisted change requires `call-sites-v6` under the [fact version rules in Chinese](../../zh/05-benchmarks/08-code-index-fact-versioning.md). In an isolated upgrade test the new binary reported `invalid_scope` for a published older index at the same commit. One authorized full rebuild restored the source excerpt for a call at the end of a long function and passed readiness. An earlier historical baseline also triggered a full rebuild. The SQLite schema and encoding of durable delta digests are unchanged.

The [self-iteration performance checks](https://github.com/coolplayagent/relay-knowledge/blob/fca000905707f4915d2a3cad46475958ac828fc0/tools/self_iteration/README.md) exercise high call density, the per-file symbol cache, sparse intervals, full-text ownership, multi-page deltas and repeated configuration annotation lookups on wide lines. Loss of lease or changed delta content at the same target must reject the write and leave the checkpoint intact.

## Inputs and timing

Both binaries report 1.1.22. The starting point was build C in [A.14](14-call-site-accuracy-and-graph-retrieval-2026-12-14.md). The indexed source came from fixed commits. The binaries came from the workspaces before and after these changes. Paired trials alternate which binary goes first. Each starts in a separate empty runtime directory. Prebuilt release binaries ran serially on an Intel Core Ultra 9 285H, Linux x86-64 and Rust 1.99.0. The OS file cache stayed enabled. Other builds and tests ran separately. A cold run here means an empty database. Disk behavior following a reboot may differ. Each time includes CLI startup through publication. Registration, status checks, database audits and phase sampling ran separately. CPU seconds include user and system time. RSS is peak resident memory in MiB.

| Build | `src/**/*.rs` digest | Release binary SHA-256 |
| --- | --- | --- |
| A.14 C | 37c7eec244efad4490085e868b037923fc4828fef041a637cb4682f4849927c4 | 3324ffb8a85fe7b80d88c3de0e78daa987385ddaec3d69871d9ce9ccfcc40f5e |
| A.15 | dad66282ad1e264e444bc1ee691207b85f757d396f88bb0272ad285ae372f1fd | 3ad9cfbfdc8c99d54895098e3615c0e0ef7d41f67538304a670d00dc48964277 |

Source hashes use the sorted SHA-256 method in [A.13](13-snapshot-graph-retrieval-2026-12-13.md). Each run used the default limits of 512 files, 150,000 rows and 16 MiB per batch. All inputs came from committed Git content.

| Input | Selection |
| --- | --- |
| Rust | `src/relay_knowledge` at `6b5dc0860a850b4a6d59243a935fb87a7118399a` contains 2,096 files. The 2,093 Rust files alone retain their original paths and 15,151,777 bytes in tree `d18bd4b0326e7b127f3611eb1ff1705c5b337c54`. |
| Incremental | The same directory from `0271f5e30ad7086ce9fadd04436f558645c598e4` to the commit above. Each binary first built its own historical baseline. Incremental timing started with the second command. Repeating the same command against the published target is timed separately. |
| Mixed and Python | `sources/evidence` at `superpod` commit `5ca997df87f3e9762f39d227d45da972809f069f`. The mixed index contains 1,550 files, including 1,008 JSON files. The 360 Python files alone retain their original paths and 3,255,193 bytes in tree `73d60a121048824392be18a0bf730b93cb8b6e65`. |
| Documents | The 4,618 Markdown files under `knowledge` at the same commit, 65,116,957 bytes in tree `0c3bc928259c7b281a9a698da83abd20bed8acdc`. |
| Generated code | Each file has 16 targets and one caller making 2 or 320 calls in rotation. The final file has one extra call to a distinct target. A separate file with 9,000 callers of one target exceeds the per-file symbol cache. For a wider delta, change the first target in each of the first 64 files of the 128-file, 40,961-call repository from `value ^ 0` to `value ^ 70`, commit and run the same historical reuse command. |
| Dense headings | Generate 256 files named `docs/guide_NNN.md`, each containing 256 level-two headings named `Entry NNN item MMM`. Both indices run from 000 to 255, with one blank line following each heading. The tree is `92184ee54ac581ab559a477efff4a9913e7fe21f`. |

## Reproduction

Run this Bash example from the repository root. Each subshell gets an isolated home. To compare, point `binary` at the other saved executable and repeat at the same commits. Retain the time output and JSON until the checks are complete.

```bash
set -euo pipefail
cargo build --locked --release --bin relay-knowledge
binary="$PWD/target/release/relay-knowledge"
target=6b5dc0860a850b4a6d59243a935fb87a7118399a
base=0271f5e30ad7086ce9fadd04436f558645c598e4
export RELAY_KNOWLEDGE_SEMANTIC_BACKEND=local RELAY_KNOWLEDGE_VECTOR_BACKEND=local
(
  work="$(mktemp -d)"
  export RELAY_KNOWLEDGE_HOME="$work"
  echo "$RELAY_KNOWLEDGE_HOME"
  "$binary" repo register "$PWD" --alias code --path src/relay_knowledge --format json >/dev/null
  /usr/bin/time -f '%e %U %S %M %I %O' "$binary" repo index code --ref "$target" --format json >"$work/cold.json"
  jq '.summary.progress.phase_timings_ms // empty' "$work/cold.json"
  "$binary" repo status code --expect-commit "$target" --format json
)
(
  work="$(mktemp -d)"
  export RELAY_KNOWLEDGE_HOME="$work"
  echo "$RELAY_KNOWLEDGE_HOME"
  "$binary" repo register "$PWD" --alias code --path src/relay_knowledge --format json >/dev/null
  "$binary" repo index code --ref "$base" --format json |
    jq -e '.task.state == "succeeded" and .checkpoint.state == "completed"'
  for run in incremental warm
  do
    echo "$run"
    /usr/bin/time -f '%e %U %S %M %I %O' "$binary" repo index code --ref "$target" --reuse-historical --format json >"$work/$run.json"
    jq '.summary.progress.phase_timings_ms // empty' "$work/$run.json"
    "$binary" repo status code --expect-commit "$target" --format json
  done
)
```

Check `task.state`, `checkpoint.state`, commit, file counts and `readiness.reasons`. Reusing a published scope may return without a new task. Check its parse and write counters. When a service returns a pending task, include the time until that task publishes. For `invalid_scope` in production, see the [upgrade instructions](../03-architecture-specs/19-installation-release-and-upgrade.md) and rebuild within the authorized scope. A previous fact format cannot supply a valid incremental baseline.
