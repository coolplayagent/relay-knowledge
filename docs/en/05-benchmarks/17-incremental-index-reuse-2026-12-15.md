# Historical Copy and Derived Index Rebuilds (2026-12-15)

[English](17-incremental-index-reuse-2026-12-15.md) | [中文](../../zh/05-benchmarks/17-incremental-index-reuse-2026-12-15.md)

The [December 14 report](15-code-index-build-performance-2026-12-14.md) attributed 76.6% of the incremental worker time to applying the delta and rebuilding calls and their search documents. With the same 30 files changing, these phases took **19.723 s before and 13.867 s after**, a reduction of 29.7%. Elapsed time for the command fell 25.0%. The new binary finished first in all six project pairs.

## Paired incremental runs

| Metric (seconds) | Project before | Project after | Change | Generated before | Generated after | Change |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Command time | 25.650 | 19.225 | -25.0% | 3.865 | 3.575 | -7.5% |
| Worker `workflow` | 25.387 | 18.999 | -25.2% | 3.751 | 3.467 | -7.6% |
| Base checks, copy and delta writes `incremental_apply` | 10.477 | 7.514 | -28.3% | 1.396 | 1.201 | -14.0% |
| Call and search rebuild `calls_and_search` | 9.297 | 6.317 | -32.1% | 0.984 | 0.954 | -3.1% |
| Sum of the two phases | 19.723 | 13.867 | -29.7% | 2.387 | 2.152 | -9.8% |
| Reference groups `reference_groups` | 3.455 | 2.781 | -19.5% | 0.209 | 0.122 | -41.6% |
| User and system CPU time | 24.220 | 18.225 | -24.8% | 4.035 | 3.695 | -8.4% |

Each entry is a median over 6 project pairs or 18 generated pairs. We added the two phases within each run and also divided their sum by that run's `workflow` time. The median share went from 77.6% to 72.8% on the project. The earlier 76.6% came from a separate series. We calculated changes before rounding. Reference grouping has its own timer and is excluded from that share.

The project pairs below use seconds. Each command started with its own copy of a single closed historical database. Within each pair, savings ranged from 4.976 to 6.622 seconds for the two phases and from 5.22 to 7.16 seconds for the whole command.

| Pair | First run | Two phases before | Two phases after | Command before | Command after |
| --- | --- | ---: | ---: | ---: | ---: |
| 1 | Before | 19.312 | 14.336 | 25.060 | 19.840 |
| 2 | After | 20.238 | 14.906 | 26.400 | 21.100 |
| 3 | Before | 19.960 | 13.872 | 25.830 | 19.120 |
| 4 | After | 20.242 | 13.620 | 26.080 | 18.920 |
| 5 | Before | 18.890 | 13.479 | 24.700 | 18.760 |
| 6 | After | 19.486 | 13.861 | 25.470 | 19.330 |

Median peak RSS on the project changed from 626.0 to 621.8 MiB. Reported filesystem output changed from 1,880 to 1,761 MiB. This estimate uses 512 bytes per Linux `time` output block and can differ from physical device writes.

Git snapshot times varied on the generated repository. We extended the initial 6 pairs to 18 and retained all runs. Elapsed time fell in 15 pairs, the two-phase sum in 17 and CPU time in 18. Median peak RSS changed from 264.2 to 265.6 MiB.

## Timing the historical copy

`incremental_apply` includes baseline checks and delta writes. We ran six additional project pairs to isolate the copy. A separate process queried `code_repository_incremental_clone_progress` by target scope over a read-only SQLite connection, waiting 2 ms between reads. It recorded the first observation of `tables`, `search` and `clone_complete` with a monotonic clock. The table phase includes affected-path registration. Both phases include validation and checkpoint commits. These approximate medians are computed separately and are subject to polling and scheduling delays. We kept these runs separate from the main sample.

| Phase in seconds | Before | After | Change |
| --- | ---: | ---: | ---: |
| Fact tables | 4.986 | 3.997 | -19.8% |
| Full text and owners | 4.712 | 2.969 | -37.0% |
| Historical copy | 9.699 | 6.969 | -28.1% |

All three times decreased in all six pairs. Each run scanned 483,746 table rows and 313,790 search owners. It wrote 232,636 table rows, 60,078 full-text documents and the same number of owners. The final clone page ordinal increased from 124 to 149. The 25 extra pages verified reference, call, group and search owner positions in 6, 6, 3 and 10 pages respectively. The historical checkpoint's 236,717 committed facts allowed up to 40 additional verification pages.

