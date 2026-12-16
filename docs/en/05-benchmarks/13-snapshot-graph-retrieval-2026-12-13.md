# Snapshot Graph Retrieval Comparison (2026-12-13)

[English](13-snapshot-graph-retrieval-2026-12-13.md) | [中文](../../zh/05-benchmarks/13-snapshot-graph-retrieval-2026-12-13.md)

The candidate in this report is the intermediate build finished on December 13 and measured again on December 14. [A.14](14-call-site-accuracy-and-graph-retrieval-2026-12-14.md) evaluates later changes. Each comparison identifies the source and executable it used.

This report evaluates the candidate in [Snapshot evidence and graph retrieval budgets](../04-research/13-snapshot-evidence-and-graph-retrieval-budgets-2026.md). It checks whether small responses preserve traceable graph paths, whether evidence belongs to the requested revision and how much extracting document relationships at index time costs. The two small scopes and the generated graph have complete content. The larger scopes include parse limitations and are diagnostic samples. They cannot establish a performance pass for complete indexing.

Of 17 cases, 15 completed on both builds. Candidate p50 and p95 were both lower in 15 of those 15. The other two exceeded the baseline file or source byte limit. The 640 successful timed queries repeated the same nodes and edges or compact evidence pack within each build and case. For the small real document bundle p50 fell from 524 ms to 91 ms. On 516 Rust functions outside the 32-function pilot, the 8 KiB run with excerpts located both call directions for 460 functions, up from 319. Resolved matches in both directions went from 144 to 204. At 16 KiB in the 390-function subset, resolved matches in both directions fell from 161 to 157. Building document projections adds write and storage costs.

## Conditions

The experiments ran from 2026-12-13 to 2026-12-14 UTC. The paired runs on December 14 supplied the query times and index costs below.

One Linux x86-64 host used an Intel Core Ultra 9 285H, 16 logical CPUs and 60 GiB of RAM. The runs used Rust 1.99.0, Git 2.53.0, SQLite and local semantic and vector backends. Both CLIs were built with `cargo build --locked --release --bin relay-knowledge`. Both report `1.1.22`, so the SHA-256 digests identify the actual builds.

| Build | Identity |
| --- | --- |
| Baseline commit | `6b5dc0860a850b4a6d59243a935fb87a7118399a` |
| Baseline executable | `379920450aa21d436bc997c1a09d863ab2cd3b7dded6f1aeb2cb9082edd14628` |
| Candidate executable | `5678c26683912ad85df290d23c90e4ea50d8b729a2848efdc6f91fac6b6b2dbe` |
| Candidate Rust source digest | `81a1d3d8c149b1c931a2358479058ddde56903fed41cad0de7e529847a688a5c` |

Run this Linux command on the corresponding historical source tree to verify its digest. It includes all Rust files under `src`, including newly added modules, and excludes documentation and build directories.

```bash
find src -type f -name '*.rs' -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum
```

- Documents came from `superpod` at `5ca997df87f3e9762f39d227d45da972809f069f`. The small bundle is `knowledge/07-agent-infrastructure-and-memory/knowledge-graphs-and-retrieval`. The focus is `code-graph-and-agent-context-retrieval-2026.md` in that directory. Both document samples use the same temporary Git repository. It preserves the paths and bytes of all 4,618 Markdown files under `knowledge`. The tree is `0c3bc928259c7b281a9a698da83abd20bed8acdc` with 65,116,957 source bytes.
- Code came from the baseline commit. The small scope is `src/relay_knowledge/application` and the large scope is `src/relay_knowledge`. Both builds queried identical inputs.
- The baseline rejected the original repository’s glossary location during indexing. Document timings therefore use the Markdown snapshot above, excluding repository-level maps. The small directory had Git subtree `a8caf39be95ad49d74de4ad466cb19194c48f183` in both repositories. The compatibility check on the original repository is reported separately. Replaying the real document distribution requires the original corpus. The generated regression fixtures run independently.
- Each scope and build used three separate empty data homes. Each run registered the repository before timing `repo index --ref <full-commit>`. The order was baseline first, candidate first and baseline first. Each run checked task success, checkpoint completion, the commit, file count and freshness. Index figures are medians of wall time and peak process RSS. The OS file cache remained enabled. A later build overlapped part of the additional indexing and memory measurements after the main query timings. System load may have affected these supplementary measurements.
- The third index for each build served one warm-up per query followed by 20 timed runs per build in alternating order. Each invocation used a new CLI process with the full revision and `--format json`. Timing includes startup and output capture. Validation of the captured JSON was outside the timer. The tables show median and nearest-rank p95 in milliseconds. With 20 samples the p95 is the 19th sorted value.
- `repo graph` used depth 2, a 100-node limit and a limit of 100 or 3 edges. `repo context` used `--limit 12 --max-context-bytes 8192`. `context_bytes` covers the compact evidence pack. The negative control was `NonExistentArtifact987654`.

## Complete scopes

| Case | Baseline p50 | Candidate p50 | Baseline p95 | Candidate p95 |
| --- | ---: | ---: | ---: | ---: |
| Small scope · Graph, 81 documents, 100 edges allowed | 524.38 | 91.23 | 544.57 | 98.07 |
| Small scope · Graph, 81 documents, 3 edges allowed | 522.84 | 90.35 | 542.67 | 100.91 |
| Small scope · `new` | 1,276.76 | 281.09 | 1,362.99 | 304.81 |
| Small scope · `code_repository_status` | 431.70 | 170.38 | 475.03 | 186.41 |
| Small scope · No match | 547.32 | 478.51 | 594.33 | 509.87 |
| Generated · Graph, 4,096 documents, 100 edges allowed | Over limit | 134.76 | Over limit | 154.86 |
| Generated · Graph, 1,024 documents, 100 edges allowed | 244.89 | 99.34 | 265.14 | 113.24 |
| Generated · Graph, 1,024 documents, 3 edges allowed | 239.76 | 102.01 | 262.11 | 111.77 |

The 81-document read retained the same 58 nodes and 69 directed edges as the baseline. With only three edges the baseline kept 58 nodes, two reachable from the focus. All four candidate nodes remained reachable and the response indicated truncation. Negative controls produced no graph paths. The generated fixture is reproducible using the example below.

For `new` in 272 Rust files, expansion seeds changed from 3 to 1 and retained graph paths from 0 to 3. Disambiguating functions with the same name still requires checking the call edges against source.

## Independent checks against Rust syntax

