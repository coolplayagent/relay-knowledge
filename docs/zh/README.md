# relay-knowledge 中文文档

[中文](../zh/README.md) | [English](../en/README.md)

本目录按“书”的方式组织：先读用户手册，再看功能说明，随后进入架构规格、研究资料、基准记录和验证记录。正文只维护在 `docs/zh/` 和 `docs/en/` 两个语言目录中。

目录职责固定如下：`01-user-guide` 只放可执行用户流程；`02-capabilities` 只描述当前已实现能力；`03-architecture-specs` 保留硬约束、接口边界和前瞻产品要求；`04-research` 保留带日期的研究和差距分析；`05-benchmarks` 放基准与优化记录；`06-verification` 放验证、审计和文档新鲜度记录。每卷的 `README.md` 是卷首目录；正文文件使用两位编号。专题参考与历史详情放入带索引的子目录，不重复占用章节号。

发版准备时，先读根 README、第 1 章安装流程、第 19 章安装/发布架构契约，以及最新的
[文档与自迭代准备度验证记录](06-verification/13-documentation-self-iteration-readiness-2026-08-18.md)。
[软件全域证据优先级验证记录](06-verification/14-software-global-evidence-priority-2026-08-31.md)
补充当前 focused performance 优化证据，但不替代整体准备度结论。
[Durable Worktree Delta 与固定身份查询验证记录](06-verification/15-durable-worktree-delta-and-pinned-query-2026-08-31.md)
补充同一准备度边界下的有界 lease recovery 与 synthetic ref 固定查询证据。
[2026-06-05 文档审计](06-verification/11-documentation-release-readiness-2026-06-05.md)
继续作为历史快照保留，不代表当前工作树结论。
中文卷目前保留若干尚未翻译成英文的基准和验证记录；英文目录会显式标注这些中文-only
记录，避免发布导航静默缺项。

## 第一卷：用户手册

- [第 0 章 使用指南总览](01-user-guide/README.md)：安装、CLI、知识图谱、代码仓库图谱、Web、Agent 接入、常驻服务、后台任务、可观测性、排障和高级配置的主入口。
- [第 1 章 安装与运行时目录](01-user-guide/01-install-and-runtime.md)
- [第 2 章 CLI 基础](01-user-guide/02-cli-basics.md)
- [第 3 章 CLI 命令参考](01-user-guide/03-cli-command-reference.md)
- [第 4 章 知识图谱](01-user-guide/04-knowledge-graph.md)
- [第 5 章 代码仓库图谱工作流](01-user-guide/05-code-repository-graph-workflow.md)
- [第 6 章 Web 工作区](01-user-guide/06-web-workspace.md)
- [第 7 章 MCP Agent 接入](01-user-guide/07-mcp-agent-access.md)
- [第 8 章 ACP 本地 Adapter](01-user-guide/08-acp-local-adapter.md)
- [第 9 章 常驻服务](01-user-guide/09-resident-service.md)
- [第 10 章 Worker、Proposal 与 Audit](01-user-guide/10-workers-proposals-audit.md)
- [第 11 章 可观测性与遥测](01-user-guide/11-observability-and-telemetry.md)
- [第 12 章 高级配置参考](01-user-guide/12-advanced-configuration.md)
- [第 13 章 运维与排障](01-user-guide/13-operations-and-troubleshooting.md)
- [第 14 章 服务化部署指南](01-user-guide/14-service-deployment-guide.md)
- [第 15 章 SRE 运维手册](01-user-guide/15-sre-operations-runbook.md)
- [第 16 章 安全配置指南](01-user-guide/16-security-configuration-guide.md)

## 第二卷：能力说明

- [第二卷卷首：能力说明](02-capabilities/README.md)：当前能力边界、阅读路径和状态用语。
- [第 1 章 能力版图总览](02-capabilities/01-capability-overview.md)
- [第 2 章 本地优先运行时与 CLI](02-capabilities/02-local-first-runtime-and-cli.md)
- [第 3 章 证据与图事实](02-capabilities/03-evidence-and-graph-facts.md)
- [第 4 章 查询与 Context Pack 基础](02-capabilities/04-query-and-context-pack-basics.md)
- [第 5 章 混合检索竞争力](02-capabilities/05-hybrid-retrieval-advantage.md)
- [第 6 章 新鲜度与索引恢复](02-capabilities/06-freshness-and-index-recovery.md)
- [第 7 章 多模态证据能力](02-capabilities/07-multimodal-evidence-capability.md)
- [第 8 章 代码仓库基础能力](02-capabilities/08-code-repository-basics.md)
- [第 9 章 代码图竞争力特性](02-capabilities/09-code-graph-competitive-features.md)
- [第 10 章 代码影响分析与报告](02-capabilities/10-code-impact-and-reporting.md)
- [第 11 章 Semantic/Vector Provider 后端](02-capabilities/11-semantic-vector-provider-backend.md)
- [第 12 章 Web 工作区能力](02-capabilities/12-web-workspace-capabilities.md)
- [第 13 章 Agent 接入能力](02-capabilities/13-agent-access-capabilities.md)
- [第 14 章 运维与 Worker 能力](02-capabilities/14-operations-and-worker-capabilities.md)
- [第 15 章 评估与质量门禁](02-capabilities/15-evaluation-and-quality-gates.md)