During these same runs the observer also read `code_repository_reference_search_progress`. It recorded the first observations of `cleanup` and `build`, then the disappearance of the progress row. Both intervals include commits. The final row uses the worker's `reference_groups` timing.

| Reference grouping in seconds | Before | After | Change |
| --- | ---: | ---: | ---: |
| Cleanup and discovery | 2.275 | 1.116 | -51.0% |
| Build documents and owners in group ID order | 1.116 | 1.697 | +52.1% |
| Worker time for all reference grouping | 3.368 | 2.784 | -17.3% |

In all six pairs, building the documents took longer and grouping overall was faster. We tracked SQLite's write-ahead log (WAL) in two more pairs. In both pairs the database writeback shifted from discovery page 5 to build page 4, affecting the time attributed to each stage. WAL thresholds and transaction budgets stayed the same.

To isolate the cost before commits we alternated the two discovery upserts on the same project copy using Python and SQLite 3.46.1. Both variants then built documents in group ID order. Each run used one transaction, checked matching group and document digests, then rolled back. Across six pairs the median process CPU time for the upserts fell from 1.621 to 0.996 seconds. Admission, full-text insertion and ownership writes for the build rose from 1.208 to 1.307 seconds combined. This diagnostic excluded discovery admission and all commits, so its times cannot be subtracted directly from command timings.

## What changed

The worker scans a scope index in bounded steps to prove its rowids form a consecutive interval. It reads references in storage order, sorts each admitted page by file and source position, and writes it to the target. This preserves file locality for the subsequent caller lookup. The same proof bounds reads of call facts, reference groups and full-text owners. If the target has no previous reference documents, discovery can also aggregate adjacent rows in storage order. Each group retains its smallest reference ID and total occurrence count across pages. Gaps or narrow budgets keep the logical key order. The [indexing specification](../03-architecture-specs/12-tree-sitter-extraction-and-incremental-indexing.md) describes admission and replay.

## Update strategies with an existing index

These medians use the six blocks that exercised both strategies. Each block ran full and incremental commands with both binaries, always restoring the same historical home. Elapsed time and CPU time are in seconds. The additional twelve generated pairs only exercised incremental updates and are excluded from this table.

| Input | Full before | Full after | Incremental after | Files parsed, full → incremental | CPU, full → incremental |
| --- | ---: | ---: | ---: | ---: | ---: |
| Project | 22.015 | 20.590 | 19.225 | 2096 → 30 | 33.110 → 18.225 |
| Generated | 2.935 | 2.730 | 3.590 | 128 → 64 | 3.810 → 3.730 |

With only 30 project files to parse, the new incremental run finished first in all six blocks. Relative to a full rebuild with the same binary it used 6.6% less elapsed time and 45.0% less CPU time. Peak RSS rose by 3.6% and filesystem output by 9.7%. Full rebuilds also benefited from the change to reference grouping. That stage took 3.745 s before and 2.654 s after.

Half the generated files changed. Incremental updates with the new binary took 3.590 s, 31.5% longer than a full rebuild. They used 2.1% less CPU time and produced 2.07 times the filesystem output. Default full rebuilds finished first in all six generated blocks. The CLI keeps the same default.

## Shuffled reference layout

In a separate copy of the project history we reassigned consecutive rowids to 167,860 references in reference-ID order. The fact and full-text checksums stayed the same. Contiguous runs of references for the same file increased from 1,961 to 167,631. Copying that order directly caused frequent caller-cache misses. The final writer sorts only the admitted page by path, start byte and reference ID, preserving the source cursor order.

Across eight pairs, median call and search time changed from 9.152 to 8.926 s. Command time changed from 25.585 to 23.270 s and the new binary finished first in 7 pairs. The two phases together took 11.9% less time. The separate grouping phase rose from 3.531 s to 3.646 s, an increase of 3.3%. Median CPU time changed from 24.345 to 22.095 s. The elapsed ranges were 24.56 to 30.10 s before and 22.10 to 34.51 s after. We retained all runs and kept this synthetic layout separate from the unmodified project sample.

## Evidence and recovery

Every command had to complete its checkpoint and succeed in the expected task mode. The commit, scope, status, counters and incremental receipt were checked against the requested input. Project status remained `fresh` with three degraded files and the existing readiness reasons `degraded` and `incomplete_content`. The status of `member_headers.h` remained `partial`, and both `swift_tags.scm` and `windows_storage.ps1` remained `text_only`. The generated repository stayed ready.