Two separate complete indexes served an untimed evidence check. The input was the 272 Rust files in `src/relay_knowledge/application` at the baseline commit. We used `syn 2.0.117` with `proc-macro2 1.0.106` line locations to parse source without macro expansion or runtime dispatch. Selection was frozen before reading either build’s responses.

1. Count names across free functions, implementation methods and trait methods. Keep uniquely named free functions with ASCII names in files whose paths exclude `test`. Require an unqualified direct call from a differently named function in the same file. The target also needs an unqualified call or a method call to another name. Record locations per function, skipping nested function bodies.
2. This produced 422 eligible names. Sort by the SHA-256 digest of each name in UTF-8 and take the first 32. They span 24 files. The SHA-256 digest of these names separated by LF, including the final LF, is `4dc81b565e5e8370e6952768b2ae91c5e554499a33f539ea8c0e72fc4c0345dd`.
3. Query `repo context` by name at the baseline commit with a limit of 12 and an 8,192-byte budget. Alternate which build runs first. Check repository, scope, tree and commit on all hits. An entry needs the file, the last component of the canonical symbol name and a range containing the declaration line. A `call` edge needs a matching path and hint, the correct direction, a target hint ending in the syntax-tree name and the file and range containing that call site. For outgoing evidence also require the declaration in that range and a lowercase initial on the called name.

| Criterion | Baseline | Candidate | Additional matches |
| --- | ---: | ---: | ---: |
| Declaration present | 32 | 32 | 0 |
| Caller location matched | 26 | 31 | 5 |
| Callee location matched | 24 | 29 | 5 |
| Both directions located | 18 | 28 | 10 |
| Both directions located with resolved edges | 11 | 16 | 5 |

Each denominator is 32. Both builds marked every pack truncated. The candidate retained all baseline matches on these measures. The location check counts a source-backed hint even when its binding is unresolved. The number of returned call edges marked `unresolved` rose from 20 to 78. Only the final row requires both directions to have a `resolved` label.

Of the four candidate misses on both locations, one retained a caller in another file, two included qualified calls such as `Command::new` and one included an enum variant constructor. These fall outside the matching rules. This check cannot measure cross-file dispatch, runtime binding or answer accuracy.

The budget comparison uses the same 32 functions. Cells show counts in baseline → candidate order. The 4,096- and 16,384-byte runs were follow-up checks on the fixed sample.

| Bytes | Entry | Both located | Both resolved | Truncated |
| --- | ---: | ---: | ---: | ---: |
| 4,096 | 32 → 32 | 0 → 25 | 0 → 15 | 32 → 32 |
| 8,192 | 32 → 32 | 18 → 28 | 11 → 16 | 32 → 32 |
| 16,384 | 32 → 32 | 27 → 30 | 16 → 16 | 18 → 27 |

For both directions start at 8 KiB as in the [evidence workflow](../../../skills/relay-knowledge-cli/references/evidence-workflows.md). At 4 KiB both builds retained declarations. The candidate located both directions for 25 samples and the baseline for none. Moving from 8 to 16 KiB located both directions for two additional samples. The number with both directions marked resolved stayed at 16. The candidate reported 27 truncated packs against 18 for the baseline. A larger budget can hold more evidence without resolving more targets.

For `lifecycle_step_by_id` at 4 KiB the baseline ranked the call on line 100 ahead of the declaration. The candidate placed the definition at lines 141–146 first. The hint retains the caller at lines 78–102 and the precise call on line 100. The outgoing `find` target remains unresolved. Run these Bash commands from the root of this repository with the baseline commit available. The candidate CLI, Git and `jq` must be on `PATH`. Both checks should print `true`.

```bash
set -euo pipefail
scratch="$(mktemp -d)"
export RELAY_KNOWLEDGE_HOME="$scratch/state"
export RELAY_KNOWLEDGE_SEMANTIC_BACKEND=local RELAY_KNOWLEDGE_VECTOR_BACKEND=local
commit=6b5dc0860a850b4a6d59243a935fb87a7118399a
scope=src/relay_knowledge/application
file="$scope/service/lifecycle_plan/execution.rs"
relay-knowledge repo register "$PWD" --alias code --path "$scope" --format json > "$scratch/registration.json"
relay-knowledge repo index code --ref "$commit" --format json > "$scratch/index.json"
relay-knowledge repo status code --expect-commit "$commit" --require-path "$file" --format json |
  jq -e '.readiness.ready == true'
relay-knowledge repo context code --ref "$commit" --query lifecycle_step_by_id \
  --limit 12 --max-context-bytes 4096 --format json |
  jq -e --arg file "$file" --arg rev "$commit" '
    .budget.context_bytes <= 4096 and
    (.entry_points[0] | .path == $file and .resolved_commit_sha == $rev and
      .line_range.start == 141 and .line_range.end == 146) and
    any(.impact_hints[]; .relationship == "caller" and .path == $file and
      .call_site_line_range == {"start":100,"end":100}) and
    any(.impact_hints[]; .relationship == "callee")'
```

### Independent check of the remaining 390 functions

The first 32 functions informed the ranking design. After fixing the selection rule, we evaluated the remaining 390. The SHA-256 of the names joined as above is `b7644fa4c6d7442a1e885039ea99826509ebc947a2a099aefdc238fbbe7db9d0`. All three runs used the baseline source, the same matching rules, a limit of 12 and 8,192 bytes. The intermediate build included qualified paths and context budgeting, before changing the leading callee choice. Its SHA-256 was `0bd29022114202c169d857ecfadc5028dc763f6b180542699833de43d1087be3`. The intermediate and baseline runs preceded the candidate. These checks exclude timing comparisons.

| Check | Baseline | Intermediate | Candidate | Gained vs baseline | Lost vs baseline |
| --- | ---: | ---: | ---: | ---: | ---: |
| Declaration present | 390 | 390 | 390 | 0 | 0 |
| Caller location matched | 354 | 367 | 367 | 21 | 8 |
| Callee location matched | 256 | 343 | 358 | 103 | 1 |
| Both directions located | 233 | 334 | 342 | 109 | 0 |
| Both directions marked resolved | 105 | 130 | 144 | 42 | 3 |
| Packs marked truncated | 381 | 390 | 390 | 9 | 0 |

The ordered graph paths differed from the intermediate build on 178 samples when comparing files, line ranges, resolution, target hints and direction. In 73 cases a resolved site in the same file and caller range became the first callee. The first callee stayed the same in 68 cases and changed in other ways in 37. Every candidate pack was trimmed. An omitted edge cannot establish absence.

