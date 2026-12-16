# Paired CLI Skill Evaluation on SWE-bench and DeepSWE

[English](16-cli-skill-swebench-ab-evaluation.md) | [中文](../../zh/05-benchmarks/16-cli-skill-swebench-ab-evaluation.md)

## What the comparison measures

The [evaluator](../../../tools/relay_knowledge_skill_eval/README.md) compares two runs of the same
task at the same base commit. Pi 0.80.3 runs with automatic Skill discovery disabled in both
containers. The treatment explicitly loads the released CLI Skill. The model is
`deepseek-v4-flash` with high reasoning effort. The default protocol uses the same problem
statement and tools and chooses which condition runs first by a stable hash of the task ID.

`--require-skill-use` adds an instruction to the treatment prompt and requires a successful
repository query. Record that intervention separately. `--parallel-conditions` runs the pair
concurrently. With `--concurrency 2`, at most two pairs are active. Each condition gets a
one-hour agent budget. Keep different protocols in separate output directories.

## Reproducible inputs

- SWE-bench Verified uses 500 unique rows from revision
  `91aa3ed51b709be6457e12d00300a6a596d4c6a3`. Downloaded and cached normalized JSONL must
  have SHA-256 `de1e478b9b64b2d69a46bfe329273f3dc56f201307cd6dd0055f8d9a4de98841`.
  Use the packaged smoke manifest to check the pipeline. The full study has 1,000 runs.
- DeepSWE uses 113 tasks at commit `435ee89ec2f2e2289f33b0da4f992f0b7b7266b9`.
  The dedicated cache restores the pinned checkout and removes untracked contents on reuse.
  A caller-supplied `--tasks-dir` must already match the clean official checkout.
  Keep verifier inputs and reference solutions out of the agent environment.
- Check the released Skill archive against its release checksum. The Linux x64 runtime tag
  contains the Skill digest, CLI and Pi versions and a digest covering the runtime Dockerfile,
  launcher, proxy, evaluator code and dependency inputs. A change invalidates reuse and resume.
- Generate base, environment and instance tags from their inputs in dependency order.
  Include the constrained installation script, platform, benchmark version and pinned commits.
  Each invocation stages all three layers beneath its own cache directory. Restore both upstream
  modules' build paths and close Docker clients on exit. Use LF scripts on Windows.
  The agent and scorer must use the same prepared instance image.

## Timing and recovery

Record image preparation, container startup, pre-indexing, agent time, scoring, cumulative tool
time and end-to-end elapsed time separately. Only the treatment prepares the index before Pi
starts. Agent-initiated indexing counts toward agent time. Both evaluators follow the durable
task through completion. A running lease is polled every two seconds and a retry waits until
`next_retry_at_ms`. Passive waits consume only the deadline, normally 600 seconds on SWE-bench
and 900 on DeepSWE. A separate cap permits 100 worker calls and a final status read.

An interrupted run can continue the same container, worktree and session up to three times
within its original deadline. Ten minutes without output counts as a stall. Each stdout and
stderr chunk refreshes activity even when a line is incomplete. Assemble bytes before UTF-8
decoding and redaction. Keep bounded queues and the 64 MiB output limit. A deterministic
agent failure is final. Infrastructure failures are eligible for retry. A resume validates
the signature, commit and selected task scope, repairs a truncated last JSONL record and
rejects corrupt interior records.

The [pinned SWE-bench scorer](https://github.com/SWE-bench/SWE-bench/blob/v4.1.0/swebench/harness/run_evaluation.py)
requires `rm_image` and `force_rebuild`. Both are false. Its return value indicates completion
and resolution. Read test buckets from the matching `report.json`. Windows uses an isolated
scoring worker with bounded container cleanup. A candidate patch conflict or test timeout
counts as a failed candidate. A missing verifier handoff or scorer outage is an infrastructure
failure. Count a pass only when the agent completed and the verifier accepted its work.

Keep keys in the process environment and raw traces, prompts, patches and logs under the
ignored evaluation directory. The isolated network permits model access through the configured
proxy or Pier allowlist. Public reports select permitted metrics recursively. Retry failed
uploads without advancing the last successful snapshot. Report writers use atomic replacement.
Only complete pairs count toward paired comparisons. The final report requires the expected
number of results without infrastructure failures.

## Offline checks

Benchmark Checks runs the locked evaluator with Ruff and pytest and requires over 90% line
coverage. After dependency installation, these tests need no model credentials, live Docker
engine or remote dataset. They exercise the installed scorer's cached report path, process
pipes, temporary Git checkouts, checkpoint replay and report generation. The separate
[index checks](https://github.com/coolplayagent/relay-knowledge/blob/dbfe8de44777fd2f5570b5727a5dfae0e8647ad7/tools/self_iteration/README.md) still enforce the actual workload budgets.

## Historical results from 2026-08-13

The recorded study required CLI use and reported zero infrastructure failures. It combined
Skill access with a prompt instruction. These historical results predate the current harness.
Offline CI does not repeat the paid model runs.

| Suite | Baseline | Skill | Difference | Skill only | Baseline only | Paired 95% CI | McNemar p |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| First 100 Verified tasks | 78/100 | 82/100 | +4 points | 9 | 5 | −3 to +11 points | 0.424 |
| DeepSWE | 46/113 | 46/113 | 0 points | 15 | 15 | −9.7 to +9.7 points | 1.000 |

Both intervals include zero. The first 100 Verified tasks cannot establish a significant
overall improvement. On DeepSWE, both conditions passed 31 tasks and both failed 52.

| Resource | Verified baseline | Verified Skill | DeepSWE baseline | DeepSWE Skill |
| --- | ---: | ---: | ---: | ---: |
| Input tokens | 2,708,452 | 3,841,407 | 9,354,618 | 9,843,799 |
| Output tokens | 3,545,361 | 3,925,069 | 13,615,501 | 12,955,719 |
| Cache-hit tokens | 301,310,720 | 372,316,288 | 2,201,952,384 | 2,091,647,232 |
| Total tokens | 307,564,533 | 380,082,764 | 2,224,922,503 | 2,114,446,750 |
| Provider cost | $2.216 | $2.679 | $11.287 | $10.862 |
| Agent time | 10 h 39 min | 12 h 28 min | 49 h 40 min | 47 h 14 min |
| Tool calls | 7,029 | 7,514 | 17,664 | 17,076 |
| Relay commands | 0 | 849 | 0 | 841 |

The provider did not supply cache-write token counts. Use the full paired dataset for overall
conclusions and report costs, wall time and behavior alongside pass rates.
