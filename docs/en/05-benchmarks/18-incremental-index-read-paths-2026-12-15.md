# Large Field Copies and Reference Group Rebuilds (2026-12-15)

[English](18-incremental-index-read-paths-2026-12-15.md) | [中文](../../zh/05-benchmarks/18-incremental-index-read-paths-2026-12-15.md)

Starting with a historical index created by 1.2.1, we updated 30 project files. The current build reduced median command time from **20.765 to 18.765 seconds**, a 9.6% improvement. It finished sooner in 11 of 12 pairs and used less CPU time in all 12. Median CPU time fell by 6.1% and median filesystem output by 3.0%.

Combined time for validating, copying and applying changes plus rebuilding calls and search documents fell from **15.003 to 13.665 seconds**, an 8.9% reduction. Reference grouping, measured separately, took 16.1% less time. The entire worker sped up more than the two phases combined, so their share rose from 72.7% to 74.0%. The [earlier 76.6%](15-code-index-build-performance-2026-12-14.md) and the [72.8% in the 1.2.1 comparison](17-incremental-index-reuse-2026-12-15.md) came from different conditions. Each series uses its own baseline.

For eight changes in 512 generated files, command time fell by 0.6%. When half of 128 generated files changed, command time rose by 3.4%. In a separate series that alternated inputs and run order, command time fell by 4.4% and 1.2% respectively. Gains depend on input size, layout and the fraction changed. Shared host load, caching and SQLite checkpoint timing affect individual runs.

We ran the same series before fixing a repeated WAL checkpoint after query index repair. In that series, project command time fell from 18.965 to 18.370 seconds (−3.1%), CPU time fell 4.8%, the combined phases fell 2.1% and reference grouping fell 12.3%. The 512-file command improved by 7.1% and the 128-file command was unchanged. Neither timed series needed query index repair. The tables below use the separate series after the fix.

## Incremental updates

| Median in seconds | Project 1.2.1 | Project current | Change | Generated 1.2.1 | Generated current | Change |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| CLI elapsed | 20.765 | 18.765 | -9.6% | 4.620 | 4.775 | +3.4% |
| `workflow` | 20.481 | 18.478 | -9.8% | 4.378 | 4.508 | +3.0% |
| `incremental_apply` | 8.036 | 7.284 | -9.4% | 1.751 | 1.775 | +1.4% |
| `calls_and_search` | 6.659 | 6.397 | -3.9% | 1.111 | 1.107 | -0.4% |
| Sum of the two phases | 15.003 | 13.665 | -8.9% | 2.869 | 2.875 | +0.2% |
| `reference_groups` | 2.956 | 2.481 | -16.1% | 0.140 | 0.146 | +4.3% |
| Total including reference grouping | 18.003 | 16.141 | -10.3% | 3.035 | 3.042 | +0.2% |
| User + system CPU time | 18.805 | 17.650 | -6.1% | 3.895 | 3.900 | +0.1% |

The project had 12 pairs and the generated repository had 18. For each run we first added time spent validating the base, copying and applying changes (`incremental_apply`) to time spent rebuilding calls and search documents (`calls_and_search`). The median share of project `workflow` taken by that sum went from 72.7% to 74.0%. Reference grouping is timed separately. Changes use unrounded medians. Elapsed times are shown to the nearest millisecond.

| Input | Faster CLI | Faster combined phases | Lower CPU time | Median paired CLI change | Median paired combined change |
| --- | ---: | ---: | ---: | ---: | ---: |
| Project | 11/12 | 11/12 | 12/12 | -8.4% | -7.7% |
| Generated | 7/18 | 5/18 | 8/18 | +5.2% | +3.8% |

Paired changes are the median of within-pair percentage changes from 1.2.1. The median project command change was -8.7% across the six pairs that ran 1.2.1 first and -8.4% across the six that ran the current build first. The project pairs below are in seconds.