A control applied only the callee selection change with the intermediate fact version. Its SHA-256 was `0dbecae7d934abb1eb80a6a2b5c94c8a4394b2e665de90f7c3701343b03476c5`. Paths changed in just those 73 samples. This added eight matches on both locations and 14 matches on both resolved directions without losing any on either measure. Comparing that control with the final candidate and including confidence, 109 samples had different graph paths and 12 more had only graph score changes. All matching and truncation decisions agreed across the 390 functions.

Three samples lost a match on both resolved directions relative to the baseline. In `parse_version_component` and `validate_archive_ref_shape`, `.parse::<u64>()` had been attributed to an unrelated `parse` in the update configuration module. The valid `storage_root` call in `scan_root` fell outside the first four candidates. A separate missed callee location involved `repository_set_member_query_plan`. Both of those targets ranked fifth on dedicated `repo query --kind callees --limit 20` reads. All eight lost same-file caller matches retained a caller in another file. A separate `callers` read scoped to the original file with `--path` recovered all eight.

These checks cover the selected Rust free functions. Even matched names and ranges can contain inferred links to the wrong target. The sample cannot establish coverage for other languages, overloaded symbols or end-to-end task success.

### Second directory and excerpt settings

We applied the same selection rule independently to `src/relay_knowledge/domain`. The baseline subtree was `3475e54d0eacc8c3a58debcd51ad0d0273ace432`. All 139 Rust files parsed completely. The 126 eligible functions had 289 incoming and 1,021 outgoing syntax sites. The SHA-256 of the names ordered and joined as above was `b1c9f2d4b73329bbdb01fe9fc38dbf22405ef57b942b2e60b9a947eb72a6622b`.

Each query used the function name, full commit and `--limit 12`. Counts follow baseline → candidate order. The final column counts candidate hints carrying `call_site_line_range`. Off means `--no-code`. The two directories had separate indexes. Every combination retained all entry declarations.

| Scope | KiB | Excerpts | Both locations | Both resolved | Truncated | Candidate site hints |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `application` (390) | 4 | On | 0 → 260 | 0 → 132 | 390 → 390 | 339 |
| `application` (390) | 4 | Off | 0 → 262 | 0 → 132 | 390 → 390 | 317 |
| `application` (390) | 8 | On | 233 → 342 | 105 → 144 | 381 → 390 | 0 |
| `application` (390) | 8 | Off | 241 → 342 | 112 → 144 | 160 → 322 | 0 |
| `application` (390) | 16 | On | 307 → 378 | 161 → 157 | 218 → 318 | 0 |
| `application` (390) | 16 | Off | 307 → 378 | 161 → 157 | 8 → 12 | 0 |
| `domain` (126) | 4 | On | 0 → 88 | 0 → 53 | 126 → 126 | 100 |
| `domain` (126) | 4 | Off | 0 → 91 | 0 → 53 | 126 → 126 | 75 |
| `domain` (126) | 8 | On | 86 → 118 | 39 → 60 | 125 → 126 | 0 |
| `domain` (126) | 8 | Off | 93 → 119 | 45 → 60 | 53 → 88 | 0 |

At 8 KiB with excerpts, 319 of 516 functions had both locations on the baseline and 460 on the candidate. Matches with both edges marked resolved rose from 144 to 204. With excerpts off, `application` gained 102 paired locations and lost one. For `prepare_full_plan` the pack retained a caller in `publication.rs` and omitted the local call on line 35 of `snapshot.rs`. At 16 KiB the pack retained the local call. Scoping `repo query --kind callers` to the original path also recovered it. For `roots` in `domain` the prior scoring led with a different target, `matching_repository_root`, whose signature used that parameter name. At 8 KiB the candidate retained the actual call at line 37 of `rust_modules.rs`.

At 16 KiB in `application`, one function gained and five lost a match on both resolved directions. In addition to the three samples above, the losses included `query_repository_set_member` and `open_existing_transition_lock`. The latter’s `configure_no_follow` ranked fifth on a separate `callees` query. A larger byte allowance cannot widen the four-candidate window per direction and seed.

We recomputed compact JSON size and checked commit and scope for 2,844 candidate responses, including checks for absent excerpts with `--no-code`. For all 831 precise site hints, the half-open byte range in the original Git blob recovered the name and line. Matching call and reference records agreed on snapshot, file, location, target, resolution, confidence and symbol identity. Of these hints, 817 were in the entry file and 14 in another file. The two excerpt settings can count the same invocation twice.

To separate compression from ranking, we compared builds `af67c605724ba365e10d671c5fcb30ab57c5b6b06c24707a2ddee2200b2f2696` and `39e37d9903c207cbdf5f1edf73408d485326d98ae4ea6daa051f830d3823e460` before and after adding precise site hints. Both used the same fact version. At 4 KiB, the count of combined references with excerpts on and off was 340 and 324 in `application`, and 100 and 76 in `domain`. Combining the records sacrificed the standalone reference excerpt. With excerpts enabled, graph path excerpts changed in 27 and nine samples respectively. Entry excerpts stayed the same. None of the tested 8 or 16 KiB combinations needed this compression. The final candidate also changed method ranges and repeated-call ordering. At 4 KiB for `cyclonedx_dependencies`, `BTreeMap::<&str, BTreeSet<&str>>::new` at line 243 replaced `collect`. This source-backed qualified path falls outside the scoring rule.

### Per-function latency with a small budget

Each build ran six warm-up queries against `domain` and three sweeps of the 126 functions with 4 KiB and excerpts enabled. The middle sweep reversed the function order. We used all six permutations of build order, placing each build in each position 42 times per sweep. Each build had 378 timed runs, including independent CLI startup and JSON output. Checks on evidence, scope, truncation and bytes ran outside the timer. Values are milliseconds. The final two columns first take the median of the three runs per function. Other changes between builds prevent isolating the latency cost of compression.

| Build | All p50 | All p95 | Per-function medians p50 | Per-function medians p95 |
| --- | ---: | ---: | ---: | ---: |
| Baseline | 369.91 | 428.85 | 369.38 | 428.10 |
| Before site hints | 153.81 | 211.61 | 152.57 | 211.37 |
| Candidate | 152.87 | 214.37 | 152.70 | 214.09 |

### Independent byte checks on Rust method calls

We traversed 2,093 Rust files in the baseline `src/relay_knowledge` in `git ls-tree -r` path order. For each `syn::visit` pre-order visit to `ExprMethodCall`, we recorded the path, method identifier, UTF-8 start and end offsets and one-based line. Tab-separated records with a final LF per row had SHA-256 `2b41cb2170189e436ccc58f7c63579a9867057bf5be21afe8237716f0e62873b`. We excluded three non-Rust files and did not expand macros.