We kept the first pair from each comparison. Sorted checksums covered files, symbols, references, imports, calls, chunks, configuration evidence, diagnostics, grouped references and their manifests, full-text content and ownership. For like-for-like updates the old and new logical rows matched exactly, excluding physical search rowids and timestamps. We joined every metadata owner to its FTS row by rowid, scope, kind, ID and path. Six FTS queries per input also matched in BM25 scores and order with document kind, ID and path as tie breakers. The project queries included `snapshot`, `"source scope"`, `incremental`, `"clone" OR "projection"`, `"reference" AND "search"` and `index*`. The historical fact and search checksums were unchanged.

We compared 48 pairs of CLI queries, each capped at 20 results. The 534 returned items per binary, their order, query request, scope, freshness and degradation details all matched. We excluded the checkpoint update timestamp and request instrumentation. Queries covered definitions, references, callers, callees, symbols, imports and hybrid retrieval.

| Target | References | Calls | Reference groups | FTS rows and owners |
| --- | ---: | ---: | ---: | ---: |
| Project | 168,372 | 167,595 | 80,195 | 314,673 |
| Generated | 40,961 | 40,961 | 2,049 | 49,669 |

A full rebuild creates new snapshot IDs. Historical reuse keeps unchanged IDs. The cross-mode check compared file paths, source ranges and canonical symbols, including IDs embedded in owner records and chunk documents. It checked that each search record joined its source fact and that summed group occurrences equalled the reference count.

Two further checks exercised different layouts of the historical database.

- In a copy of the generated history, we moved one interior row outside each of the reference, call and group intervals. We also moved one FTS row together with its metadata. SQLite and FTS integrity checks passed. Both binaries updated this sparse layout and produced the same target checksums as the original continuous layout.
- We ran each binary on both single-database and partitioned storage. We modified 64 files, then added, removed and renamed files, then removed another file and edited two. The three updates parsed 64, 3 and 2 files. Each reused the previous commit and retained the initial snapshot. Facts, FTS documents, owners and BM25 results matched across all four configurations for all four snapshots.

We also saved five consistent SQLite backups of a running project task. The copies captured the reference proof, reference copy, FTS copy, discovery proof and grouped discovery. We expired only each test copy's lease. The same task advanced from attempt 1 to 2 and publication generation 2 to 3. The next observed page followed the saved ordinal. All five published the same logical data as the uninterrupted run. A new worker also completed three legacy keyset backups. The older binary rejected each of the three new cursor shapes tested without publishing. Follow the [rollback guidance](../03-architecture-specs/19-installation-release-and-upgrade.md) before switching workers.

After publication by the new binary, we opened copies of both repositories with the older binary. Status and readiness matched. The two binaries returned the same 199 items across 18 query pairs.

The fast `code_index_persistence_performance_suite` checks page locality on ordered and interleaved input, compound-key seeks, bounded rowid plans and merge counts after rollback. These assertions catch regressions independently of machine speed.