| Pair | First | 1.2.1 sum | Current sum | 1.2.1 CLI | Current CLI | 1.2.1 CPU | Current CPU |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1.2.1 | 14.383 | 13.049 | 20.03 | 18.08 | 19.18 | 17.04 |
| 2 | Current | 16.314 | 13.149 | 22.70 | 18.07 | 18.64 | 17.31 |
| 3 | 1.2.1 | 14.990 | 13.625 | 21.02 | 18.62 | 19.03 | 17.78 |
| 4 | Current | 15.015 | 13.604 | 20.51 | 18.70 | 18.44 | 17.58 |
| 5 | 1.2.1 | 16.674 | 13.705 | 24.27 | 18.83 | 19.22 | 17.64 |
| 6 | Current | 17.270 | 15.586 | 24.18 | 21.33 | 19.29 | 18.04 |
| 7 | 1.2.1 | 16.599 | 16.478 | 23.97 | 22.34 | 18.93 | 18.22 |
| 8 | Current | 14.151 | 16.218 | 20.15 | 21.93 | 18.74 | 17.91 |
| 9 | 1.2.1 | 15.179 | 14.232 | 21.17 | 19.79 | 18.87 | 17.90 |
| 10 | Current | 14.694 | 13.996 | 20.48 | 18.85 | 18.54 | 17.66 |
| 11 | 1.2.1 | 13.547 | 12.961 | 19.20 | 17.72 | 18.31 | 17.07 |
| 12 | Current | 13.622 | 13.214 | 19.30 | 18.28 | 18.39 | 17.42 |

Median peak resident memory for the project went from 625.1 MiB to 611.6 MiB. Multiplying output blocks reported by GNU `time` by 512 bytes gives median filesystem output of 2,046 MiB and 1,985 MiB. Cache state and WAL checkpoint timing affect these estimates. They cannot establish physical device writes.

## Full builds and interleaved rows

| Case | Pairs | 1.2.1 CLI (s) | Current CLI (s) | Change | 1.2.1 CPU (s) | Current CPU (s) | Change |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Project full | 6 | 20.520 | 19.180 | -6.5% | 33.465 | 32.540 | -2.8% |
| Generated full | 6 | 3.540 | 3.465 | -2.1% | 4.015 | 4.000 | -0.4% |
| Project interleaved incremental | 4 | 31.945 | 36.720 | +14.9% | 24.015 | 23.620 | -1.6% |

Both modes start with the historical index present. For the interleaved case we reordered the historical reference rowids by reference ID on a private copy, keeping every value and a contiguous interval. The number of same-path runs rose from 1,961 to 167,631.

The interleaved workload was 4.7% faster in the previous series. The current series split evenly, with two pairs faster and two slower. Median CLI time increased by 14.9%, combined time increased by 22.6% and median CPU time fell by 1.6%. In pair 3, CLI time rose from 29.29 to 42.89 seconds while filesystem input increased from less than 1 MiB to about 417 MiB. Pre-reading the input still allows substantial reads during the run. These results alone cannot explain the elapsed time difference.

The following comparison uses the first six blocks of the current build. In each block the full and incremental commands ran on separate copies of the same seed. Each mode went first three times.

| Input | Full time (s) | Incremental time (s) | Faster incremental runs | CPU time change | Filesystem output change |
| --- | ---: | ---: | ---: | ---: | ---: |
| Project | 19.180 | 18.660 | 4/6 | -45.9% | +5.1% |
| Generated | 3.465 | 4.375 | 0/6 | -2.1% | +49.6% |

The project changed 30 of 2,096 files. Half the files changed in the generated input, which still pays for validating and copying history. The CLI continues to default to a full build.

## A second large incremental workload

To test calls that all resolve to local symbols we expanded the same generator to 512 files. Each file defines 128 functions and cycles through them in 320 calls, retaining the extra call in the last file. Only the first function in the first eight files changes. All 163,841 calls resolve locally and there are 65,537 reference groups. We measured six pairs.

| Metric (seconds) | 1.2.1 | Current | Change | Faster runs |
| --- | ---: | ---: | ---: | ---: |
| CLI time | 26.265 | 26.095 | -0.6% | 3/6 |
| `incremental_apply` | 12.507 | 13.690 | +9.5% | 2/6 |
| `calls_and_search` | 6.758 | 6.281 | -7.1% | 4/6 |
| Sum of the two phases | 20.002 | 19.652 | -1.7% | 3/6 |
| `reference_groups` | 1.937 | 1.590 | -17.9% | 5/6 |
| CPU time | 21.530 | 19.970 | -7.2% | 6/6 |

The baseline and target Git trees for this input are `8a146f5dea44b4f2930107dc328eeef9dfadafe5` and `98444dde1b9602384c7038fb04730be552c80cf6`.

