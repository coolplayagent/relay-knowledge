# Coding-Agent E2E Evaluation Gate

[English](11-coding-agent-e2e-evaluation.md) | [中文](../../zh/05-benchmarks/11-coding-agent-e2e-evaluation.md)

Issue #300 adds a reproducible coding-agent workflow gate to the Rust self-iteration harness.

## Scope

- Command: `./self-iterate.sh evaluate --use-current-candidate --profile fast --categories agent_workflows`
- CI job: `agent-workflow-regression` in `.github/workflows/benchmark-checks.yml`
- Fixture file: `tools/self_iteration/cases/agent_workflow_targets.json`
- Generated repository: `agent_workflow_fixture`

The fixture is generated during evaluation and contains Rust, TypeScript, Python, YAML, and Markdown files. It covers definition lookup, cross-language impact tracing, configuration-to-documentation tracing, and freshness policy checks using `wait-until-fresh` and `allow-stale` query steps.

The six agent workflows include a 4,800-byte `--no-code` pack with a path and language filter. It must retain caller and callee evidence with an empty `code_excerpts` list and empty excerpt fields on all hits. Every context step checks all returned hits against the repository ID, scope, commit and tree, recomputes compact JSON bytes across the evidence families and pairs each impact hint with the matching graph path. This protects evidence outside the ranking prefix. An unresolved target stays a hint.

Scheduling checks require a full primary result set and a shared name between distinct canonical symbols in the first three hits before reducing concurrent follow-ups to one. An incomplete window, repeated hits on one identity and a collision outside the first three still allow two.

A persistence performance case ranks a text occurrence above a lower-scoring declaration. A one-entry pack must retain the declaration. With room for both hits the pack keeps both, leaving other symbols in place and expansion names unchanged.

A second case queries `mean_evidence_score` within 3,584 bytes. It checks both resolved calls and the exact incoming call on line 5 of `src/lib.rs`. The `required_call_site` field specifies the path, target and exact line range. Either a caller hint or a separate reference at the identical byte span can establish the source lines. Returning the enclosing function alone fails this check.

Both cases set `max_text_fallback_ratio: 0`. Any text fallback among the hits counted by the metric fails both the case and the key metric budget. CI checks that the report includes a zero limit and a zero value. Agent workflow maxima accept zero. Runtime timing budgets still require positive values. The `--no-code` option controls excerpts only. Other workloads can retain text fallback evidence.

## Metrics

Each workflow fails when any budget is exceeded:

- tool calls
- unique source files read into the context pack
- captured command output characters
- packed context characters
- minimum matched evidence hits
- text-fallback hit ratio
- total query latency

The CI job limits the fast repository set to `agent_workflow_fixture` and checks the generated JSON report for failed gates, failed cases, and failed agent workflow metric budgets. It does not rely on the self-iteration score adoption decision, which can be affected by historical best-run comparison. The gate stays local, deterministic, and cheap enough for pull requests while still failing on oversized context, missing evidence, excessive fallback, and obvious latency regressions.

## Constraints

The gate must remain product-general. Do not fix failures by special-casing the fixture repository name, paths, symbols, query text, or benchmark IDs in product code. Improvements should come from retrieval planning, ranking, indexing, evidence packing, or bounded fallback behavior.

---

Navigation: [Benchmark and Evaluation Records](README.md) | Previous: [7. Multilingual Syntax Self-Iteration Evaluation Set](07-multilingual-syntax-self-iteration-evaluation.md) | Next: [12. Elastic Long Budgets for Large Repository Indexing](12-elastic-index-budgets.md)