Of 85,069 method sites, 82,579 had both a receiver range and a method identifier range on the baseline. The other 2,490 ended after explicit generic arguments. Another 131 direct path calls ended with generic arguments. The syntax walk found eight parenthesized function fields and one immediately invoked closure. Normalizing the ends for generic arguments and grouping parentheses left the same 167,391 file and end-offset pairs. All 85,069 method names, ranges and lines matched the syntax tree one-to-one. Both builds mislabeled the closure with a macro name from inside its body, so agreement on locations still included a false positive. The two smaller directories above are subsets of this input. Total references fell from 38,385 to 25,400 in `application` and from 10,032 to 6,874 in `domain`. Across these two directories 16,143 duplicate rows disappeared and 178 generic method locations were corrected. Accurate positions cannot establish binding accuracy.

### Two invocations per line across 14 languages

We generated one file each for Rust, Go, C, C++, Java, C#, JavaScript, TypeScript, PHP, Swift, Kotlin, Scala, Python and Ruby under `src/数值`, with a multibyte comment and three functions. `combine_units` invokes `normalize_units` twice on one line. The latter calls `adjust_units` once. The first commit used LF, the next CRLF. Their Git trees were `95abcfe436c9268f07a3d43bc6d75517d35b1591` and `5092c2aa23b93586871ac3a0212d75fec27611db`. After publishing the second commit we queried both revisions and compared paths, target hints, byte intervals and lines.

The control was build `39e37d99` above. For each revision, the call and call-reference tables each had 48 records, of which 38 matched. PHP and Swift accounted for four missing positions, Ruby and Swift for ten extra records. On the candidate, both tables matched all 42 positions exactly. We queried `callers`, `references` and `callees` by file and language with limit 20. Per revision, both incoming reads increased from 12 to 28 matched sites each. Outgoing matches increased from 13 to 14.

The candidate checks covered 84 typed reads and 224 context packs. At 3,072 and 3,584 bytes with `--limit 8` for `normalize_units`, both builds retained the entry and neither fit both directions. At 4,096 and 8,192 bytes, the number of languages with both locations rose from 12 to all 14 for each revision, with and without excerpts. Another 20 incoming queries omitted file and language filters. Limits of 1, 5, 14, 20 and 30 yielded 1, 5, 14, 20 and 28 precise sites across 1, 5, 14, 14 and 14 files respectively.

An earlier build, `a20aee920c23fdf6d10eebddb53914375abaea4b956fe33b3c2ccf5e35982161`, kept repeated sites in the same display window and displaced other targets. At 8 KiB each of the two Rust directories lost three paired matches. Showing the first site in each distinct window before additional sites in the same window recovered all six. Repeated sites still consume space. The language sample covers this call shape only.

### Directional reads for short names

For each complete Rust directory and direction we selected all distinct names matching `[a-z]{2,7}` in the call table. Each `repo query --limit 4` used the pinned commit. For `callers` we checked the callee name. For `callees` we checked the caller name. We joined results to call rows by scope, path, bytes, target hint and resolution state. Git source verified the target identifier and following call or macro syntax. A `syn` walk checked the innermost enclosing function body. Eight baseline positions ended after generic arguments and used the syntax tree to recover the identifier.

Columns follow baseline → build `f540255637ab8a79736716417c528b5fd689b04c2eee7557e83e75464fe30102` before directional scoring changed → candidate. All builds had identical sets of queried names. The last two read the same index, changing only query behavior. The first and top-four columns count queries. The last column counts all matching locations across results. Different queries can include the same site.

| Directory | Direction | Queries | First hit matched | Match in top four | Matching locations |
| --- | ---: | ---: | ---: | ---: | ---: |
| `application` | `callers` | 186 | 134 → 132 → 186 | 157 → 157 → 186 | 434 → 441 → 595 |
| `application` | `callees` | 66 | 53 → 54 → 66 | 60 → 60 → 66 | 175 → 179 → 233 |
| `domain` | `callers` | 92 | 75 → 75 → 92 | 86 → 84 → 92 | 243 → 239 → 282 |
| `domain` | `callees` | 29 | 28 → 28 → 29 | 29 → 29 → 29 | 80 → 83 → 100 |

First matches across 373 queries were 290 → 289 → 373. Between the last two runs all 942 direct matches in the first four slots survived and 268 more appeared. This measures names and locations. Runtime dispatch and overload selection require further evidence.

### Cross-check with Python sources from the knowledge base

We fixed the scoring logic before examining the Python results. All 360 `.py` files under `sources/evidence` in the same `superpod` commit totaled 3,255,193 bytes. We verified paths and Git blob identities and parsed the files with Python 3.14.4 `ast.parse` without importing or running them. The walk visited module, class and function bodies, skipping signatures, decorators and `lambda` bodies. It identified 24,795 calls whose target was a `Name` or `Attribute`. We used the same short-name rule for target names and enclosing function names, deduplicating separately for each direction, with `--query 'lang:python <name>'` and `--limit 4`.

Each match required a call-graph hit and a call edge. Its path and end byte had to agree with the syntax tree. The start byte had to lie between the start of the receiver and the final identifier, with the line range covering that identifier. Incoming reads checked the target name and outgoing reads checked the enclosing function name.

- Python-only rows compare baseline → candidate. Isolated tree `73d60a121048824392be18a0bf730b93cb8b6e65` preserved all Python source paths, modes and contents. Both builds indexed all 360 files completely.
- Original-repository rows compare the build before the scoring change → candidate on the same `sources/evidence` index. The baseline refused publication because of the glossary path. The directory held 1,564 paths. The index admitted 1,550 files, of which 117 had degraded content. None of these or the 14 paths outside the index were Python files. This group supports conclusions only about the checked locations.

| Scope | Direction | Queries | First hit matched | Match in top four | Matching locations | Returned locations |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Python only | `callers` | 410 | 377 → 408 | 397 → 410 | 1091 → 1307 | 1363 → 1514 |
| Python only | `callees` | 132 | 103 → 126 | 121 → 131 | 350 → 447 | 488 → 507 |
| Original repository | `callers` | 410 | 377 → 408 | 397 → 410 | 1234 → 1307 | 1514 → 1514 |
| Original repository | `callees` | 132 | 103 → 126 | 121 → 131 | 369 → 447 | 507 → 507 |