CPU time fell in all six pairs, with a median reduction of 7.2%. Median peak resident memory fell by 5.3% and median filesystem output by 4.8%. Only three pairs finished faster. In the first pair the current build read about 949 MiB from the filesystem and 1.2.1 read about 51 MiB.

## Sensitivity to run order and host load

Two series gave different results on the interleaved and small inputs. We ran another 80 commands across four cycles, alternating between the three inputs. Each two-pair block used `ABBA` or `BAAB`, where A was 1.2.1 and B was the current build. Each binary occupied each position equally often on each input. For the block comparison we averaged the two values per binary inside each block and took the median percentage change across blocks.

| Input | Pairs | 1.2.1 CLI (s) | Current CLI (s) | Time change | Median block change | CPU change | Combined phases |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Interleaved | 8 | 22.290 | 21.475 | -3.7% | -2.5% | -3.7% | -3.9% |
| 512 files | 8 | 20.390 | 19.495 | -4.4% | -6.8% | -8.0% | -6.3% |
| 128 files | 24 | 3.305 | 3.265 | -1.2% | -1.1% | -1.4% | -1.2% |

Each file size was rounded up to a multiple of the 4,096-byte page size. After copying, syncing and pre-reading, `fincore` found all database pages resident for 79 of 80 inputs before timing. The host one-minute load average ranged from 4.6 to 23.7 at launch. Table and BM25 checks on the first pair for each workload matched their original baselines.

The table above includes every run. We also recalculated changes between medians using only pairs with every database page resident on both sides before timing. The following table lists the inputs where the pair count changed. Pages could still be reclaimed during a run.

| Input | Pairs retained | CLI change | Combined phases | CPU change |
| --- | ---: | ---: | ---: | ---: |
| 512 files | 7/8 | -3.5% | -5.7% | -7.9% |

On each of the two larger inputs, the interleaved layout and the 512-file repository, all eight pairs used less CPU time and spent less time in the two target phases combined. For the 128-file input only 15 of 24 pairs finished sooner. Across three series, this small repository showed a tie, a slowdown and a slight speedup. These results do not establish a consistent gain for small repositories.

## When the input database is outside the page cache

We measured eight additional project pairs. After copying, we skipped the warm-up read and applied `fsync` and `posix_fadvise(POSIX_FADV_DONTNEED)` only to the new private files with a link count of one. Before each timed run, Linux `fincore --bytes --noheadings --raw --output RES,SIZE` confirmed zero resident bytes across 1,152,460,600 bytes of database files, including the WAL and SHM. Git objects, executables and other system caches were left alone. Table and BM25 checks on the first pair matched the same project baseline for both versions.

| Metric (seconds) | 1.2.1 | Current | Change | Faster runs |
| --- | ---: | ---: | ---: | ---: |
| CLI time | 23.000 | 21.960 | -4.5% | 7/8 |
| `incremental_apply` | 10.266 | 9.687 | -5.6% | 7/8 |
| `calls_and_search` | 6.845 | 6.993 | +2.2% | 3/8 |
| Sum of the two phases | 17.147 | 16.957 | -1.1% | 6/8 |
| `reference_groups` | 2.954 | 2.444 | -17.3% | 8/8 |
| CPU time | 20.200 | 19.175 | -5.1% | 8/8 |

The median paired change in CLI time was -4.8% and the median paired change in the combined phases was -2.4%.

To check whether a single pair drove the result, we omitted one pair at a time and recomputed both medians in each project series. With a pre-read database, CLI time fell by 8.2% to 11.0% and the combined phases by 8.6% to 9.3%. Without pre-reading, CLI time fell by 3.6% to 5.5%, while the change in the combined phases ranged from −2.21% to +0.02%, including a near tie.

## What changes the read cost