## 第三卷：架构规格

- [第三卷卷首：架构规格](03-architecture-specs/README.md)：规范性契约、阅读路径和契约解释。
- [第 1 章 架构愿景与算法版图](03-architecture-specs/01-architecture-vision-and-algorithm-map.md)
- [第 2 章 工程硬约束](03-architecture-specs/02-engineering-hard-constraints.md)
- [第 3 章 基础运行时层](03-architecture-specs/03-foundational-runtime.md)
- [第 4 章 Source Scope 模型](03-architecture-specs/04-source-scope-model.md)
- [第 5 章 多模态证据摄取](03-architecture-specs/05-multimodal-evidence-ingestion.md)
- [第 6 章 图事实模型与版本化](03-architecture-specs/06-graph-fact-model-and-versioning.md)
- [第 7 章 存储引擎与 Mutation Log](03-architecture-specs/07-storage-engine-and-mutation-log.md)
- [第 8 章 派生索引与新鲜度](03-architecture-specs/08-derived-indexes-and-freshness.md)
- [第 9 章 混合检索与 Context Packing](03-architecture-specs/09-hybrid-retrieval-and-context-packing.md)
- [第 10 章 Semantic/Vector Provider 架构](03-architecture-specs/10-semantic-vector-provider-architecture.md)
- [第 11 章 代码知识图谱模型](03-architecture-specs/11-code-knowledge-graph-model.md)
- [第 12 章 Tree-sitter 抽取与增量索引](03-architecture-specs/12-tree-sitter-extraction-and-incremental-indexing.md)
- [第 13 章 代码检索排序与影响分析](03-architecture-specs/13-code-retrieval-ranking-and-impact-analysis.md)
- [第 14 章 开放 Agent Runtime Adapter 架构](03-architecture-specs/14-open-agent-runtime-adapter-architecture.md)
- [第 15 章 常驻 Agent 图访问协议](03-architecture-specs/15-resident-agent-graph-access-protocol.md)
- [第 16 章 统一 API 与交互层架构](03-architecture-specs/16-unified-api-and-interface-architecture.md)
- [第 17 章 后台服务、恢复与自愈](03-architecture-specs/17-background-service-recovery-and-self-healing.md)
- [第 18 章 可观测性、诊断与 SLO](03-architecture-specs/18-observability-diagnostics-and-slo.md)
- [第 19 章 安装、发布与升级](03-architecture-specs/19-installation-release-and-upgrade.md)
- [第 20 章 多仓库代码图谱薄覆盖层](03-architecture-specs/20-multi-repository-code-graph-overlay.md)
- [第 21 章 软件全域建模架构](03-architecture-specs/21-software-global-domain-modeling.md)
- [第 22 章 服务化部署、控制面与数据面分离](03-architecture-specs/22-service-deployment-control-data-plane.md)
- [第 23 章 HTTP API 参考](03-architecture-specs/23-api-reference.md)
- [第 24 章 代码地图驱动的 Knowledge 开发闭环](03-architecture-specs/24-code-map-backed-knowledge-development-loop.md)
- [第 25 章 代码索引保留策略](03-architecture-specs/25-code-index-retention.md)
- [第 26 章 Git Commit + Knowledge：开发迭代理念与 Loop](03-architecture-specs/26-git-commit-knowledge-development-loop.md)
- [第 27 章 业务知识与技术图谱映射](03-architecture-specs/27-business-knowledge-technical-mapping.md)

第 23 章的窄专题见[架构 API 专题索引](03-architecture-specs/reference/README.md)。

## 第四卷：研究资料