In the original repository the candidate kept every existing location match and added 150, counting each site once per query. The fixed rules missed eight first results. Both incoming misses fell inside `lambda` bodies. A separate check including anonymous bodies and keeping the same queries gave 379 → 410 incoming first matches. Of six outgoing misses two first results came from anonymous functions and four from module-level initializers with the same name. With `--path` set to a known file containing the target function, we queried `definition` and `callees` with a limit of 20. Calls inside all six declarations appeared at ranks 1, 1, 1, 1, 2 and 4. We excluded this follow-up with a known path from initial retrieval scores.

### Independent Rust path-call check

In the same 272 files, a `syn` visitor selected `ExprCall` nodes whose function was a path of at least two segments, without a leading `::` or explicit `qself`. It recorded the file, first identifier's starting byte, final member and full path end offsets, receiver and member. A second set of records identified the `impl` owner of each method by file, name and declaration line. A call reference had to match the file and byte start and could end either at the member or after its trailing type arguments. Both indexes matched all 3,751 locations one to one.

| Check | Baseline | Candidate |
| --- | ---: | ---: |
| Member matching the syntax tree | 3,717 | 3,751 |
| Stored range ending exactly at the member | 3,716 | 3,751 |
| Hint retaining `::` | 0 | 3,751 |
| Calls marked `resolved` | 244 | 12 |
| Resolved calls with comparable receiver and declaration owner | 161 | 12 |
| Of these, both owner and member names agreed | 22 | 12 |

The final two rows restrict the check to two segments and exclude `crate`, `self`, `super` and unknown receivers. `Self` stands for the enclosing `impl` type. A target joined by symbol ID must have just one syntax owner for that method name in its returned range. The baseline had 139 discrepancies. Aliases, traits and type inference can affect this comparison, so it cannot establish an error rate. The 244 baseline links were all `inferred`. The candidate had 12 `exact` links and 3,739 `unresolved` sites with `extracted` evidence. It retained 11 of the previous 22 name agreements and added one. The other 11 became unresolved, including nine across files and two involving traits.

We checked `src/relay_knowledge/application/code_repository/repository_set/query/mod.rs` separately. It contained nine calls to `new` on each of `BTreeMap` and `BTreeSet`, one on `OnceCell` and one on `Vec`. The baseline linked all 20 to `OverlayEvidenceIndex::new` on line 44 of that file. The candidate preserved their individual paths and removed all 20 links to the unrelated constructor.

## Checking concepts and citations against the source documents

We checked each Markdown file under `knowledge` against its Git blob at the pinned commit. PyYAML 6.0.3 `CSafeLoader` read the YAML header. We excluded `index.md`, `log.md` and files without a nonempty string `type`. For the body we used markdown-it-py 3.0.0 with CommonMark and tables. We took inline `link_open` destinations, excluding images, URI schemes and protocol-relative URLs. We stripped query strings and fragments, then decoded percent escapes as UTF-8. A leading `/` resolved from the chosen root. Other paths resolved relative to the document. We counted distinct directed file pairs only when both endpoints were concepts inside that root.

| Check | Independent parser | Candidate index | In both |
| --- | ---: | ---: | ---: |
| Concept file and type | 4,493 | 4,493 | 4,493 |
| Directed concept pairs from body links | 12,071 | 12,045 | 12,045 |
| Source records by document, `id` and `resource` | 18,529 | 18,386 | 18,386 |

Both readers excluded the other 125 files. The body-link row compares the complete scope of stored projections with an independent extraction. One `repo graph` call returns a bounded neighborhood. Raw local destinations differed in 34 concept files, including links outside the concept set. This comparison cannot establish correctness for all URLs or for answers.

A development build missed 38 directed concept pairs. Reading the complete bounded UTF-8 input recovered 11 pairs past 512 KiB in a 1,005,959-byte document. Distinguishing dollar amounts from formulas recovered one more. The remaining 22 and four pairs came from two documents with 256 retained destinations each, both marked `link_extraction_truncated`. All source differences came from a single document with 399 entries. Its first 256 records matched in order and content, with `source_extraction_truncated` set. Source documents and extraction limits were unchanged.

We then queried each of the 12 recovered destinations at depth one under `knowledge` with limits of 100 nodes and 200 edges. All 12 CLI requests returned the incoming link in its original direction. Focusing on each of the three capped documents also exposed the corresponding truncation flag in its node details.

For the 81-document scope we independently traversed concept pairs in both directions to depth two, then attached source leaves. We ran `repo graph` once per concept with a 100-node and 200-edge budget. In 78 of 80 queries, all nodes, distances, directed edges and source IDs matched. Two neighborhoods needed 106 and 107 nodes and both correctly indicated truncation. We checked 2,309 returned nodes and 2,559 edges including repetitions across neighborhoods. Their union covered all 69 distinct body links between concepts and all 330 distinct source relationships.

A loopback MCP Streamable HTTP test used eight focus documents. In the 81-file scope we kept the original focus and took the first seven other concepts by ascending SHA-256 of the UTF-8 repository-relative path. For each, we used depth two, 100 nodes and 200 edges, setting `RELAY_KNOWLEDGE_MCP_MAX_CONTEXT_BYTES` to 1, 2, 4, 8, 16, 32, 128 and 256 KiB in turn. All 16 requests at 1 and 2 KiB returned `limit_exceeded`. The other 48 responses fit the compact JSON budget for `structuredContent`. Of these, 26 reported truncation and one used exactly 8,192 bytes. We recomputed reachability and shortest distances. Every retained distance, edge kind and directed endpoint agreed with the corresponding CLI neighborhood. The 22 untruncated results matched all CLI nodes and edges. These byte thresholds depend on the data.

## Reproducible complete graph fixture

This Bash example creates 4,096 small documents totaling 597,328 bytes in a temporary directory. The Git tree is `f79e09ca7b7bc469aac2a792ba34b4574861d62d`. Each document has three local links and a source identifier shared across groups. Use Python 3, Git and the release build under test on `PATH`. The example domain is an identifier. No URL is fetched.