- Feature flag excerpts and chunk bodies can be copied from adjacent rows. The worker first walks the covering index in bounded logical-key pages to verify rowid continuity. Gaps, long keys and small budgets retain logical paging. Symbols keep their original order because insertion order breaks ties between enclosing declarations.
- The worker checks the FTS declaration and its [internal content table](https://www.sqlite.org/fts5.html#the_table_contents_content_table_) in the same transaction. When both match, it reads stored fields by primary key for admission, copying and metadata ownership. Other layouts and temporary overrides keep using the virtual table. FTS5 handles all inserts, deletes and matches.
- Discovery merges repeated references, so the resulting groups can have gaps even when the references are consecutive. At 32,768 groups or more, a worker with enough budget independently verifies the final interval before streaming the build in storage order. Every page retains its group IDs and row and byte limits. Resumption checks the last owner of the preceding page.

The [incremental indexing specification](../03-architecture-specs/12-tree-sitter-extraction-and-incremental-indexing.md) describes admission, cursors and fallbacks. Both versions use the same query indexes, full-text content and publication requirements.

## Checkpoint sampling

We ran 6 additional pairs and read durable progress on a separate read-only connection at intervals of about 2 ms. We sampled process CPU counters on state changes. Each row gives independent medians in seconds. Linux `/proc` CPU counters had 10 ms resolution. Scheduling and WAL checkpoint timing affect when commits become visible. Each estimate covers one interval and can differ from the worker timings above.

| Phase | 1.2.1 elapsed | Current elapsed | 1.2.1 CPU | Current CPU | CPU change |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fact tables | 5.035 | 4.375 | 3.895 | 3.625 | -6.9% |
| Feature flags within facts | — | — | 1.040 | 0.875 | -15.9% |
| Chunks within facts | — | — | 0.330 | 0.270 | -18.2% |
| Full-text copy | 3.994 | 3.162 | 2.890 | 2.520 | -12.8% |
| Entire historical copy | 9.316 | 7.648 | 6.805 | 6.130 | -9.9% |
| Group preparation and discovery | 1.250 | 1.153 | 1.135 | 1.135 | 0.0% |
| Group document build | 1.908 | 0.981 | 1.710 | 0.975 | -43.0% |
| Call and search rebuild | 5.976 | 7.529 | 5.955 | 6.125 | +2.9% |

Both versions scanned 797,536 rows and wrote 352,792, including 60,078 reusable full-text documents. The current build added one interval check each for feature flags and chunks, taking historical copying from 149 to 151 steps. The 80,195 final groups required two further proof-only commits within the existing discovery page allowance.

Step counts use the final persisted page ordinal. We first observed the initial 1.2.1 run at step 1, before any rows were scanned or written. This may slightly understate that duration. The other 11 runs started at step 0. Excluding the first pair, CPU time still fell by 9.9% for the historical copy and 42.4% for group document construction. Call and search CPU time increased by 1.5%.

The sampled interval for rebuilding calls starts when the group progress disappears and may include the passive checkpoint. Median `calls_and_search` elapsed time fell by 3.9% in the 12 main pairs, while CPU time rose by 2.9% in these six pairs. The evidence supports faster copying and group construction. It does not establish a consistent gain for rebuilding calls.

## Why measure WAL size

In three preliminary project pairs, the build with only the read path changes cut median incremental apply time by 9.0% and grouping time by 30.3% relative to 1.2.1. Call and search rebuild time rose from 8.199 to 11.682 seconds and command time went from 23.60 to 26.79 seconds. Two runs of this build also logged at least 330 MiB of filesystem reads. Other projects were compiling on the same machine. Phase timings alone leave scheduling, cache and SQLite checkpoint effects entangled.

We therefore sampled the [SQLite WAL index](https://www.sqlite.org/walformat.html) on separate private copies. About every 3 ms we read the two copies of its header and, when they agreed, recorded the number of committed frames, the generation and the file length. Each frame has a 4,096-byte page and a 24-byte header. Summing the highest observed frame count per generation estimates log volume. The maximum file length measures allocated log space. Sampling can miss short-lived states. The seed already had a 381.85 MiB log, and reusing that space can leave its length unchanged.

| Separate incremental project samples | Estimated committed frames (MiB) | Peak log length (MiB) |
| --- | ---: | ---: |
| 1.2.1 | 1,164 | 381.85 |
| Large field copies and full-text reads only | 1,133 | 583.61 |
| Also building groups in storage order | 1,113 | 563.12 |

In 1.2.1 the last group document page took the log to 70,940 frames, crossing the 65,536-page automatic checkpoint threshold. After the read changes the log had just 59,875 frames before the call rebuild. Committing the calls and their search documents took it to 143,320 frames. Lower total write volume changed when checkpointing took place. Full builds on the same seed reached peak log sizes of 458.91 MiB on 1.2.1 and 437.95 MiB with the read changes.

A separate diagnostic build alternated between enabling and disabling a [passive checkpoint](https://www.sqlite.org/c3ref/wal_checkpoint_v2.html) after committing the manifest. We measured six pairs per input. In independent log samples the project peak returned from 563.12 MiB to 381.85 MiB with an estimated 1,113 MiB of committed frames in either mode. The table shows median per-pair percentage changes. Negative values indicate decreases.

| Input | CLI time | CPU time | Group and call rebuilds combined | Peak resident memory | Filesystem output |
| --- | ---: | ---: | ---: | ---: | ---: |
| Project | +12.7% | -0.6% | -0.4% | +0.1% | +0.6% |
| Generated | +14.0% | +0.1% | +27.2% | +7.5% | +2.0% |

The command took longer in five project pairs. Even incremental apply, which precedes this checkpoint, took longer in four pairs with a median paired change of +10.6%. Filesystem reads ranged from under 1 MiB to 2,023 MiB. These measurements support a reduction in peak log size for this input. On the generated repository with 40,961 references, the combined group and call rebuilds took longer in five pairs and peak memory grew in all six.

The final build makes one attempt for tasks with an incremental receipt whose reference count reaches both the batch row budget and 32,768. The default row budget is 150,000. The 128-file input, projects below the reference threshold and all full builds retain the original policy. The worker requests a passive checkpoint only on the main database after committing the reference search manifest. Returning to the same phase after a query index repair issues no second request. Automatic checkpoints, final maintenance and diagnostics remain in place. Long-lived read snapshots can still prevent WAL reuse.

Repeating the project sample with the final build and 1.2.1 gave the same **381.85 MiB** peak and estimated frame volumes of 1,113 and 1,164 MiB respectively. In a separate stress test, another connection held a read transaction open from group build page 0 through the call rebuild commit. It saw its original progress inside the transaction and the new state once it committed. The worker completed successfully but the log reached 563.12 MiB. The policy cannot guarantee a file size cap.

The interleaved history started with an empty WAL. In one separate trace per build its peak reached 417.00 MiB with 1.2.1, 422.06 MiB with the read and grouping changes alone and 328.75 MiB with the current build. Both experimental and current builds wrote an estimated 1,232 MiB of committed frames. They differed in when the log could reuse space.

## Call insertion experiment

In a private copy of the project base, we copied the files, symbols and references into a separate scope and timed the construction and insertion of 167,086 call edges up to the start of full-text insertion. Each run retained the foreign keys and query indexes, checked the inserted count and rolled back its transaction. This single-core test measured process CPU time to compare insertion methods.

We measured each reported option four times. Inserting 32 rows at a time through `SELECT … FROM (VALUES …) LIMIT ?` raised median CPU time from 2.50 to 3.08 seconds. A separate test counted calls per page before inserting batches with `VALUES`. The single-row baseline took 2.48 seconds, batches of eight took 3.06 and batches of 32 took 2.97. The implementation keeps reusing a prepared single-row statement. Both batch experiments stayed outside the product.

## Index and query equivalence

- Every run checked for a `succeeded` task, a `completed` checkpoint, the correct commit and scope, and `fresh` status. The same three project files retained their diagnostics. Readiness still reported `degraded` and `incomplete_content`. Both generated repositories were ready. The three incremental inputs parsed and read 30, 64 and 8 files per run respectively.
- We retained the first database pair for each scenario. For each update mode we compared counts and SHA-256 digests of 25 tables sorted on logical fields. We omitted creation times, update times and internal search rowids and checked the rowid, scope, kind, record and path of each full-text owner separately. Six BM25 queries per target snapshot matched row by row in score and order. The project had 168,372 references, 80,195 reference groups, 167,595 calls and 314,673 full-text documents.
- Full and incremental builds can assign different snapshot identifiers. We normalized symbol references to canonical IDs, paths and byte ranges, omitted allocated record IDs, compared 13 fact, grouping, diagnostic and search tables and checked six kinds of full-text ownership. Both strategies produced equivalent logical results for the project and the 128-file repository.
- We compared 54 pairs of CLI queries, including ordered results, request, scope, freshness and degradation information, excluding cursor update time. Opening completed indexes in 1.2.1 gave identical status, readiness and results for 18 queries. Selected retained databases passed SQLite integrity, foreign key and FTS5 integrity checks.
- Two more copies tested rowid gaps and an alternate FTS5 declaration with explicit `detail=full`. Both fallback paths matched the unmodified input. The copy with a long-lived reader also passed table and BM25 comparisons.
- In another project copy we negated the rowids for 26,198 chunk rows and 15,187 feature flag rows to reverse storage order in dense negative intervals. Base and target tables matched the normal layout. BM25 and integrity checks also passed on the target.
- Using `fts5vocab` we compared the document count and occurrence count of every term. The two builds matched within each of six scenarios. Including the base and target scopes, the project had 25,061,683 token occurrences. There were 29,967 distinct terms after incremental updates and 49,262 after full builds. All 38,590 terms whose counts differed between strategies were symbol snapshot IDs.

### Regression checks

Formatting, type checking, Clippy, documentation checks, the Web build, the shell smoke test and Chromium browser test passed. The Rust run passed 4,858 unit tests, 180 integration tests and one benchmark. A Git subprocess fixture marked ignored for standalone execution runs inside its parent tests. All 17 Miri checks passed. Linux AddressSanitizer passed 4,858 unit tests. Line coverage across all targets was 90.96% (166,219 of 182,743). Intersecting LCOV lines with the Git diff, including new production files, gave 423 covered lines out of 424 measurable lines added or modified (99.76%). The two tests with additional empty-prefix and rollback assertions also passed a separate AddressSanitizer run. The one uncovered line propagates rowid overflow from a group endpoint calculation. The progress validator rejected the corrupted interval before reaching that line.

The [self-iteration performance run](https://github.com/coolplayagent/relay-knowledge/blob/v1.2.2/tools/self_iteration/README.md) used the three indexing fixtures from CI. It passed 115 checks and 29 cases and recorded 45 metrics. All 77 tests in `code_index_persistence_performance_suite` completed in 24.605 seconds. The added assertions cover the order of large field copies, primary key reads for stored full-text fields, rejection of a group cursor on an empty prefix, rollback and replay after a failed manifest checkpoint update, continued call rebuilding after a refused passive checkpoint and prevention of a second checkpoint request after query index repair.

## Recovery and rollback

Two more CLI processes requested the same incremental update during feature flag copying and group construction. Both returned the original `running` task, still on attempt 1 and publication generation 2. A definition query pinned to the previous commit returned the same scope and results before the update, during each of these phases and after completion. The task completed once. Table and BM25 comparisons passed on the target.

We took consistent backups of an active project task and expired leases only in isolated copies. The table shows the first observed transition after takeover. Every run retained its task ID. The attempt count rose from 1 to 2 and the publication generation from 2 to 3.

| Backup source | Saved position | Page after resumption |
| --- | --- | ---: |
| Current | Feature flags | 47 → 48 |
| Current | Chunks | 57 → 58 |
| Current | Full-text copy | 81 → 82 |
| Current | Group interval check | 7 → 8 |
| Current | Group build | 1 → 2 |
| 1.2.1 | Feature flags | 46 → 47 |
| 1.2.1 | Chunks | 55 → 56 |
| 1.2.1 | Group build | 1 → 2 |

All eight resumptions and both uninterrupted runs matched the 1.2.1 baseline. Three successive updates on single and partitioned SQLite stores exercised edits, additions, removals and renames. They parsed 64, 3 and 2 files respectively. The initial snapshot and all three successors matched table by table.

**Finish active tasks and take a backup before rolling back.** In four extra copies, 1.2.1 rejected the new feature flag, chunk and two group cursors with `checkpoint_invariant`. These tasks entered `dead_letter`. The previously published scope remained in place and the two group copies reported stale data. A retry could exit with code 0 while returning `dead_letter` in the JSON. After restoring the consistent backup at group check page 7, the current build resumed successfully. Version 1.2.1 then reported the expected commit as `fresh`. See the [upgrade and rollback guide](../03-architecture-specs/19-installation-release-and-upgrade.md).

## Reproduction

Dates use UTC. The measured candidate corresponds to product commit `bc8c8843669917f84d3ba8e3360b7a953cd3c2cc`, before the version was updated to 1.2.2. The baseline was `v1.2.1` at `c70714a40e4ca063de8ce25ec5cef0a3cc72544f`. Both binaries used Rust 1.99.0, bundled SQLite and `cargo build --locked --release --bin relay-knowledge`. We used CPUs 0 through 5 on a shared Linux x86-64 host with an Intel Core Ultra 9 285H. Both the semantic and vector backends were `local`.

The comparison includes 200 commands across both binaries. The main series used 104 commands, the series with database pages evicted used 16 and the balanced repeat used 80. Checkpoint sampling, diagnostic experiments and the earlier series are reported separately.

We registered only `src/relay_knowledge` and updated `0271f5e30ad7086ce9fadd04436f558645c598e4` to `6b5dc0860a850b4a6d59243a935fb87a7118399a`. The Git diff spans 57 paths, including three additions and 27 modifications inside the registered directory. Each incremental receipt recorded 57 in `changed_path_count` and 30 in `affected_path_count`, `blob_read_count` and `parsed_file_count`. The [generated workload](15-code-index-build-performance-2026-12-14.md) changes the first function in 64 of 128 Rust files from `value ^ 0` to `value ^ 70`. The Git trees are `0ae346692ff287fffb4a685a7e7d120f699acd6c` and `eb68ef9c700c1d828697a7b761f2b92f9204d12c`.

Use the [previous Bash procedure](17-incremental-index-reuse-2026-12-15.md#reproduction) with `OLD_BINARY` set to 1.2.1 and `NEW_BINARY` set to this build. Start each command with a private copy of the closed baseline database built by 1.2.1, including its WAL and SHM files. After copying and before starting `time`, add the following step to sync and read the private copy once for each binary.

```bash
python3 - "$RELAY_KNOWLEDGE_HOME/data" <<'PY'
import os
import sys
from pathlib import Path

buffer = bytearray(1024 * 1024)
for path in sorted(Path(sys.argv[1]).glob("*.sqlite*")):
    with path.open("rb", buffering=0) as handle:
        os.fsync(handle.fileno())
        while handle.readinto(buffer):
            pass
PY
```

For the project and the 128-file repository, run both modes for the first six pairs. Use `--reuse-historical` for incremental updates and omit it for full builds. Run six more incremental pairs for the project and twelve more for the 128-file repository. Run 1.2.1 first on odd pairs and this build first on even pairs. Timing includes CLI startup and indexing. Baseline setup, copying, pre-reading, status and consistency checks run outside the timer. Host load and caching affect absolute times. To check read order, SQL plans, write counts and replay directly, run `cargo test --locked --lib --all-features code_index_persistence_performance_suite`.

The Bash example below creates the two Rust inputs and prints each directory, revision and Git tree. Register each directory in 1.2.1 without a `--path` filter, build its `before` commit and follow the procedure above to update to `after`. For the small input expect 128 files, 40,961 references and 64 parsed files in incremental mode. For the large one expect 512 files, 163,841 references and eight parsed files. When adapting the earlier script replace the commit IDs and counts and check `readiness.ready` is true on both generated inputs.

```bash
set -euo pipefail
workloads="$(mktemp -d -p "${TMPDIR:-/tmp}" relay-inputs.XXXXXXXX)"
export GIT_AUTHOR_DATE=2026-12-12T12:00:00+00:00
export GIT_COMMITTER_DATE="$GIT_AUTHOR_DATE"
python3 - "$workloads" <<'PY'
from pathlib import Path
import subprocess
import sys

for label, files, targets, edits in [("small", 128, 16, 64), ("large", 512, 128, 8)]:
    repo = Path(sys.argv[1]) / label
    src = repo / "src"
    src.mkdir(parents=True)
    git = ["git", "-C", str(repo), "-c", "user.name=Perf",
           "-c", "user.email=perf@example.invalid", "-c", "core.autocrlf=false"]
    subprocess.run([*git, "init", "-q"], check=True)
    for name, count, value in [("before", files, 0), ("after", edits, 70)]:
        for n in range(count):
            body = "".join(
                f"fn rk_step_{n:03}_{i:02}(value: u64) -> u64 {{ value ^ {i or value} }}\n"
                for i in range(targets)
            )
            if n == files - 1:
                body += "fn rk_call_tail(value: u64) -> u64 { value ^ 37 }\n"
            body += f"pub fn rk_worker_{n:03}(mut value: u64) -> u64 {{\n"
            for i in range(320):
                body += f"    value = rk_step_{n:03}_{i % targets:02}(value);\n"
            if n == files - 1:
                body += "    value = rk_call_tail(value);\n"
            body += "    value\n}\n"
            (src / f"worker_{n:03}.rs").write_bytes(body.encode())
        subprocess.run([*git, "add", "src"], check=True)
        subprocess.run([*git, "commit", "-qm", name], check=True)
        ids = subprocess.check_output([*git, "rev-parse", "HEAD", "HEAD^{tree}"], text=True)
        print(repo, name, *ids.split())
PY
```