- [第 0 章 研究资料总览](04-research/README.md)：研究来源、目标、竞争力判断、场景化落地和前瞻路线。
- [第 1 章 2026 行业能力快照与差距分析](04-research/01-industry-capability-snapshot-2026.md)
- [第 2 章 知识图谱技术研究总结](04-research/02-knowledge-graph-research.md)
- [第 3 章 arXiv 知识图谱论文深度洞察](04-research/03-arxiv-knowledge-graph-paper-insights.md)
- [第 4 章 ai-knowledge-graph 参考项目分析](04-research/04-ai-knowledge-graph-reference-analysis.md)
- [第 5 章 代码仓库 Tree-sitter 检索研究材料](04-research/05-code-repository-tree-sitter-retrieval-research.md)
- [第 6 章 Agent 协议图检索接入研究](04-research/06-agent-protocol-graph-retrieval-research.md)
- [第 7 章 relay-knowledge 实现借鉴落地路线](04-research/07-relay-knowledge-implementation-reference.md)
- [第 8 章 竞争力、高性能与本机文件检索研究 2026](04-research/08-competitive-performance-research-2026.md)
- [第 9 章 GitNexus 功能与界面实现研究 2026](04-research/09-gitnexus-reference-analysis-2026.md)
- [第 10 章 软件全域建模研究 2026](04-research/10-software-global-domain-modeling-research-2026.md)
- [第 11 章 软件全域建模、CodeGraph 与 Search Everything 对比研究 2026](04-research/11-software-global-codegraph-search-everything-comparison-2026.md)
- [第 12 章 分层 BM25 算法分析 2026](04-research/12-hierarchical-bm25-analysis-2026.md)

## 附录 A：基准记录

- [附录 A 卷首：基准与评测记录](05-benchmarks/README.md)：当前入口、历史边界和结果判读规则。
- [附录 A.1 relay-teams 基线 2026-05-14](05-benchmarks/01-relay-teams-baseline-2026-05-14.md)
- [附录 A.2 relay-teams 优化问题清单 2026-05-14](05-benchmarks/02-relay-teams-optimization-issues-2026-05-14.md)
- [附录 A.3 relay-teams 优化研究 2026-05-14](05-benchmarks/03-relay-teams-optimization-study-2026-05-14.md)
- [附录 A.4 自迭代优化状态账本](05-benchmarks/04-self-iteration-accepted-optimizations.md)
- [附录 A.5 竞争力与高性能基准目标 2026-05-17](05-benchmarks/05-competitive-performance-benchmark-targets-2026-05-17.md)
- [附录 A.6 C/C++ 语法型自迭代测评集 2026-05-20](05-benchmarks/06-c-cpp-syntax-self-iteration-evaluation.md)
- [附录 A.7 多语言语法型自迭代测评集 2026-05-21](05-benchmarks/07-multilingual-syntax-self-iteration-evaluation.md)
- [附录 A.8 代码索引事实版本化](05-benchmarks/08-code-index-fact-versioning.md)
- [附录 A.9 代码查询排序基础门禁](05-benchmarks/09-code-query-ranking-foundational.md)
- [附录 A.10 profile 全量性能与 source surface 2026-06-04](05-benchmarks/10-profile-all-performance-source-surface-2026-06-04.md)
- [附录 A.11 Coding-Agent 端到端评测门禁](05-benchmarks/11-coding-agent-e2e-evaluation.md)
- [附录 A.12 大仓库索引弹性长预算模型](05-benchmarks/12-elastic-index-budgets.md)
- [附录 A.13 快照图谱检索对照记录（2026-12-13）](05-benchmarks/13-snapshot-graph-retrieval-2026-12-13.md)
- [附录 A.14 调用位置、符号归属与图谱检索（2026-12-14）](05-benchmarks/14-call-site-accuracy-and-graph-retrieval-2026-12-14.md)
- [附录 A.15 代码索引构建耗时与增量更新（2026-12-14）](05-benchmarks/15-code-index-build-performance-2026-12-14.md)
- [附录 A.16 CLI Skill 在 SWE-bench 与 DeepSWE 上的配对评测](05-benchmarks/16-cli-skill-swebench-ab-evaluation.md)
- [附录 A.17 增量索引的历史复制与派生索引重建（2026-12-15）](05-benchmarks/17-incremental-index-reuse-2026-12-15.md)
- [附录 A.18 增量索引的大字段复制与引用分组重建（2026-12-15）](05-benchmarks/18-incremental-index-read-paths-2026-12-15.md)

附录 A.4 的历史运行详情见[归档索引](05-benchmarks/archive/README.md)；归档是带日期的证据快照，主阅读路径始终使用当前 A.4 页面。

## 附录 B：验证记录