```bash
set -euo pipefail
scratch="$(mktemp -d)"
export RELAY_KNOWLEDGE_HOME="$scratch/state"
export RELAY_KNOWLEDGE_SEMANTIC_BACKEND=local RELAY_KNOWLEDGE_VECTOR_BACKEND=local
git init -q -b main "$scratch/repo"
cd "$scratch/repo"
python3 - <<'PY'
from pathlib import Path
for group in range(4):
    root = Path(f"kb/p{group}")
    root.mkdir(parents=True)
    for i in range(1024):
        text = (
            f"---\ntype: Note\ntitle: Page {group}-{i}\n"
            f"sources:\n  - resource: https://example.org/items/{i}\n---\n"
            f"[next]({(i + 1) % 1024:04}.md)\n"
            f"[jump]({(i + 32) % 1024:04}.md)\n"
            f"[bridge](../p{(group + 1) % 4}/{i:04}.md)\n"
        )
        (root / f"{i:04}.md").write_bytes(text.encode("utf-8"))
PY
git add kb
git -c user.name=fixture -c user.email=fixture@localhost -c commit.gpgSign=false commit -qm 'Linked Markdown controls'
commit="$(git rev-parse HEAD)"
git rev-parse 'HEAD^{tree}'
relay-knowledge repo register "$PWD" --alias corpus --path kb --format json
relay-knowledge repo index corpus --ref "$commit" --format json
relay-knowledge repo status corpus --expect-commit "$commit" --require-path kb/p0/0000.md --format json
for root in kb/p0 kb; do
  relay-knowledge repo graph corpus --focus kb/p0/0000.md --ref "$commit" \
    --path "$root" --depth 2 --edge-limit 100 --format json
done
```

An independent check enumerated three patterns of directed concept links from the generator, selected concepts reachable in either direction within two hops and added their cited sources. It compared node identities and kinds, directed endpoints and relationship types in both versions, as well as hop distances reported by the candidate. On the 1,024 documents in `kb/p0` both builds returned 13 concepts, 13 sources, 16 concept links and 13 citations. At `kb` the baseline hit its document count limit. The candidate read all 4,096 projections and returned 24 concepts, 13 sources, 36 concept links and 24 citations without truncation. Both builds completed indexing with full integrity.

### Independent checks of connecting edges

A separate 24-page graph had cycles, backlinks, 87 directed concept links and 45 citations. Each page linked to its two ring neighbors. Starting with zero-based page `i`, if `i % 4 != 2`, sort the other pages `j` by the SHA-256 digest of the UTF-8 string `i-j`. Add the first `i % 4 + 1` pages to the target set, dropping duplicates. Source identifiers came from the set of `i % 5` and `(3 * i + 1) % 7`, so pages could share a source.

Use each page as a focus with depth 1 and 2. For each depth the eight node and edge caps were `(1,1)`, `(2,200)`, `(100,1)`, `(4,3)`, `(7,2)`, `(8,11)`, `(100,23)` and `(100,200)`. We independently computed shortest concept distances from the generator, treating sources as leaves. Of the 384 queries, 320 were truncated. Checks covered direction, endpoints, caps and the truncation flag. Each of the 2,365 returned non-focus node occurrences retained an original edge to the previous hop. Every reported distance matched the untrimmed graph.

## Larger samples with parse limitations

Nine Markdown files and three code-scope files had partial or text-only coverage in both builds. The numbers below describe costs on these workloads only. Every query checked the corresponding tree, scope and commit.

| Case | Baseline p50 | Candidate p50 | Baseline p95 | Candidate p95 |
| --- | ---: | ---: | ---: | ---: |
| Large scope · Graph, 4,618 documents, 100 edges allowed | Over limit | 217.61 | Over limit | 226.34 |
| Large scope · Graph, 81 documents, 100 edges allowed | 530.81 | 95.56 | 544.02 | 101.61 |
| Large scope · Graph, 81 documents, 3 edges allowed | 539.49 | 95.91 | 549.51 | 103.21 |
| Large scope · `new` | 4,097.91 | 1,580.57 | 4,484.07 | 1,795.87 |
| Large scope · `code_repository_status` | 1,462.49 | 327.12 | 1,546.01 | 373.08 |
| Large scope · `project_okf_neighborhood` | 457.50 | 243.06 | 482.50 | 267.52 |
| Large scope · `parse_indexed_file` | 581.08 | 291.39 | 628.89 | 341.42 |
| Large scope · `language:rust path:application codegraph_context` | 522.50 | 269.36 | 565.03 | 282.18 |
| Large scope · No match | 567.15 | 499.00 | 601.09 | 520.32 |

The full document read exhausted the baseline source byte budget. The candidate examined 4,618 projections and returned 100 nodes and 100 edges with truncation flagged. For the common name `new` the number of expansion seeds went from 3 to 1 and retained paths went from 0 to 3, covering callee, caller, import. The evidence pack used 8,029 bytes. Common names still need owner checks. More paths alone cannot establish precision. Repeated runs checked identical nodes and edges or compact evidence packs. Candidate checks also verified each hit’s commit, tree and scope, the pairing of paths with hints and the actual JSON byte count.

Two additional spot checks used the baseline revision. For `project_okf_neighborhood` and `parse_indexed_file` the baseline graph paths included only callees. The candidate also preserved a `resolved` caller edge in each case. The returned locations contained the calls at `src/relay_knowledge/application/code_repository/repository_graph/mod.rs` line 63 and `src/relay_knowledge/code/index/deleted_symbols/mod.rs` line 219 respectively. These lines refer to `6b5dc086`. Both spot checks were separate from the 32-function sample.

## Indexing costs

| Sample (files) | Index seconds, baseline → candidate | Change | Peak RSS (MiB) | SQLite pages (MiB) |
| --- | ---: | ---: | ---: | ---: |
| Markdown (81) | 1.28 → 1.31 | +2.3% | 74.9 → 73.4 | 13.64 → 13.80 |
| Code (272) | 4.22 → 3.33 | -21.1% | 266.1 → 221.8 | 137.45 → 108.20 |
| Generated (4,096) | 3.37 → 3.49 | +3.6% | 196.3 → 198.3 | 43.45 → 44.38 |
| Markdown (4,618) | 15.57 → 16.73 | +7.5% | 1,202.6 → 1,261.8 | 571.31 → 578.77 |
| Code (2,096) | 28.10 → 21.14 | -24.8% | 805.5 → 751.3 | 899.24 → 717.16 |

SQLite sizes use page count times page size, including free pages and excluding WAL and temporary files. Checks matched paths, languages, Git blobs, parse status and lengths per file, plus total symbols and chunks. Total references changed by 38,385 → 25,400 for 272 files and 250,747 → 168,168 for 2,096 files. The reductions matched the numbers of duplicate call records removed. The 4,618 documents used 6,431,741 projection bytes and 616,200 additional path bytes. Short generated files used 895,992 projection bytes, more than their combined source text. Extracting relationships during indexing can reduce read costs at the expense of additional writes, storage and peak memory. Three-run indexing medians describe this run only.

To check variation in elapsed time and peak RSS, we added seven pairs of cold builds per complete scope after timing the queries. This table includes the original three pairs, for ten in total. Each build used a new data home and each version ran first five times. Medians follow baseline → candidate order. Memory is in MiB.