We ran the three CI indexing fixtures using the [performance evaluation instructions](https://github.com/coolplayagent/relay-knowledge/blob/v1.2.1/tools/self_iteration/README.md). All 115 checks and 29 cases passed. The 73 persistence tests took 12.423 seconds against a 30-second budget. SQLite reported write errors during an earlier run when the temporary directory was near the user quota. Reruns passed with a separate disk directory and with the default temporary directory after cleaning up test copies.

Unit tests also check that the first fallback page ends on the expected logical key. The FTS test changes the last document's path after a page commits. Resume must reject the mismatch, leave the checkpoint intact and finish the copy once ownership is restored. A separate test uses multibyte text to check the page budget. The page commits when the document, owner and resume cursor fit exactly. With one byte less, neither target table receives a row and clone progress stays unchanged.

## Reproduction

The baseline binary was built at `2a81a5e37bd2105a3b347b8f110de24920cb073c`. Both builds used `cargo build --locked --release --bin relay-knowledge`, Rust 1.99.0 and the bundled SQLite on Linux x86-64 with an Intel Core Ultra 9 285H. We used CPUs 0 through 5 on a shared host. Each comparison alternated which executable ran first. Each new home was copied before timing, including any WAL and SHM files. Timing ended when the CLI exited. Status checks, comparison queries and the separate recovery experiments ran outside that interval.

The project input is `src/relay_knowledge` at the two commits below. The [generated workload](15-code-index-build-performance-2026-12-14.md) has 128 Rust files, 16 targets per file and 320 calls per caller, plus one final call. The first 64 files change the first target expression from `value ^ 0` to `value ^ 70`. Its Git trees were `0ae346692ff287fffb4a685a7e7d120f699acd6c` and `eb68ef9c700c1d828697a7b761f2b92f9204d12c`.

Run the Bash example at the project root on Linux with `git`, `jq`, `taskset` and GNU `time` available. It expects CPUs 0 through 5 to be usable and both commits to exist locally. Set `OLD_BINARY` and `NEW_BINARY` to the two release executables and `TMPDIR` to a volume with at least 16 GiB free. The example keeps the seed, the first four result databases and every JSON and timing record. It prints the combined median in milliseconds, the median share as a percentage and the command median in seconds.

```bash
set -euo pipefail
old="$(realpath "$OLD_BINARY")"
new="$(realpath "$NEW_BINARY")"
base=0271f5e30ad7086ce9fadd04436f558645c598e4
head=6b5dc0860a850b4a6d59243a935fb87a7118399a
work="$(mktemp -d -p "${TMPDIR:-/tmp}" relay-bench.XXXXXXXX)"
echo "$work"
export RELAY_KNOWLEDGE_SEMANTIC_BACKEND=local RELAY_KNOWLEDGE_VECTOR_BACKEND=local
export RELAY_KNOWLEDGE_HOME="$work/seed"
"$old" repo register "$PWD" --alias code --path src/relay_knowledge --format json >/dev/null
"$old" repo index code --ref "$base" --format json >"$work/base.json"
jq -e '.task.state == "succeeded" and .checkpoint.state == "completed"' "$work/base.json"

run_index() (
  tag="$1"
  binary="$2"
  shift 2
  export RELAY_KNOWLEDGE_HOME="$work/$tag"
  cp -a "$work/seed" "$RELAY_KNOWLEDGE_HOME"
  taskset --cpu-list 0-5 /usr/bin/time -f '%e %U %S %M %I %O' -o "$work/$tag.time" \
    "$binary" repo index code --ref "$head" "$@" --format json >"$work/$tag.json"
  "$binary" repo status code --expect-commit "$head" --format json >"$work/$tag.status.json"
  jq -e --arg head "$head" '.task.state == "succeeded" and .checkpoint.state == "completed"
    and .summary.resolved_commit_sha == $head
    and .summary.source_scope == .checkpoint.source_scope
    and .summary.source_scope == .scope.scope_id
    and .summary.reference_count == .checkpoint.committed_reference_count' "$work/$tag.json"
  jq -e --arg head "$head" '.status.state == "fresh"
    and .status.last_indexed_commit == $head and .status.stale == false
    and .status.indexed_file_count == 2096 and .status.reference_count == 168372
    and .status.content_integrity.degraded_file_count == 3
    and (.readiness.reasons | sort) == ["degraded", "incomplete_content"]' "$work/$tag.status.json"
  if [[ "$tag" == *-incremental-* ]]
  then
    jq -e --arg base "$base" '.task.mode.incremental.base_ref == $base
      and .checkpoint.incremental_summary.task_id == .task.task_id
      and .checkpoint.incremental_summary.parsed_file_count == 30
      and .checkpoint.incremental_summary.blob_read_count == 30' "$work/$tag.json"
  else
    jq -e '.task.mode == "full"' "$work/$tag.json"
  fi
  jq '{mode: .task.mode, ms: .summary.progress.phase_timings_ms}' "$work/$tag.json"
  if [[ "$tag" != 1-* ]]
  then
    rm -rf -- "$work/$tag"
  fi
)
for pair in 1 2 3 4 5 6
do
  order=(old new)
  if (( pair % 2 == 0 ))
  then
    order=(new old)
  fi
  modes=(incremental full)
  if (( pair == 2 || pair == 3 || pair == 6 ))
  then
    modes=(full incremental)
  fi
  for mode in "${modes[@]}"
  do
    args=()
    if [[ "$mode" == incremental ]]
    then
      args=(--reuse-historical)
    fi
    for side in "${order[@]}"
    do
      run_index "$pair-$mode-$side" "${!side}" "${args[@]}"
    done
  done
done
for side in old new
do
  jq -s --arg side "$side" '
    def median: sort as $a | length as $n |
      ($a[(($n-1)/2|floor)] + $a[($n/2|floor)]) / 2;
    map(.summary.progress.phase_timings_ms) | {
      binary: $side,
      pairs: length,
      combined_ms: (map(.incremental_apply + .calls_and_search) | median),
      workflow_share_pct: (map(100 * (.incremental_apply + .calls_and_search)
                               / .workflow) | median)
    }' "$work"/*-incremental-"$side".json
  awk '{print $1}' "$work"/*-incremental-"$side".time | jq -s '
    sort as $a | length as $n |
    {elapsed_s: (($a[(($n-1)/2|floor)] + $a[($n/2|floor)]) / 2)}'
done
```