- [附录 B 卷首：验证与审计记录](06-verification/README.md)：记录索引、时效边界和证据规则。
- [附录 B.1 relay-teams E2E 验证 2026-05-14](06-verification/01-relay-teams-e2e-2026-05-14.md)
- [附录 B.2 文档内容审计 2026-05-14](06-verification/02-documentation-content-audit-2026-05-14.md)：当前文档状态、已刷新内容和开放产品化工作。
- [附录 B.3 relay-teams 代码图检索准确性测试 2026-05-15](06-verification/03-code-graph-retrieval-accuracy-relay-teams-2026-05-15.md)
- [附录 B.4 Linux 代码图检索准确性测试 2026-05-15](06-verification/04-code-graph-retrieval-accuracy-linux-2026-05-15.md)
- [附录 B.5 文档书架结构审计 2026-05-17](06-verification/05-documentation-book-structure-audit-2026-05-17.md)：目录职责、能力关闭状态和书籍式索引刷新记录。
- [附录 B.6 文档内容刷新审计 2026-05-17](06-verification/06-documentation-content-refresh-audit-2026-05-17.md)：代码仓库检索自迭代提交的文档同步记录。
- [附录 B.7 Grep 兜底文档刷新审计 2026-05-22](06-verification/07-grep-fallback-documentation-refresh-2026-05-22.md)：代码检索 exact-text fallback 的章节同步记录。
- [附录 B.8 软件全域建模文档刷新审计 2026-05-28](06-verification/08-software-global-modeling-documentation-refresh-2026-05-28.md)：软件全域建模研究与架构归档验证记录。
- [附录 B.9 软件全域、CodeGraph 与 Search Everything 研究文档刷新审计 2026-05-31](06-verification/09-software-global-codegraph-search-everything-research-2026-05-31.md)：第 11 章研究与书籍目录同步记录。
- [附录 B.10 服务化部署、控制面与数据面分离文档刷新审计 2026-06-04](06-verification/10-service-deployment-control-data-plane-2026-06-04.md)：issue #250 服务化部署方案和架构目录同步记录。
- [附录 B.11 文档发版准备审计 2026-06-05](06-verification/11-documentation-release-readiness-2026-06-05.md)：发版导航、文件清单、本地链接检查和文档-only 改动边界。
- [附录 B.12 图数据库、知识图谱与 CodeGraph 深度研究归档 2026-06-05](06-verification/12-graph-database-codegraph-deep-research-archive-2026-06-05.md)：arXiv、X.com、Reddit 和开源来源清单、研究产物、竞品特性 issue 与验证状态归档。
- [附录 B.13 文档与自迭代准备度验证记录 2026-08-18](06-verification/13-documentation-self-iteration-readiness-2026-08-18.md)：记录当前已确认的 Rust/package/Web build/runtime/browser/coverage 证据、已通过的 focused-fast performance 报告、本地 `--with-deps` 环境限制、仍 pending 的 exhaustive/Kubernetes accuracy 证据，以及失败的 Kubernetes 210 秒性能 rail。
- [附录 B.14 软件全域证据优先级验证记录 2026-08-31](06-verification/14-software-global-evidence-priority-2026-08-31.md)：记录 software-global typed evidence 排序的代码图分析、release-binary A/B、预算波动、owner tests、90.01% 覆盖率与未关闭边界。
- [附录 B.15 Durable Worktree Delta 与固定身份查询验证记录 2026-08-31](06-verification/15-durable-worktree-delta-and-pinned-query-2026-08-31.md)：记录有界 delta batching、lease takeover、release 产品自迭代、全量测试与覆盖率、真实仓库回放和显式 auto-workspace 边界。
- [附录 B.16 地图与图关系存储验收 2026-09-07](06-verification/16-map-graph-storage-acceptance-2026-09-07.md)
- [附录 B.17 冷索引无损优化验证 2026-09-17](06-verification/17-lossless-cold-index-2026-09-17.md)
- [附录 B.18 自迭代失败用例修复验证 2026-09-18](06-verification/18-self-iteration-failed-cases-2026-09-18.md)
- [附录 B.19 1.1.23 发布文档验证 2026-12-15](06-verification/19-release-documentation-2026-12-15.md)
- [附录 B.20 1.2.0 发布门禁验证 2026-12-15](06-verification/20-release-gates-2026-12-15.md)
- [附录 B.21 1.2.1 增量索引发布验证 2026-12-15](06-verification/21-incremental-index-release-2026-12-15.md)
- [附录 B.22 1.2.2 索引升级与回退验证 2026-12-16](06-verification/22-index-upgrade-2026-12-16.md)

- [研究材料与地图事务](01-user-guide/17-research-workflow.md)