| Files | Index seconds | Change | Median peak RSS | Baseline range | Candidate range |
| --- | ---: | ---: | ---: | ---: | ---: |
| 81 | 1.250 → 1.300 | +4.0% | 70.5 → 73.7 | 67.9–76.0 | 68.9–76.5 |
| 272 | 4.205 → 3.445 | -18.1% | 271.3 → 220.7 | 265.3–284.9 | 218.0–226.0 |
| 4,096 | 3.445 → 3.470 | +0.7% | 160.2 → 180.6 | 159.1–196.9 | 161.3–199.9 |

## Query and indexing memory checks

Six additional CLI processes per successful query measured peak RSS using `/usr/bin/time` with alternating build order. Values are medians in MiB. Each run checked the evidence against the timed responses. Failed baseline reads had no comparable answers and were excluded from memory measurements.

| Query | Baseline | Candidate |
| --- | ---: | ---: |
| Graph, 81 files | 33.5 | 29.9 |
| Code, 272 files, `new` | 135.1 | 174.4 |
| Generated graph, 1,024 files | 31.5 | 31.0 |
| Generated graph, 4,096 files | Over limit | 40.2 |
| Diagnostic graph, 4,618 files | Over limit | 85.5 |

To examine memory variability during indexing of the larger document bundle, three additional pairs of builds sampled the CLI through Linux `/proc/<pid>/status` about every 50 ms. For each run, we took the sample with the highest RSS and recorded its anonymous and file-backed components. Columns show separate medians in MiB. Sampling can miss brief spikes and component medians need not add up to the median total. These runs are outside the timing table.

| 4,618-file index | Sampled peak | Anonymous pages at peak | File-backed pages at peak |
| --- | ---: | ---: | ---: |
| Baseline | 1227.2 | 1093.0 | 108.5 |
| Candidate | 1256.5 | 1110.4 | 119.0 |

