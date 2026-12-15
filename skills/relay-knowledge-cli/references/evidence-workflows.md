# Snapshot and evidence checks

## Choose the smallest useful read

| Question | First read | What counts as evidence |
| --- | --- | --- |
| Which file implements this? | `repo query --kind definition` | Symbol identity, path, lines, commit |
| Who calls it? | `repo query --kind callers` | Incoming call edge and its resolution state |
| What does it call? | `repo query --kind callees` | Outgoing call edge, target and confidence |
| Where else is it mentioned? | `repo query --kind references` | Reference locations. A text match alone cannot establish a call. |
| How should I change it? | `repo context` | Entry points, selected related symbols, graph paths and scoped diagnostics |
| Which documents support this claim? | `repo graph` | Directed concept links and citations from indexed Markdown |
| Which business terms are approved? | `map route business-knowledge`, then `repo business` | Reviewed glossary entries at the selected commit |
| Which assertions are verified? | `evidence view` or `research status` | Exact revision, provenance and review state for the declared delivery |

## Check the intended Git snapshot

Run inside the intended repository. Use the requested commit if one was given.
On a remote host, identify the corresponding registered alias first. A local
worktree with the same name is insufficient to establish identity.

```bash
set -o pipefail
pinned_head="$(git rev-parse --verify 'HEAD^{commit}')" || exit 1
relay-knowledge help repo status --format json
relay-knowledge repo status core --expect-commit "$pinned_head" \
  --require-path src/lib.rs --require-path src/worker.rs --format json |
  jq -e 'if .readiness.ready == true then .readiness else .readiness, false end' || exit 1
```

```powershell
$pinnedHead = git rev-parse --verify 'HEAD^{commit}'
if ($LASTEXITCODE -ne 0) { throw "Cannot resolve the Git commit" }
$check = relay-knowledge repo status core --expect-commit $pinnedHead --require-path src/lib.rs --require-path src/worker.rs --format json | ConvertFrom-Json
if ($LASTEXITCODE -ne 0 -or $check.readiness.ready -ne $true) {
    $check.readiness
    throw "Snapshot coverage check failed"
}
```

The Bash example uses `jq`. Supply up to 64 exact repository-relative file
paths or omit the paths for a commit-only check. Use `readiness.ready == true` as the decision, never just a
successful exit. A positive result covers this publication and the files
checked. It cannot establish that every possible relationship was extracted.

- `commit_mismatch` means the published commit differs. Inspect `active_task`
  and the saved checkpoint. A branch may have advanced since the last index.
  If the task is `retrying`, report its attempt count, `next_retry_at_ms`,
  last error and checkpoint state. A full file count can precede publication.
  Respect the retry window and check the same task before requesting new work.
- `outside_scope_paths` need a different registered scope or an authorized
  scope change. Re-indexing an unchanged narrow scope cannot include them.
- `missing_paths` were inside the boundary but had no usable file row. Check
  exact spelling, ignore rules, language selection and persisted diagnostics.
- `invalid_scope`, `integrity_scope_mismatch` or `unverified_paths` leave
  coverage open. Check the published tree, filters and matching scope ID.
  A fact version change can invalidate a `fresh` publication at the same
  commit. Confirm the version, check active tasks and arrange one authorized
  rebuild with `repo index`. Repeat the check after publication.
- `not_fresh`, `incomplete_content` or `degraded` require inspection of status
  and `repo diagnostics`. Cite any usable positive evidence with that limit.
  Withhold claims of absence. Partial content can persist after a full index.
  Group diagnostic paths by reason. Check whether they overlap the requested
  files or could hide incoming links. If a file exceeds the size limit or
  has syntax errors, repeating the same index cannot repair its source.
  Keep source changes separate from a request to examine the graph.

Older clients may silently ignore status arguments. If help lacks the flags or
the response has no `readiness` object, compare the intended SHA with
`status.last_indexed_commit`, inspect `state`, `stale`, `content_integrity`,
`degraded_reason` and component-bounded `path_filters`. Verify each file
through a scoped read and disclose any remaining uncertainty. For example,
`src` covers `src/lib.rs` and excludes `src-old/lib.rs`.

