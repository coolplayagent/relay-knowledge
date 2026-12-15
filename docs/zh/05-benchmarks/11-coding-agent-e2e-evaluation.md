# Coding-Agent 端到端评测门禁

[中文](11-coding-agent-e2e-evaluation.md) | [English](../../en/05-benchmarks/11-coding-agent-e2e-evaluation.md)

Issue #300 在 Rust self-iteration harness 中新增可复现的 coding-agent 工作流门禁。

## 范围

- 命令：`./self-iterate.sh evaluate --use-current-candidate --profile fast --categories agent_workflows`
- CI job：`.github/workflows/benchmark-checks.yml` 中的 `agent-workflow-regression`
- fixture 文件：`tools/self_iteration/cases/agent_workflow_targets.json`
- 生成式仓库：`agent_workflow_fixture`

评测运行时生成包含 Rust、TypeScript、Python、YAML 和 Markdown 文件的仓库，覆盖定义定位、跨语言影响追踪、配置到文档追踪，以及 `wait-until-fresh` 和 `allow-stale` 查询步骤下的 freshness policy 检查。

六个智能体工作流中包括一个限定路径和语言、预算为 4,800 字节的 `--no-code` 上下文包。结果必须同时保留调用者与被调用者证据，`code_excerpts` 列表和每条命中的 `excerpt` 字段必须为空。所有上下文步骤逐项核对仓库 ID、作用域、提交与树，重算各类证据的紧凑 JSON 字节数，并将影响提示与图路径逐条配对。检查覆盖排名前缀以外的命中，未解析的目标保持为线索。

调度回归检查同时要求首轮结果已满且前三条包含同名的不同规范符号，才将后续并发降至一路。未满的结果集、同一符号的重复命中及窗口外的冲突仍允许两路。

持久化性能套件另设一个高分文本命中排在低分声明之前的反例。只保留一个入口时必须保留真实声明。空间充足时，两条记录都保留，其他符号的位置和扩展名称不变。

另一个用例在 3,584 字节内查询 `mean_evidence_score`，同时检查两条已解析的调用边和 `src/lib.rs` 第 5 行的入向调用。`required_call_site` 指定路径、调用目标和精确行范围。允许调用者提示直接携带该范围，也允许同一字节位置的独立引用提供该范围。只有外围函数范围时检查失败。

这两个用例都指定 `max_text_fallback_ratio: 0`。参与指标统计的命中只要有一次文本回退，用例和关键指标预算就会同时失败。CI 还核对报告中的上限和值都等于零。工作流的最大值允许为零，运行时的耗时预算仍要求正数。`--no-code` 只控制片段输出，其他场景可以保留文本回退证据。

## 指标

每个 workflow 在任一预算超限时失败：

- 工具调用次数
- 打包进 context 的唯一源码文件数量
- 捕获的命令输出字符数
- context 字符数
- 最少命中证据数量
- text fallback 命中比例
- 总查询延迟

CI job 会把 fast repository 集合限制为 `agent_workflow_fixture`，并检查生成的 JSON report 中是否存在失败 gate、失败 case 或失败 agent workflow metric budget。它不依赖 self-iteration score 的采纳决策，因为采纳决策还会受历史最佳 run 对比影响。该门禁保持本地、确定、成本可控，同时仍能在 context 过大、证据缺失、fallback 过度使用和明显延迟回退时失败。

## 约束

该门禁必须保持产品泛化。不要在产品代码中通过特化 fixture 仓库名、路径、符号、查询文本或 benchmark id 来修复失败。改进应来自检索规划、排序、索引、证据打包或有界 fallback 行为。
