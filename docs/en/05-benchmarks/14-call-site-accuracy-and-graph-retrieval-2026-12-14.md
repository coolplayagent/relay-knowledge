# Call Sites, Symbol Identity and Graph Retrieval (2026-12-14)

[English](14-call-site-accuracy-and-graph-retrieval-2026-12-14.md) | [中文](../../zh/05-benchmarks/14-call-site-accuracy-and-graph-retrieval-2026-12-14.md)

Can a short answer identify the right declaration and show both call directions? We compared the original checkout (Base), the earlier prototype (A.13) and the working tree (C). The follow-up uses the same snapshots and label rules as [A.13](13-snapshot-graph-retrieval-2026-12-13.md). We used some of the misses from that comparison to guide improvements. This is a regression check on known inputs. New repositories may give different results.

With an 8 KiB budget and excerpts enabled, 464 of 516 Rust queries in C showed both call directions, up from 319 in Base and 460 in A.13. In 223 queries both directions also had a resolved edge, up from 144 and 204. **All 516 answers were truncated.** In a separate Python test with one slot, naming the class or enclosing function gave the right first definition in 131 of 131 queries. The earlier v5 reader succeeded in 65.

C lowered both median and p95 [CLI latency](#paired-cli-reads) in all 15 workloads that both builds completed. A fresh index of 4,618 Markdown files took 6.9% longer. We also checked [concurrent reads](#concurrent-reads-against-a-running-service), [coverage of the original knowledge base](#limits-of-the-original-knowledge-base) and [upgrades from older indexes](#regression-checks-and-upgrade).

Pin the commit and check `readiness` before interpreting any match. Use `symbol` for identity and `definition` for declarations. Add a known owner before asking for `callees`. Check each call against its source bytes. A file filter on `callers` narrows the calling files. See the [evidence workflow](../../../skills/relay-knowledge-cli/references/evidence-workflows.md) and the [research notes](../04-research/13-snapshot-evidence-and-graph-retrieval-budgets-2026.md).

## Builds and inputs

The baseline was `6b5dc0860a850b4a6d59243a935fb87a7118399a`. We read `superpod` at `5ca997df87f3e9762f39d227d45da972809f069f` without editing the source repository. The host and build flags match [A.13](13-snapshot-graph-retrieval-2026-12-13.md). Both main executables report 1.1.22. The Rust source digest of the working tree for C is `37c7eec244efad4490085e868b037923fc4828fef041a637cb4682f4849927c4`, computed using the sorted `src/**/*.rs` method shown there. The executable digest also depends on the build environment.

| Build | Executable SHA-256 |
| --- | --- |
| Base | `379920450aa21d436bc997c1a09d863ab2cd3b7dded6f1aeb2cb9082edd14628` |
| A.13 | `5678c26683912ad85df290d23c90e4ea50d8b729a2848efdc6f91fac6b6b2dbe` |
| R | `f5ebac020cdc7e4993c5d94dd61fec5b8ee86d8e4bd201b228011c2683dd35b1` |
| v3 | `89fea74279cf99bcd2c6e305feaa71684a18844950991093d76487028fc5ab03` |
| v4 | `4afa78fa2b73b2c873f0953c7da079f5218bb605b37409b206bcd17e623b078d` |
| P | `b3d02869c2a599b04a8c50f1f7fba2f129a79590844dedeadc73888a17c5defb` |
| D | `d160d5a5f96d3f1fd77ad326039c4a00e66364a0b31bae85820dd3619f43c334` |
| T | `adafc8ca8f03b9f4cb05a561a0044e29817108ad3c0410d0d6342167e8ea491f` |
| C | `3324ffb8a85fe7b80d88c3de0e78daa987385ddaec3d69871d9ce9ccfcc40f5e` |

R changed selection on the A.13 index. The v3 and v4 fact versions corrected Rust calls and macro bindings. P introduced Python call-site facts at v5. D stopped assigning a file's first symbol ID to other source matches. T checks qualified names and exact-symbol limits and fixes generic declaration detection. C adds Rust type member lookup and preserves query filters over HTTP. P, D, T and C use the same v5 fact format. The letters identify experimental builds within this report.

## Rust context at three budgets

We replayed 390 functions in `application` and 126 in `domain`, separate from the first 32 examples. Each build had 3,096 responses across three budgets and two excerpt settings. The [selection and matching rules](13-snapshot-graph-retrieval-2026-12-13.md) use syntax from `syn`, a unique declaration, an incoming call in the same file and an outgoing call. `repo context` used the full revision, the function name and a limit of 12. Off means `--no-code`. For C we reserialized the evidence in compact UTF-8 JSON and checked `context_bytes` and the revision on individual hits.

Arrows show Base → A.13 → C. The “Both sites” column counts answers with a matching location in each direction. “Both resolved” also requires the index to label both edges `resolved`. These are static bindings. The last two columns count truncated responses and occurrences of `call_site_line_range` in C. All C responses retained the entry declaration.

| Scope (count) | Excerpts | KiB | Both sites | Both resolved | Truncated | Site hints |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| `application` (390) | On | 4 | 0 → 260 → 271 | 0 → 132 → 146 | 390 | 339 |
| `application` (390) | On | 8 | 233 → 342 → 346 | 105 → 144 → 161 | 390 | 0 |
| `application` (390) | On | 16 | 307 → 378 → 380 | 161 → 157 → 175 | 318 | 0 |
| `application` (390) | Off | 4 | 0 → 262 → 273 | 0 → 132 → 146 | 390 | 318 |
| `application` (390) | Off | 8 | 241 → 342 → 346 | 112 → 144 → 161 | 322 | 0 |
| `application` (390) | Off | 16 | 307 → 378 → 380 | 161 → 157 → 175 | 12 | 0 |
| `domain` (126) | On | 4 | 0 → 88 → 88 | 0 → 53 → 55 | 126 | 100 |
| `domain` (126) | On | 8 | 86 → 118 → 118 | 39 → 60 → 62 | 126 | 0 |
| `domain` (126) | On | 16 | 114 → 121 → 121 | 60 → 60 → 62 | 104 | 0 |
| `domain` (126) | Off | 4 | 0 → 91 → 91 | 0 → 53 → 55 | 126 | 76 |
| `domain` (126) | Off | 8 | 93 → 119 → 119 | 45 → 60 → 62 | 89 | 0 |
| `domain` (126) | Off | 16 | 114 → 121 → 121 | 60 → 60 → 62 | 6 | 0 |

At 4 KiB with excerpts, the three builds returned both sites in 0, 348 and 359 queries. The corresponding resolved counts were 0, 185 and 201. The 833 hints in C covered 439 distinct site bindings in 103 Git blobs. We checked file, byte and line ranges, caller, target, resolution and confidence against the same snapshot in the call and reference tables. A hint is a compact pointer to an already returned caller. It adds no extra edge.

Smaller answers can change which evidence is visible. For `validate_marker` at 4 KiB, the resolved `FeedbackError` constructor took the slot previously held by `contains`. Capitalized constructor calls fall outside the scoring rule. At 8 KiB without excerpts, `prepare_full_plan` showed a qualified caller in a different file. On the full 8 KiB run with excerpts, 23 application queries lacked their same-file caller. A separate `callers` query restricted to that file with a limit of 20 recovered all 23. Such a filter would exclude cross-file callers.

Two apparent losses relative to Base concern `parse_version_component` and `validate_archive_ref_shape`. Both call `.parse::<u64>()`. Base linked them to an unrelated `parse` in the update configuration module. Dropping that binding reduces the counted matches and avoids an incorrect target. At 16 KiB with excerpts, the number of application queries with both directions resolved rose from 157 in A.13 to 175 in C, compared with 161 in Base.

A separate check for `drain_pipe_limited` found two misleading occurrences in `.map(|pipe| …)` on lines 34 and 38 of `application/service/lifecycle_plan/process_runner.rs`. The generic declaration spans lines 81–101. C returned that declaration alone with limits of one and twelve, and retained it at all three context budgets. The source check now distinguishes callback arguments from generic function signatures. New unbound text stays below the best verified declaration of the same name.

### What changed in the ranked list

In a follow-up on the A.13 index, 23 inspected callers had a bound outgoing target at ranks 5–13. This set was selected after seeing the results. With a limit of four, R kept the first three positions for all 516 functions and changed the fourth for 24. It reserved one place when the earlier choices were unbound sites from the same multiline caller, file and snapshot. This reused already retrieved candidates. All 23 examples gained a bound target. Three were constructors outside the lowercase scoring rule. The additional case exposed a false binding from `json!` to an ordinary method. The macro check below addresses that error.

### Compare source spans with persisted edges

An independent `syn` traversal covered 2,093 Rust files in the 2,096-file code scope. We checked original source bytes for 85,069 method names. In Base, 82,579 sites each had two rows and 2,490 generic method calls ended after the type arguments. C had exactly one row covering the exact identifier at each method call site. We also checked 131 generic path calls and eight parenthesized function fields. The closure in `paths/windows_storage.rs` on lines 232–247 no longer acquires a second call named after its inner `format!`. The actual macro remains.

A separate traversal found 24,348 macro invocations. A.13 recorded 24,143. Of these, 929 were linked to ordinary functions or methods and 641 were ambiguous. C retained the 205 qualified invocations as well. In C the call and reference rows agreed at all 24,348 sites. Only 96 local macro targets were bound. The other 24,252 stayed unresolved. This conservative rule avoids claiming a value call for a macro. It cannot determine expansion results or all cross-file macro targets.

On the same 2,096-file input, persisted call rows changed from 249,970 to 167,595. Removing 82,579 duplicates and one spurious closure call, then adding 205 qualified macro invocations, accounts for the entire change. After accounting for these changes and normalizing byte ranges, the sets of terminal positions agreed. For reproduction, the `syn` method list described in A.13 has SHA-256 `2b41cb2170189e436ccc58f7c63579a9867057bf5be21afe8237716f0e62873b`. The tab-separated macro list has SHA-256 `150ae6215164e8e680792cb970cca63504ced0b8f567e2ae79ba79a691413e49`. Its columns are path, final name, start and exclusive end byte, one-based line, path start byte and a lowercase qualification flag.

All 373 prior short-name and direction pairs still had a first-position match. The macro corrections added `select`, `warn` and `json` to the caller sample. We kept the original denominator for comparisons.

### Checking a third Rust directory

After building T we applied the same syntax rules to all 188 Git files under `src/relay_knowledge/interfaces`. We kept all 227 eligible names. They had 492 incoming and 2,067 outgoing sites. Sorting the names by the SHA-256 of each name, appending LF to each and hashing the concatenation gives `5fdfa20f02e277e1c8402b1823710f701d3b63357fc9f92685d641b8427d1f1e`. We inspected this sample before designing the Rust method lookup below. It provides a separate context check in the same repository.

| KiB | Both sites | Both resolved | C truncated | C site hints |
| --- | ---: | ---: | ---: | ---: |
| 4 | 0 → 144 → 151 | 0 → 92 → 105 | 227 | 188 |
| 8 | 139 → 198 → 202 | 81 → 101 → 114 | 227 | 0 |
| 16 | 171 → 216 → 220 | 105 → 105 → 118 | 175 | 0 |

With excerpts enabled, each build returned 681 packs. C located the entry in all 681. We matched 188 distinct hints against 41 Git blobs. One 8 KiB query, `string_array_field`, lost a matching outgoing site relative to Base. The selected `WebError::bad_request` is a real qualified call in `interfaces/web/operation_request/mod.rs` (lines 336 and 344). It displaced `.collect()`. The original scoring rule excludes qualified paths. We kept that miss.

The independent qualified-call check covered 2,100 sites (`a93055cd4188fc9feff0b674f260ae6a01d914291bfef953241a45687dc8d50c`). Correct final member names rose from 2,073 to 2,100 and exact spans from 2,071 to 2,100. Base marked 461 targets resolved. Of the 285 with comparable written and indexed owners, 71 disagreed. In C all 42 resolved targets had comparable, matching names. This leaves **2,058 unresolved**, including 313 with only one cross-file declaration of the same owner and member names in this scope. That coincidence cannot establish the effects of imports, aliases or traits.

### Finding an inherent method by type

We compared T and C on the same three T indexes. We verified 599 Git blobs, then used `syn` 2.0.117 to visit `impl` blocks with a path type and no qualified self type (`qself`). We wrote one tab-separated record per method in file and syntax order, using sorted paths. Fields were path, `inherent` or `trait`, final type segment, method name, line, start and exclusive end of the name in bytes, exclusive block end and type segment count. The 876 LF-terminated rows have SHA-256 `c2c41e7eca8326601d987f26c3149caa6c719f55e4d8bda280f6daa6131dc640`.

Group by file, type and method. Use two ASCII identifiers, an uppercase initial for the type and exclude `Self`. The 875 groups include 731 with an inherent method and 144 with only trait implementations. Run `repo query code --ref "$commit" --path "$file" --kind "$kind" --query "lang:rust $type::$method" --limit 4 --format json`. Each result must have the expected file and publication. A match needs the indexed symbol ID, its exact byte range covering the name and the correct method block end. Unbound text receives no credit.

| Build | Query | First correct | Any in four | Other symbol rows | Unbound rows | Trait-only groups with hits |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| T | `symbol` | 16 | 227 | 635 | 0 | 75 |
| T | `definition` | 16 | 629 | 1174 | 934 | 144 |
| C | `symbol` | 731 | 731 | 0 | 0 | 0 |
| C | `definition` | 731 | 731 | 0 | 0 | 0 |

The first four metrics cover the 731 groups with inherent methods. In C each group returned one method. For 531 the graph linked the method to a type. For 200 the written type matched but its declaration remained unresolved. Inspect `edge_resolution_state` on `type_owner`. It describes the owner, never the target of a call. Empty results for trait-only groups are expected for this lookup. Separate tests cover enum variants, similarly named owners and the 200-candidate bound. These numbers describe explicit file filters and this naming convention.

### Do the filters survive HTTP?

On a compiled Rust fixture we compared the same 20 cases with `lang:rust` and `--language rust`. In each of the 40 runs, local CLI, remote CLI and MCP `relay_code_query` returned the same normalized request, scope and ordered results. The cases covered two constructors named `new`, an implementation in a second file, two enums with `Waiting`, trait methods, wrong files, missing names and actual callers. A class symbol’s `line_range` can include up to 16 preceding lines. Check `byte_range` on the pinned file before citing the declaration.

During this check the earlier client had already extracted the inline filters. The server rebuilt the request from the remaining words and lost those filters. For `lang:rust Cache::new` the local client returned one method and the remote client returned four results. We compared the build immediately before the transport fix (H, `50fb1d6936a32a6e69d84714eb66fd7a30e6afb25ed6e9c8b5b40c1796cb6f72`) and C, using the same v5 data. For each pairing we checked 16 requests against local C, including kind, path, language and name restrictions, an explicit `--language` control and negative cases.

| Client | Server | Queries | Request differences | Scope differences | Result differences |
| --- | --- | ---: | ---: | ---: | ---: |
| H | H | 16 | 15 | 0 | 12 |
| H | C | 16 | 0 | 0 | 0 |
| C | H | 16 | 0 | 0 | 0 |
| C | C | 16 | 0 | 0 | 0 |

C preserves the original query for earlier servers and rejects conflicting filters. These compatibility checks cover only H and C.

## Python evidence from the knowledge base

We checked 360 Git blobs totaling 3,255,193 bytes under `sources/evidence`. The isolated Python tree was `73d60a121048824392be18a0bf730b93cb8b6e65`. The mixed index covered 1,550 of 1,564 paths, with diagnostics on 117 files. Both indexes had all 360 Python files parsed. We never imported or executed the files. The two checks below use different syntax traversals.

### Every syntactically named call

Python 3.14.4 `ast.walk` found 25,085 calls including decorators, signatures and anonymous functions. Of these, 12,902 called an attribute and 12,155 a name. The other 28 invoked 27 subscript results and one returned callable. Inner calls still count. For each directly named call we compared the file, identifier and exact UTF-8 byte range with the stored call and its reference. This measures named source sites. A callable selected at runtime may have a different target.

The v4 index had 37,986 rows per table. It recorded each attribute twice, attached 28 names to computed targets and missed a `type(obj)` call in an assignment. C had exactly 25,057 matching rows in each table in both scopes. The independent label hash is `fa1a3ba0b27245fa8a285f6e7885f38c2ba81e49f4811175ebe2c639878a585d`. Sort by path and end byte. Each UTF-8 line is a compact JSON array of path, end byte, identifier start byte, name, one-based end line, AST kind and expression start byte, followed by LF.

### Fixed short-name queries

We retained the 24,795 labels and the two name lists from A.13. These exclude decorators, signatures and `lambda` bodies. Each query used `--query 'lang:python <name>'`, a fixed revision and `--limit 4`. Arrows show A.13 → C. A match requires a call edge, the expected target or enclosing name, the end byte, file and line. C also matched the exact identifier start. The resolved column counts queries with a matching edge marked resolved. We count a file and end byte once per query. These are observations on the same Python files in two scopes.

| Scope | Direction | Names | First match | Match within four | Resolved match | Unique matching sites |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Python only | `callers` | 410 | 408 → 409 | 410 → 410 | 110 → 110 | 1,202 → 1,210 |
| Python only | `callees` | 132 | 126 → 126 | 131 → 131 | 37 → 39 | 431 → 431 |
| Mixed scope | `callers` | 410 | 408 → 409 | 410 → 410 | 110 → 110 | 1,202 → 1,210 |
| Mixed scope | `callees` | 132 | 126 → 126 | 131 → 131 | 37 → 39 | 431 → 431 |

The four caller slots gained 54 matching positions and lost 46 in each scope, a net increase of eight distinct positions. The callee slots exchanged three for three. Removing duplicate rows changes the window, so the count of matching rows can fall while the number of distinct sites rises. The two extra resolved callee queries were already present in v4.

The short query `results` returned no expected callee even with a limit of 20. The first `definition` pointed to lines 56–61 of `vllm-98dff2a-stream-choice-probe-2026-10-25.py`. Restricting `callees` to that file recovered the `SimpleNamespace` call. File scoping alone did not distinguish the two `map` methods in a different file. Qualifying `NgramFilterTransform.map` and `ShiftToInputsTargets.map` separated them. The first definition of `state` contained no labeled call. A definition match alone cannot establish outgoing behavior.

### Which owner does the definition belong to?

A query for a method such as `run` can retrieve different classes in one file. A previous fallback copied symbol IDs by file. This could give a real location the wrong owner. The corrected reader keeps a file ID within one publication. It can attach a source excerpt to a unique indexed declaration covering that identifier. A standalone text result has no symbol ID. Explicit owners constrain enrichment when the canonical name confirms all requested segments.

We grouped all 2,214 synchronous and asynchronous function declarations by file and name using the independent Python tree. There were 57 groups of size two to five, 141 declarations and 21 distinct names. With the isolated P database unchanged, every query fixed the revision, language and file. A location matched a declaration start line. Full spans additionally matched the entire AST byte range. A binding needed the requested name and the same start line as the stored symbol whose range contains the hit. The last two columns count returned rows. A wrong ID can coexist with a correct source location.

| Build | Limit | Rows | Located | Full spans | Bound | ID outside span | No ID |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| P | 4 | 220 | 140 | 96 | 103 | 73 | 0 |
| P | 20 | 266 | 141 | 141 | 141 | 74 | 0 |
| D | 4 | 140 | 140 | 136 | 136 | 0 | 4 |
| D | 20 | 141 | 141 | 141 | 141 | 0 | 0 |
| C | 4 | 140 | 140 | 140 | 140 | 0 | 0 |
| C | 20 | 141 | 141 | 141 | 141 | 0 | 0 |

For `symbol`, compare D → C with the same 57 groups. A prefix miss means the ordered symbol IDs disagree with the first N IDs at a limit of six. All groups fit in six slots. A small output limit used to send some exact names down the empty-result path even when the candidate window was complete. C ranks those candidates and truncates the result. It keeps the existing path and language checks, the bounded candidate window and the fallback for incomplete windows.

| Limit | Groups with hits | Symbols returned | D prefix misses | C prefix misses |
| --- | ---: | ---: | ---: | ---: |
| 1 | 9 → 57 | 9 → 57 | 48 | 0 |
| 2 | 42 → 57 | 84 → 114 | 15 | 0 |
| 3 | 50 → 57 | 111 → 132 | 7 | 0 |
| 4 | 56 → 57 | 136 → 140 | 1 | 0 |
| 6 | 57 → 57 | 141 → 141 | 0 | 0 |

Next, use the nearest enclosing class or function in each query, as in `Pump.run`. This gave 131 distinct file and owner-name requests. Five had three declarations each. The other 126 had one. We still required a start line from the requested owner. We counted each returned row under a different owner separately. These checks include the cases that prompted the fix.

| Build | Query | Limit | First matched | Any match | Rows | Other owners | With ID among these |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| P | `definition` | 1 | 65 | 65 | 131 | 66 | 66 |
| P | `definition` | 4 | 65 | 130 | 418 | 190 | 190 |
| P | `symbol` | 1 | 131 | 131 | 131 | 0 | 0 |
| D | `definition` | 1 | 65 | 65 | 131 | 66 | 0 |
| D | `definition` | 4 | 65 | 130 | 330 | 190 | 0 |
| D | `symbol` | 1 | 131 | 131 | 131 | 0 | 0 |
| C | `definition` | 1 | 131 | 131 | 131 | 0 | 0 |
| C | `definition` | 4 | 131 | 131 | 141 | 0 | 0 |
| C | `symbol` | 1 | 131 | 131 | 131 | 0 | 0 |

With four slots, one group of five `__init__` methods still needed a wider request. A limit of 20 returned all 141 distinct complete declarations. In a separate check of the 132 unqualified names, P returned 294 rows, seven carrying an ID outside its declaration for `fit`, `free`, `map` or `step`. C returned 275 rows in each scope. All 275 matched the full byte ranges and IDs of their indexed declarations. No ID was outside its declaration.

With a specified owner and a limit of four, C returned all 141 expected declarations without another owner's rows. This result applies when a matching indexed owner exists in the authorized window. If the owner is absent, verify any textual evidence separately. A bare name can remain ambiguous.

### Reproduce the method queries

Run this Bash example with Git, `jq` and the candidate CLI on `PATH`. It creates and removes one temporary repository and data home. First verify the Rust member and its caller, including a negative query for a missing owner. The last read requests the fifth Python class with just one result slot. All eight checks should print `true`.

```bash
(
set -euo pipefail
scratch="$(mktemp -d)"
trap 'rm -rf -- "$scratch"' EXIT
export RELAY_KNOWLEDGE_HOME="$scratch/state"
export RELAY_KNOWLEDGE_SEMANTIC_BACKEND=local RELAY_KNOWLEDGE_VECTOR_BACKEND=local
repo="$scratch/source"
git init -q "$repo"
mkdir "$repo/src"
for owner in Reader Writer Parser Buffer Emitter; do
  printf '%s\n' "class $owner:" '    def run_job(self):' '        return dispatch()' ''
done > "$repo/src/pipeline.py"
cat > "$repo/src/lib.rs" <<'RS'
pub struct Reader;
impl Reader { pub fn open() -> Self { Reader } }
pub struct Writer;
impl Writer { pub fn open() -> Self { Writer } }
pub fn load() -> Reader { Reader::open() }
pub fn save() -> Writer { Writer::open() }
RS
git -C "$repo" add src/pipeline.py src/lib.rs
git -C "$repo" -c user.name=Test -c user.email=test@example.invalid \
  commit -qm 'Add same-name methods in Rust and Python' --no-gpg-sign
rev="$(git -C "$repo" rev-parse HEAD)"
relay-knowledge repo register "$repo" --alias demo --path src --format json >/dev/null
relay-knowledge repo index demo --ref "$rev" --format json >/dev/null
relay-knowledge repo status demo --expect-commit "$rev" --require-path src/pipeline.py \
  --require-path src/lib.rs --format json | jq -e '.readiness.ready == true'
query=(repo query demo --ref "$rev" --path src/lib.rs --limit 4 --format json)
relay-knowledge "${query[@]}" --kind definition --query 'lang:rust Reader::open' |
  jq -e '(.request.query_language_filters == ["rust"]) and
    (.results | length == 1) and (.results[0] |
    .line_range.start == 2 and .edge_kind == "type_owner" and
    .edge_resolution_state == "resolved" and .edge_target_hint == "Reader")'
relay-knowledge "${query[@]}" --kind callers --query 'lang:rust Reader::open' |
  jq -e '(.results | length == 1) and (.results[0] |
    .line_range.start == 5 and .edge_kind == "call" and
    .edge_target_hint == "Reader::open")'
relay-knowledge "${query[@]}" --kind definition --query 'lang:rust Missing::open' |
  jq -e '.results | length == 0'
for limit in 1 4 5; do
  relay-knowledge repo query demo --kind symbol --ref "$rev" --path src/pipeline.py \
    --query 'lang:python run_job' --limit "$limit" --format json |
    jq -e --argjson n "$limit" '
      (.results | length) == $n and
      ([.results[].symbol_snapshot_id | strings] | unique | length) == $n'
done
relay-knowledge repo query demo --kind definition --ref "$rev" --path src/pipeline.py \
  --query 'lang:python Emitter.run_job' --limit 1 --format json |
  jq -e '.results[0] | ((.canonical_symbol_id // "") | endswith("Emitter.run_job")) and
    .line_range == {"start":18,"end":19}'
)
```

## Query latency and indexing cost

### Paired CLI reads

We repeated the [A.13 workloads](13-snapshot-graph-retrieval-2026-12-13.md) on the same host. All arrows below compare Base → C unless labeled otherwise. Each successful build and workload pair had a warm-up followed by 20 standalone CLI processes, alternating build order. This gave 640 measured successful reads. Time includes startup and JSON output. We checked repeatability within each build and used the median and the nearest-rank 95th percentile. “Limit” means Base reached the document count limit on the generated corpus or the source byte limit on the original corpus. We excluded these two cases from the paired count.

The original Markdown timings use a copy of the 4,618 Markdown files from `superpod` with paths and bytes preserved (Git commit `125da501eea5d07a312eac7cf4585b04ab853b8f`). The full `knowledge/` check below includes non-Markdown files too. The complete samples contain 81 Markdown files, 272 Rust files and 4,096 generated documents. The larger Markdown and code samples have nine and three files respectively with partial or text-only parsing. Their measurements describe these particular inputs. They cannot establish a complete-index performance pass. The small edge budget limits returned edges. It leaves the cost of reading and selecting from a large scope visible.

| Scope | Query | p50 ms | p95 ms |
| --- | --- | ---: | ---: |
| Small | Graph, 81 docs, ≤100 edges | 536.89 → 98.53 | 561.69 → 104.43 |
| Small | Graph, 81 docs, ≤3 edges | 537.52 → 95.27 | 546.14 → 102.96 |
| Small | `new` | 1,277.13 → 300.93 | 1,385.44 → 330.43 |
| Small | `code_repository_status` | 421.02 → 173.29 | 462.03 → 209.35 |
| Small | No match | 557.14 → 499.05 | 583.72 → 526.26 |
| Generated | Graph, 4,096 docs, ≤100 edges | Limit → 139.14 | Limit → 143.29 |
| Generated | Graph, 1,024 docs, ≤100 edges | 250.95 → 103.78 | 259.62 → 109.75 |
| Generated | Graph, 1,024 docs, ≤3 edges | 246.15 → 98.80 | 261.11 → 111.03 |
| Large | Graph, 4,618 docs, ≤100 edges | Limit → 218.56 | Limit → 226.92 |
| Large | Graph, 81 docs, ≤100 edges | 533.00 → 94.40 | 546.59 → 101.86 |
| Large | Graph, 81 docs, ≤3 edges | 536.86 → 94.53 | 553.81 → 104.90 |
| Large | `new` | 3,991.64 → 1,601.51 | 4,304.49 → 1,746.56 |
| Large | `code_repository_status` | 1,432.60 → 314.19 | 1,519.91 → 343.24 |
| Large | `project_okf_neighborhood` | 459.02 → 227.02 | 481.40 → 255.17 |
| Large | `parse_indexed_file` | 571.52 → 288.75 | 658.63 → 328.68 |
| Large | `language:rust path:application codegraph_context` | 527.92 → 274.62 | 542.32 → 309.48 |
| Large | No match | 542.01 → 482.14 | 573.83 → 513.49 |

Of 15 directly comparable workloads, C had a lower median in 15, a lower p95 in 15 and lower values for both in 15. For `new` the change in median was -76.4% on 272 files and -59.9% on 2,096. The two full-scope reads that exceeded the Base budget took 139.14 ms for the 4,096 generated documents and 218.56 ms for the 4,618 originals in C. The latter can return a connected neighborhood while still reporting partial content.

The `new` comparison includes a change in evidence selection. In both scopes Base expanded three seeds and filled the 8 KiB budget with ten entry points and no graph paths. C expanded one distinct name. It kept two entry points, three paths (caller, callee and import) and two related symbols. File coverage fell from ten files to five in the smaller sample and six in the larger one. Both builds reported truncation. Verify the owner and path before attributing any of these edges to a specific constructor.

### Building fresh indexes

Each build started with a new data directory for each run. The operating system page cache could remain warm. Registration was separate. We checked the durable task, completed checkpoint, indexed revision, content status and repeatable counts. Values are per-build medians. SQLite size is the page count times page size and excludes the WAL. The extra runs on complete samples check cold creation variability.

| Sample (files) | Runs | Seconds | Elapsed change | Peak RSS (MiB) | SQLite pages (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Markdown (81) | 10 | 1.27 → 1.30 | +2.8% | 72.2 → 72.9 | 13.64 → 13.81 |
| Rust (272) | 10 | 4.08 → 3.31 | -18.8% | 270.5 → 220.7 | 137.45 → 108.34 |
| Generated (4,096) | 10 | 3.43 → 3.44 | +0.3% | 178.7 → 164.0 | 43.45 → 44.41 |
| Markdown (4,618) | 3 | 15.70 → 16.79 | +6.9% | 1,197.1 → 1,224.8 | 571.31 → 578.72 |
| Code (2,096) | 3 | 27.47 → 21.17 | -22.9% | 824.1 → 770.5 | 899.24 → 718.18 |

The measured change in database size was -21.2% for the smaller Rust scope and -20.1% for the larger code scope. Corrected calls affect the number of rows and the work needed to write them. For the larger Markdown input, the change in median build time was +6.9% and the change in SQLite size was +1.3%. The projection shifts work to indexing.

On the 4,618-file index, narrowing to the 81-file directory with a limit of 100 edges returned the same nodes and edges in both builds after ignoring order and the new hop distances. Neither response was truncated. The difference in median build time was 1.09 seconds. The difference per median CLI read was 438.60 ms. At those medians three such reads would offset the additional build time. This estimate uses one directory and three fresh builds per version. It excludes storage and ongoing maintenance.

### Memory during reads and writes

For each query listed below, we ran six more processes on each build where the read succeeded. We measured peak memory with `/usr/bin/time`. Each response had to preserve the timed evidence. Values are medians of peak resident memory. The graph rows use the narrow scope for 81 and 1,024 files and the full input for 4,096 and 4,618 files.

| Files or query | Base RSS (MiB) | C RSS (MiB) |
| --- | ---: | ---: |
| 81 | 33.3 | 28.7 |
| 272, `new` | 136.0 | 171.8 |
| 1,024 | 31.3 | 30.3 |
| 4,096 | Limit | 39.3 |
| 4,618 | Limit | 84.8 |

For `new` we also sampled Linux `smaps_rollup` about every 20 ms, six times per build and scope. The table shows medians of sampled peaks in MiB. RSS counts resident pages. PSS apportions shared pages. We report anonymous PSS separately to show how much memory mapped files alone cannot explain. For the large Markdown build, three additional pairs of runs sampled `RssAnon` about every 50 ms. The median sampled maximum was 891.1 → 888.9 MiB. Sampling can miss short peaks. See [memory definitions and the earlier comparison](13-snapshot-graph-retrieval-2026-12-13.md).

| Code files | Build | RSS | PSS | Anonymous PSS |
| --- | --- | ---: | ---: | ---: |
| 272 | Base | 136.2 | 132.8 | 12.4 |
| 272 | C | 172.4 | 112.1 | 12.4 |
| 2,096 | Base | 336.0 | 333.0 | 124.1 |
| 2,096 | C | 305.8 | 302.6 | 97.4 |

The measures moved in different directions on 272 files. For `new`, peak RSS from `time` rose from 136.0 to 171.8 MiB while sampled PSS fell from 132.8 to 112.1 MiB. Allow for the higher RSS when setting per-process limits. For the common-name query on 2,096 files the median sampled PSS peak changed by -9.1%. This includes shared libraries and file-backed pages. In the additional Markdown builds, anonymous RSS peaks ranged from 890.5–904.0 MiB for Base to 887.8–1,102.0 MiB for C. Three runs leave substantial uncertainty about peak memory. A single CLI process cannot establish the memory requirement of the service under concurrent load.

### Concurrent reads against a running service

We also tested the two complete inputs with `service run --web` bound to loopback. Each of two rounds started a fresh process per build and input with a private copy of the third index. This read test set `RELAY_KNOWLEDGE_WATCHER_ENABLED=false` to keep background edits from entering the queue. After warming each request once, clients repeated the CLI response’s `request` object over HTTP. The second round reversed both build order and client-count order.

The 81-file Markdown mix alternated between edge limits of 100 and 3 for the same focus. The 272-file Rust mix rotated `new`, `code_repository_status` and the absent name. Each request ran 12 times per round and client-count setting, with one outstanding request per client and a new connection per read. All 480 timed responses matched that build’s local CLI after removing `metadata` and `budget.elapsed_ms`. The comparison kept scope, freshness, truncation and ordered evidence.

Base → C. Latency includes loopback connection setup through reading the response body. Throughput also includes client-side validation. We sampled the server process RSS at intervals of about 20 ms and report the highest observed value across both rounds. This includes any pages retained from earlier requests.

| Scope | Clients | Reads per build | p50 ms | p95 ms | Reads/s | Peak RSS MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Markdown | 1 | 48 | 433.11 → 40.14 | 485.19 → 46.07 | 2.26 → 24.16 | 62.56 → 42.23 |
| Markdown | 4 | 48 | 434.34 → 41.92 | 494.43 → 52.20 | 8.61 → 90.88 | 65.12 → 42.82 |
| Rust | 1 | 72 | 502.37 → 209.04 | 1270.85 → 448.56 | 1.45 → 3.96 | 499.98 → 423.21 |
| Rust | 4 | 72 | 477.44 → 219.46 | 1302.55 → 437.28 | 5.66 → 15.56 | 505.00 → 418.44 |

With four clients, C completed 10.55× as many Markdown reads and 2.75× as many Rust reads per second as Base. For C the change from one to four clients multiplied Rust throughput by 3.93 and Rust p95 by 0.97. These numbers cover closed-loop reads on one host. They do not predict tail latency during indexing or on a remote network.

### Cost of Python call and owner checks

First compare v4 → C on the 360 Python files. Six clean indexes per build measure the change in write cost. The 542 fixed names and directions were read twice per build, 2,168 timed queries in all. Build order alternated. We verified the same pinned commit and the order and content of all returned hits within each build, excluding `index_versions` and `staleness_hint`. Both builds reported a fresh scope. Multiple changes separate these executables, so this comparison cannot assign all of a difference to one code path.

| Metric | v4 | C |
| --- | ---: | ---: |
| Index seconds | 5.725 | 4.715 |
| Index peak RSS (MiB) | 369.83 | 319.17 |
| SQLite pages (MiB) | 210.89 | 174.30 |
| `callers` p50 / p95 (ms) | 107.51 / 200.65 | 104.72 / 178.36 |
| `callees` p50 / p95 (ms) | 108.83 / 221.31 | 107.42 / 202.68 |

Next compare D → C on one unchanged v5 index. For each limit we issued 57 file-scoped bare `symbol` queries and 131 owner-qualified `definition` queries twice per build. The 1,504 timings alternate build order, include CLI startup and are in milliseconds. Each ranked result had to equal its independently checked response for that build.

| Mode | Limit | Runs per build | D p50 / p95 | C p50 / p95 |
| --- | ---: | ---: | ---: | ---: |
| `symbol` | 1 | 114 | 92.82 / 105.66 | 92.30 / 105.86 |
| `symbol` | 4 | 114 | 92.28 / 100.76 | 92.17 / 102.44 |
| `definition` | 1 | 262 | 148.82 / 159.91 | 149.39 / 158.25 |
| `definition` | 4 | 262 | 149.30 / 159.07 | 148.51 / 157.58 |

At a limit of four the median changed by -0.1% for `symbol` and -0.5% for `definition`. The median moved by less than 1 ms in every row. For `symbol` at four results p95 rose from 100.76 to 102.44 ms. These measurements support no broad speed claim. A definition read can check source text and may return several declarations in one file. A symbol read needs a directly indexed identity.

### Cost of a file-scoped Rust lookup

For each of the three T indexes and both query kinds, warm up each build once. Repeat the 875 file, owner and member groups for `symbol` and `definition` with a limit of four. Alternate the build order for each pair. The 3,500 timed CLI invocations include startup and JSON output. For each build, verify the returned scope and ordered results against the earlier accuracy run. The table shows T → C.

| Query | Group | Count | p50 ms | p95 ms |
| --- | --- | ---: | ---: | ---: |
| `symbol` | Inherent | 731 | 95.21 → 92.97 | 107.89 → 100.74 |
| `symbol` | Trait only | 144 | 96.25 → 92.94 | 105.99 → 101.91 |
| `definition` | Inherent | 731 | 155.06 → 94.60 | 179.49 → 100.42 |
| `definition` | Trait only | 144 | 152.47 → 94.40 | 169.34 → 99.02 |

For the 731 groups with an inherent method, median latency changed by -2.3% for `symbol` and -39.0% for `definition`. C narrows the candidate set by checking the type and omits unbound text. On the trait-only cases C returned empty results, so the amount of data serialized also changed.

## Limits of the original knowledge base

A separate `knowledge/` scope in `superpod` contained 4,785 indexed files and zero skipped files. The graph projection used 4,618 Markdown files and 6,431,741 bytes. With both graph limits set to 100, all 100 returned nodes were connected to the focus through returned edges. The three levels contained 1, 47 and 52 nodes. The graph had 100 edges and reported truncation. A connected answer only describes the part returned.

`readiness.ready` remained false with `incomplete_content` and `degraded`. The 22 file diagnostics covered seven large Markdown files, two Markdown parsing issues, twelve TSV files and one `.gitignore`. Independent `map validate` passed for CodeSpec. The knowledge map had 17 recent history records against a limit of 16. Its last history version was 2576 and the map version was 2581. Check the missing version history before relying on that map. The source repository was left unchanged.

### Two starting pages per directory

To avoid relying on a single starting page, we sorted the 12 immediate subdirectories of `knowledge/` by name. Within each subtree we sorted Markdown paths by the SHA-256 of the UTF-8 repository-relative path and took the first two. The 24 paths followed by LF have digest `1dd2466e1325a15cc2abc11f9b1dad6add72fb366fdfb903217a16bf1453aa67`. One was a reserved `index.md`. Both runs rejected it as an invalid focus. We kept this case and made no replacement.

Run `repo graph library --ref "$commit" --focus "$file" --path knowledge --depth 2 --node-limit 100 --edge-limit "$cap" --format json`. Each successful response examined all 4,618 projected documents. It kept the original edge directions. We used undirected breadth-first traversal from the chosen page to check reachability and minimum hop counts. Every returned node was reachable. All edges from the smaller budget also occurred at the larger one.

| Edge cap | Valid starts | Nodes | Edges | Links | Citations | Truncated | Singletons |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 3 | 23 | 88 | 65 | 55 | 10 | 23 | 1 |
| 100 | 23 | 1772 | 1813 | 1230 | 583 | 23 | 1 |

Counts include repetitions across answers. At the larger limit 229 external source leaves were three hops away. Concepts stayed within depth 2. We checked the 1,574 distinct directed edges against 438 original Git blobs (13,285,554 bytes). CommonMark parsing with `markdown-it-py` 3.0.0 confirmed all 996 concept links after decoding and normalizing their paths. A separate `PyYAML` 6.0.3 parse matched the source IDs and resources of all 578 citations. These pointed to 566 external identifiers, ten concepts and two unresolved resources. We did not fetch external content. This check establishes the provenance of the returned edges. It cannot measure missing relationships in truncated answers.

## Regression checks and upgrade

We ran the release CLI with the fast self-iteration profile in a separate checkout. The generated repositories are controlled fixtures. Each category run checks its own gates, cases and key metric budgets. The runs overlap, so counts are reported separately.

| Fast categories | Repositories | Gates | Cases |
| --- | ---: | ---: | ---: |
| `agent_workflows` | 2 | 60 | 19 |
| `performance` | 2 | 73 | 24 |
| `foundational`, `competitive`, `semantic_vector`, `performance` | 27 | 627 | 221 |

On Linux, formatting, all-target checks and Clippy with warnings denied passed. The all-feature stable run passed 4,780 library tests and 178 other tests. The single ignored test is a subprocess fixture invoked by the bounded Git tests. Line coverage was 90.33% for unit tests alone and 90.86% for the all-target run. Miri passed 17 core tests. The nightly AddressSanitizer run with leak detection passed all 4,780 active library tests.

An earlier AddressSanitizer run of H overlapped with other suites. The 12,000-file publication test ran past its 60-second lease. The writer rejected the expired attempt and the test failed. Two isolated reruns of the same test binary passed in 17.45 and 17.69 seconds. The full run of C kept the same lease and assertions. This test remains sensitive to host load.

We matched 74 context cases across local CLI and HTTP. Eight Markdown starting pages were each checked against eight MCP response caps. At 1 KiB all eight reported a size error. At 256 KiB all eight reproduced the full responses. Five publication checks with two revisions each exercised readiness while the writer was active. A separate 266-file Java fixture checked a visibility change and historical queries. The stored target stayed unresolved even when the query could infer a candidate.

The Linux skill archive passed its Bash examples, including deleted links and a retained historical answer. Web compilation, shell smoke tests and Playwright Chromium passed. This host required the Playwright Ubuntu 24.04 compatibility build. We did not publish artifacts or test native Windows or macOS installers.

On disposable data homes we checked previously published Rust closure, Rust macro and Python call facts from v2, v3 and v4. The new reader flagged the outdated scope with `invalid_scope`. After verifying authorization, index the same commit with `repo index <alias> --ref <commit>`. Wait for the durable task to complete and recheck the expected revision, required paths and content readiness. These fixtures became ready with v5 facts. The ranking changes within v5 do not by themselves require reindexing. Keep the prior binary and a consistent matching data backup for rollback.

[Back to benchmark and evaluation records](README.md)