The [Linux RSS and PSS definitions](https://docs.kernel.org/filesystems/proc.html) help interpret the cost of overlapping reads. SQLite can [map database pages into memory](https://www.sqlite.org/mmap.html). RSS counts resident mappings and PSS apportions shared pages. In six additional alternating pairs for `new`, we sampled each CLI process through `smaps_rollup` about every 20 ms. At the highest RSS sample of each process we recorded its simultaneous PSS and components. Columns show separate medians in MiB. Component columns omit shared memory. These figures cannot measure the change in total physical memory used by the host.

| Files | Sampled RSS | PSS | Anonymous PSS | File-backed PSS |
| --- | ---: | ---: | ---: | ---: |
| 272 | 136.9 → 175.1 | 133.5 → 114.2 | 13.3 → 12.4 | 99.4 → 80.4 |
| 2,096 | 337.8 → 308.8 | 334.4 → 305.5 | 125.5 → 100.1 | 187.1 → 183.5 |

## Choosing concurrency for follow-ups

Two exploratory builds used the corrected entry ordering with one or two concurrent projections. Their SHA-256 digests were `1babf1f5b14b97cdd112a3dd59c3b956fc1eedd97ac8a0ffe8269595f3f38e6a` and `80dfae8571b53bb4c5570ceda2a04f4bcbc2b7f831f3ee6e66800350581bc4ae` respectively. This section records the evidence used to select a policy. The main tables time the final candidate separately.

The 272-file scope used `new`, `code_repository_status`, `from`, `default` and `open`. The 2,096-file scope used `new`, `code_repository_status`, `project_okf_neighborhood`, `parse_indexed_file`, the filtered `codegraph_context` query above, `default` and `build`. Each build ran four times per case in alternating order with an 8,192-byte budget. On the smaller scope `new` took a median 387 ms with one projection at a time and 296 ms with two. The larger scope took 1,631 and 1,833 ms respectively, with medians of 327 and 563 MiB peak RSS. This exploratory comparison included the startup cost of the measurement process.

The final policy runs follow-ups sequentially only when the primary window fills and the first three hits contain different canonical symbols sharing a search name. A replay of all 12 cases selected one at a time for two cases and allowed two concurrent projections for the other ten. All three schedules returned identical entry points, related symbols, graph paths, hints, business context and excerpts. This checks evidence preservation. The optimal concurrency on other repositories remains workload dependent.

These scheduling experiments predate the changes to Rust receiver binding and callee selection. Use the main table for the current implementation. The experiment isolates scheduling choices within those earlier builds.

## Upgrade and rollback check

A release build of the baseline created a three-document SQLite index. Two opens by the candidate added the nullable column just once and left all three projection values SQL NULL. Although status showed `fresh` at the intended commit, checking the old fact version returned `invalid_scope` and `readiness.ready=false`. A normal `repo index` of the same commit parsed all three documents under a new scope ID and restored readiness. Both original directed edges were preserved. Reopening the pre-upgrade backup with the old binary reproduced the original graph.

On a disposable copy of the rebuilt database, the test cleared the three optional projections to simulate absent data in a current-version scope. An incremental update changed the focus link and added its new target. Two of four documents now had projections. The mixed snapshot used `indexed_markdown` and returned exactly the same nodes and edges as a separate `indexed_okf_v1` full build. A historical read still returned the original graph. This simulation is confined to the test fixture. For an upgrade use the [documented rebuild and rollback procedure](../03-architecture-specs/19-installation-release-and-upgrade.md).

In a separate three-path update the local CLI and a loopback HTTP service agreed on both historical and current graphs. The test used a Unicode path, a percent-encoded backlink, a changed target and a deleted source. Exact-commit status checks covered success, a different revision, an out-of-scope path and a missing file.

A temporary Git SHA-256 repository exercised readiness with an uppercase 64-digit commit, a Chinese path and a backslash-separated path. Both files were identified in that snapshot. A percent-encoded link between two dollar amounts was discoverable from its destination. Code context retained both call directions at the same commit.

Five independent runs used 1,538 Markdown documents each. Each run published two successive updates, each replacing a target and changing a link to it. All ten updates completed on the first attempt. Before, during and after each update we alternated the requested revisions, checking 64 exact paths at a time. In 95 of 177 status reads the requested commit differed from the publication. All 95 reported the mismatch and the missing file. All 100 status reads showing `indexing` reported `not_fresh`. These two sets overlap. All 75 graph reads matched the requested commit, tree and target file. Concurrent read counts depend on scheduling.

During development the second concurrent update hit a SQLite lock after four batches had written all 1,538 files. The checkpoint was `finalizing:software_projection:v3:lifecycle`. The previous revision remained readable. After the recorded retry time a second attempt on the same task completed under a new generation. Each revision returned its own target. A new two-connection regression test reproduced extended SQLite error 517 before the change. With the fix a valid lease permits completion in the same attempt. If the lease expires the old writer stops at the existing checkpoint. The concurrent observation recorded a lock error without its extended code.

A separate check compared `repo context` for 18 byte limits between 1,023 and 262,145, each with and without `--no-code`. The local and remote CLIs returned identical evidence and truncation for 32 valid requests and rejected all four out-of-range cases. The check measured actual compact JSON sizes, matched paths to hints and checked the commit, tree, scope, repository, language and directory of each hit. At the 5,948-byte boundary the full excerpt-free pack fit exactly. Reducing the budget by one byte removed one overlapping text window. These are local compatibility checks on Linux.

A further 19 budgets for `mean_evidence_score` were tested with and without excerpts. All 38 pairs of CLI and HTTP responses had identical packs and truncation flags. With excerpts enabled, 2,983 bytes held an incoming edge and a separate reference. At 2,984 bytes the pack retained both directions and the caller hint’s `call_site_line_range` pointed to line 5. At 3,813 bytes the standalone reference fit again. The corresponding thresholds with `--no-code` were 2,936 and 3,765 bytes. Checks included one byte above and below each threshold. The exact thresholds depend on the fixture and path lengths.

A separate interruption during development left an expired worker lease after 4,785 paths in ten batches, at `finalizing:software_projection:v3:publish`. The second attempt acquired a new publication generation while retaining the task, input fingerprint, commit, tree and scope. The final checkpoint was `completed`. This observation informed the recovery regression test and was excluded from timing.

## Independent regression checks

The two `fast` jobs in the [CI workflow](../../../.github/workflows/benchmark-checks.yml) ran `performance` and `agent_workflows` separately in an isolated checkout with `--use-current-candidate` and generated repositories. The [self-iteration guide](https://github.com/coolplayagent/relay-knowledge/blob/fca000905707f4915d2a3cad46475958ac828fc0/tools/self_iteration/README.md) describes the pass criteria. The separately compiled release binary had SHA-256 `89f06a7848e90041f0281e50b11ac2777ef5b628c2f20a7ab6764c8854435b91` and the same Rust source digest as above.

| Selected category | Gates passed / run | Cases passed / run | Persistence suite, elapsed / limit (ms) | Skipped suites |
| --- | ---: | ---: | ---: | ---: |
| `agent_workflows` | 60/60 | 19/19 | 7,204 / 30,000 | `file_fixtures`, `research_judge` |
| `performance` | 73/73 | 24/24 | 6,898 / 30,000 | `agent_workflows`, `research_judge` |

Counts include shared checks in each run. All six agent workflows passed. The 3,584-byte case retained both resolved directions and the exact call on line 5 in 126 / 3,000 ms (elapsed / limit), with no text fallback. The 4,800-byte `--no-code` case retained caller and callee evidence in 138 / 3,000 ms (elapsed / limit). The text fallback ratio and its maximum were both zero. In an earlier evaluation with five workflows, a candidate that retained overlapping windows had one fallback in five hits. It failed both the case and the key metric budget, confirming that the zero maximum was enforced.

The performance fixture supplied 1,024 target files and one discovered dependency. Cold indexing parsed all 1,025 files. Elapsed time / limit in ms was 1,102 / 12,000 for cold indexing, 1,298 / 13,000 for registration plus cold indexing and 1,347 / 3,000 for incremental initialization with historical reuse. Incremental work changed three paths, read two blobs and parsed two files. Both jobs included the 30-second persistence suite, covering interruption recovery and a backlink from the last of 2,049 projections with reads of chunk contents denied. These runs cover the selected categories only. Full competitive and release evaluations remain outside this comparison.

### Extended checks and Java implementation candidates

A separate `fast` run selected `foundational,competitive,semantic_vector,performance`. It used 26 generated repositories from the [case manifest](https://github.com/coolplayagent/relay-knowledge/blob/fca000905707f4915d2a3cad46475958ac828fc0/tools/self_iteration/cases.json) and its shards, excluding the separately tested `agent_workflow_fixture` and external repository sets. The case limit was 256 and concurrency was four commands, one repository and one query. The report also included `semantic_vector` for 27 entries in total. The candidate passed 627 gates and 221 cases. This group omitted `research_judge`.

Build `2d95faa7f500ccdbf5ff34641159172aeea4d171cec1db47dcc3773c4bab4ca0`, before Java factory evidence, passed 627 gates and 220 cases. Only `java_syntax_callees_factory_dispatch_flow` failed. On tree `f286c250670fdb44ae0fc0b06e00ae720c60663e` both the baseline and that build returned three calls. The candidate retained their order and the unresolved `create().handle`. The fourth result located the implementation declaration at lines 8–11 in `AnnotatedService.java` and marked it `inferred`. Both required pieces of evidence appeared in sequence.

A separate 266-file Java syntax fixture queried `prepare().store(item)` in `ArchiveRunner.submit`. Another 100 classes in the directory and 160 in a neighboring directory had the same method name. Distractors included a different package, a different type argument and an absent `@Override`. Only `ArchiveAdapter` appeared as an implementation candidate. Hiding the interface with file or inline path filters removed the candidate. After deleting the interface and indexing the new commit, reading the older revision reproduced its original results. The call in both snapshots kept a null target ID. This checked visibility and inference labels without compiling or executing Java.

### Content limits in the original knowledge base

A separate read-only check of the full `knowledge` directory completed 4,785 files in 10 batches with no skipped files or directories. Seven Markdown files exceeded the file size limit and retained only text, two Markdown parses were partial and 13 other files retained only text. `repo status --expect-commit` reported both `incomplete_content` and `degraded` even though the required file was present. The [research note](../04-research/13-snapshot-evidence-and-graph-retrieval-budgets-2026.md) covers the separate map history check.

None of the 22 diagnostic paths fell in the 81-document sample. The other formats were 12 TSV files and one ignore file. Replaying the two partial Markdown inputs with the pinned `tree-sitter-md` isolated all errors to consecutive pipes inside table cells containing inline code. They occurred on line 24 of `gao-reward-model-overoptimization-gold-proxy-bon-ppo-kl-boundaries-icml23.md` and line 50 of `rea-reverse-engineering-mcp-2026.md`. Escaping only these pipes in memory as shown in [GFM table example 200](https://github.github.com/gfm/#example-200) removed all parse errors. The indexed input retained its original diagnostics. The reference repository was left unchanged.

[Back to benchmark and evaluation records](README.md)