This compares the **latest publication**. For historical queries verify the
specific response's commit, tree, scope and integrity. A newer publication
can coexist with a valid retained historical scope. Worktree overlays and
`filesystem:` identities have their own checks in
[CLI workflows](cli-workflows.md#worktree-and-non-git-flows).

## Build and verify a small evidence set

Start with a qualified name when possible. Reuse the pinned commit throughout.

```bash
relay-knowledge repo context core --query retry_policy --ref "$pinned_head" \
  --limit 8 --max-context-bytes 8192 --freshness wait-until-fresh --format json
relay-knowledge repo query core --kind callers --query retry_policy \
  --ref "$pinned_head" --path src --limit 6 --freshness wait-until-fresh --format json
```

Read `repository_scope` on a context pack and `scope` on individual queries.
Check `freshness` and candidate degradation independently. Use `--no-code`
to omit excerpts. An `edge_target_hint` can include a receiver expression
with arguments. Review these hints, paths, identifiers and business terms
before sharing. The compact pack budget excludes the
surrounding response. A tight budget can discard a text fallback window
when a structured reference covers the same occurrence in the same snapshot.
An omitted window does not rule out nearby text matches.

Use 8 KiB as a starting point for a declaration and both call directions.
With 4 KiB or less, use a typed read first if the question needs only one
direction. Removing excerpts helps with space but cannot guarantee coverage.
If `truncated` is true, narrow the query or follow one typed relation
before increasing the budget. Match `impact_hints` with their graph paths
by array position and check that the path and range agree. For a code hit check
`edge_resolution_state`, `edge_target_hint`, `edge_confidence_tier` and
`edge_confidence_basis_points`. Treat an unresolved target as a clue.

On a symbol hit, `line_range` for a class can include up to 16 lines
before the declaration. Use `byte_range` against the pinned file to locate
the declaration itself. The Rust index uses `class` for structs and enums.
If a `kind:` filter gives no match, check the indexed kind before drawing
a conclusion from the empty result.

For an incoming call, `line_range` can cover the entire caller. If its hint
has `call_site_line_range`, cite those lines. They come from a matching
resolved reference. The graph hit keeps its byte span. Otherwise look for the
same target and byte span in `related_symbols` or run a scoped `references`
query. Check the actual target even when the direction says `caller`.
Typed queries show different windows first. For repeats on one line, compare
half-open UTF-8 byte ranges in the original blob at the pinned commit.

Graph paths can appear out of score order. The pack reserves room for
different directions and can lead with a resolved callee from the same
caller range. Check whether its target is inferred or exact. Use a separate
`callees` read to examine other outgoing calls when the pack is tight.

Each expansion receives at most four candidates per name and direction.
Raising the byte budget alone does not widen this list. On a `callees`
read with at least two slots, unbound calls in one multi-line caller range
can fill the first page. The last slot can then show a stronger resolved
target from that range. The first hit stays in place. A larger limit may
restore other sites ahead of the resolved target. Compare file and byte
ranges across reads. To inspect further calls, use
`repo query <alias> --kind callees --query <function> --ref <full-sha> --limit 20`
and restrict `--path` when needed. If a pack shows only a caller from a
different file, check the intended file with `--kind callers --path <file>`
under the same alias and commit. Keep both caller locations if relevant.

For a short name, check the endpoint that the query names. On `callers`,
inspect the target hint. On `callees`, verify the enclosing caller in the
source. A parameter or part of a longer name can produce a full-text match.
Visible direct name matches limit the score of these supplemental results.
A `resolved` edge can still describe a different function. Check the owner,
canonical symbol ID, line range or an explicit file filter. Verify the
declaration range before quoting it. A text occurrence can carry the same
symbol ID and a higher score. The pack can rank a direct declaration ahead
of that occurrence. Do not join unrelated occurrences by name.
Distinguish inferred edges from direct reads.
If `diagnostics` reports sequential follow-ups for ambiguous names, narrow
the owner or file before broadening the result limit. This changes which
matches you request. The service still runs every planned projection.

For Python, use the terminal method range together with the receiver hint.
Count distinct sites by their file and byte range in the selected snapshot.
In `registry[lookup()]()`, the selector invokes `lookup`. The returned
callback still needs separate evidence.

For a Rust macro such as `emit!()`, check the trailing `!` in the target
hint and follow a macro definition at the same commit. A similarly named
function cannot establish that binding.

For Rust, a search for `new` can return `Vec::new` and `Queue::new`.
Read the complete `edge_target_hint`. If an imported receiver is unresolved,
inspect `repo query --kind imports` in the caller file and follow the named
type with `repo query --kind definition --path <module>` at the same commit.
Check the module declaration, any alias, the actual `impl` and the member.
Report a plausible target separately from a resolved call. The same caution
applies to native bindings and trait methods. See
[language-specific limits](language-capabilities.md).

## Distinguish definitions with the same name

For a Rust method, query both the method and its callers on the same snapshot.

```bash
relay-knowledge repo query core --kind definition --query 'lang:rust Cache::new' \
  --ref "$pinned_head" --limit 4 --format json
relay-knowledge repo query core --kind callers --query 'lang:rust Cache::new' \
  --ref "$pinned_head" --limit 4 --format json
```

On the first read, `edge_kind=type_owner` describes the method's owner.
The byte range and IDs identify the method. Only `resolved` confirms the
type declaration. An `unresolved` or `ambiguous` owner identifies the
spelling in an `impl` block. Check the imports, path and visibility.
On the second read, verify the actual `call` edge independently.

With `--remote`, check `request.query_language_filters` for `rust` when
using `lang:rust`. Older services can lose inline filters. If the field
is missing, verify the service version and repeat with `--language rust`
on the same commit. Check `request.repository.language_filters` for
that explicit restriction. Verify any `kind:`, `path:` and `name:`
filters in the returned request as well.

Use a capitalized type and a member separated by `::`. This Rust-only
form also recognizes enum variants. For `Self`, a trait or a longer path,
inspect the enclosing type and module first. Narrow to the implementation
path if many types share the name or the 200-candidate limit is exceeded.
An empty result does not rule out a trait method, alias or external target.

1. Use `--kind definition` at the pinned commit. Check the requested owner,
   file and declaration range. Inspect other candidates if the first result
   belongs to another class. A file can contain several methods with the
   same name. If the class is known, try `--query 'lang:python Pump.run'`
   on both reads. Verify the complete owner and member in
   `canonical_symbol_id`. A matching suffix such as `FastPump.run` can
   belong to a different class.
2. A hit with `symbol`, `definition` and `text_fallback` can combine
   an indexed declaration with a source excerpt. Read the full declaration
   at that commit if the hit has no symbol ID or covers only an identifier.
   Older builds could assign one symbol ID to unrelated matches in the same
   file. Verify that the cited range actually belongs to the named symbol.
3. For outgoing calls, repeat the query with `--kind callees`, the same
   `--ref` and the verified `--path <file>`. Use the same language filter
   on both reads, such as `--query 'lang:python <name>'`. Check that each
   call falls inside the intended body. A Python module variable can call
   functions during initialization. A nested `lambda` can have its own
   calls. Inspect the nearest enclosing body.
4. If that file gives no matching call, retain the original hits and
   inspect other plausible declarations. Report which filter was used.
   For incoming calls, a file filter applies to the caller and can omit
   other files.

## Read a linked Markdown neighborhood

```bash
relay-knowledge repo graph core --focus knowledge/design/queue.md \
  --path knowledge --ref "$pinned_head" --depth 1 \
  --node-limit 12 --edge-limit 16 --format json
```

A concept needs YAML frontmatter with a nonempty string `type`. `index.md`
and `log.md` are reserved. Choose the actual bundle root because `/page.md`
binds to that root. The most specific matching root wins. Incoming links
are traversable, and the response keeps the author's edge direction.
`details.hop_distance` counts edges from the focus. Depth limits concept
hops. A cited resource can be one hop farther out. A two-hop route cannot
establish a direct citation. Inspect `cites_source` separately from
`concept_link`. Read `details.target_hint` on unresolved document sources.
External resources are identifiers and have not been fetched.

Check `projection_source`, `documents_examined`, `truncated` and
`content_integrity`. The indexed facts and legacy Markdown reader share one
snapshot per request. The compact reader accepts up to 16,384 documents
and 16 MiB of paths and facts. Old or mixed snapshots can reach the smaller
2,048-file or 8 MiB Markdown limit. Both readers cap normalized relationship
targets at 32 MiB. Narrow to a valid sub-bundle or arrange an authorized
rebuild when a reader limit prevents a query. State which scope was used,
since narrowing can omit incoming links.

A `text_only` size warning concerns the 512 KiB lexical
window. An OKF projection can still include later links from a complete
UTF-8 file up to 8 MiB with a YAML header up to 512 KiB. Check the graph
and its truncation before drawing a conclusion. A concept can contribute
at most 256 link destinations and 256 source records. Look for
`details.link_extraction_truncated` and `details.source_extraction_truncated`
on the returned concepts. A larger response cannot recover a destination
omitted during parsing. Check the source at the pinned commit if needed.

For MCP, `relay_repository_graph` counts the complete compact JSON in
`structuredContent` against the byte limit. A clipped response keeps
the focus and connecting edges but may omit source IDs, target hints or
extraction flags. If a detail matters, use a smaller neighborhood at the
same revision and root or inspect it with the CLI. A `limit_exceeded`
error means the minimum response could not fit. It says nothing about
whether the focus has links.

## Report what changed

For a revision, compare the same focus and root at both immutable commits.
Check changed destinations, removed links, deleted documents and retained
incoming citations. An unchanged title does not establish unchanged evidence.
Return the conclusion, commit and file or node anchors, edge type/direction,
the observed limits, and one unresolved question if any. When the scope or
budget prevents verification, say what was checked and what remains unknown.
