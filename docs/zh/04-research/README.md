# 研究资料总览

[中文](../../zh/04-research/README.md) | [English](../../en/04-research/README.md)

> 文档版本: 1.2
> 编制日期: 2026-08-11
> 范围: 研究来源、研究目标、竞争力判断、场景化落地和前瞻路线。

`04-research` 不是资料归档目录，而是 `relay-knowledge` 的前瞻判断层。研究结论必须回答四个问题: 来源是否可信，目标是否服务产品场景，外部经验如何取长补短，以及哪些能力会形成未来竞争力。

## 研究原则

- **来源优先级清晰**: 官方规范和产品文档用于确认协议、接口和生态方向；论文用于识别算法边界和长期趋势；开源项目用于验证工程可行性；内部基准用于校准 relay-knowledge 的真实差距。
- **目标面向未来**: 研究不只解释当前实现，还要提前识别 GraphRAG、Agent 协议、代码图、多模态证据、后台服务和评估体系的演进压力。
- **取长补短**: 借鉴成熟系统的产品抽象、算法组合和运维经验，但不复制会破坏本地优先、可审计、版本一致性和授权边界的设计。
- **场景驱动**: 每条研究结论都应能落到用户上手、代码仓库理解、Agent 检索、服务化运行、索引恢复或质量评估等明确场景。

## 来源分层

| 来源层级 | 典型来源 | 用途 | 采用规则 |
| --- | --- | --- | --- |
| 官方规范与产品文档 | Microsoft GraphRAG、MCP、A2A、OpenAI File Search、Neo4j GraphRAG | 判断生态接口、协议约束和用户体验默认值 | 作为事实来源，避免用二手解读替代 |
| 论文与综述 | KG construction、KG refinement、RAG、GraphRAG、KGE、HybridRAG | 判断算法边界、质量风险和长期路线 | 只转化为可测试的架构原则 |
| 搜索、数据库与系统工程 | Lucene/BM25、Vespa/OpenSearch、Everything、plocate、Zoekt、RocksDB、Zanzibar、TAO、SRE | 验证高性能索引、权限过滤、后台恢复、过载保护和可观测性做法 | 采用通用机制，不绑定外部桌面搜索或云服务依赖 |
| 开源实现与工程案例 | ai-knowledge-graph、Tree-sitter、Codebase-Memory、GitHub code navigation | 验证 pipeline、解析、索引和 Agent 接入可行性 | 采用能力语义，不照搬脚本边界 |
| 社区与采用信号 | X.com、Reddit、Trendshift、GitHub 讨论区 | 发现真实痛点、产品语言、采用热度、质疑点和供应链风险 | 只作为需求发现和热度信号，性能或正确性必须回到论文、代码、基准或官方文档验证 |
| 项目内部材料 | 架构规格、能力说明、relay-teams 基准、自迭代记录 | 对照当前实现、关闭差距和安排优先级 | 作为落地约束和验收基线 |

核心一手来源入口:

- Microsoft GraphRAG 查询引擎: <https://microsoft.github.io/graphrag/query/overview/>
- Microsoft Research DRIFT Search: <https://www.microsoft.com/en-us/research/blog/introducing-drift-search-combining-global-and-local-search-methods-to-improve-quality-and-efficiency/>
- MCP Streamable HTTP 传输规范: <https://modelcontextprotocol.io/specification/2025-11-25/basic/transports>
- A2A 协议规范: <https://a2a-protocol.org/dev/specification/>
- OpenAI File Search: <https://platform.openai.com/docs/guides/tools-file-search/>
- Neo4j GraphRAG: <https://neo4j.com/labs/genai-ecosystem/graphrag/>
- Everything indexes: <https://www.voidtools.com/support/everything/indexes>
- plocate: <https://plocate.sesse.net/>
- Sourcegraph/Zoekt: <https://github.com/sourcegraph/zoekt>
- Hierarchical BM25 论文: <https://arxiv.org/abs/2608.00229>, <https://arxiv.org/html/2608.00229v1>
- 2026 CodeGraph/Understand Anything X 趋势捕获: <https://trendshift.io/repositories/26949>, <https://trendshift.io/repositories/23482>
- 2026 CodeGraph/Graphify/Understand Anything Reddit 讨论入口: <https://www.reddit.com/r/ClaudeAI/comments/1rp6pkr/i_built_an_mcp_server_that_gives_claude_code_a/>, <https://www.reddit.com/r/ClaudeAI/comments/1ss28rj/i_built_a_graphify_skill_for_claude_code_that/>, <https://www.reddit.com/r/ClaudeCode/comments/1ttwyr0/understand_anything_vs_graphify_experience_and/>

## 关键竞争力

- **本地优先且可治理**: 默认在用户授权范围内运行，配置、索引、日志和服务状态可诊断、可暂停、可恢复。
- **图版本与索引新鲜度**: 图事实、BM25、语义索引、向量索引和社区摘要必须能说明对应版本，避免过期上下文进入答案。
- **三层检索与可解释 Context Pack**: 关键词、语义和向量检索各自发挥优势，再通过图路径、证据和排序解释组织上下文。
- **代码知识图谱**: 用 Git snapshot、Tree-sitter、符号/引用图和影响分析，把代码仓库从文本搜索升级为结构化知识空间。
- **本机文件高速检索**: 用独立文件名/路径、metadata、内容和变更游标 read model，把桌面文件定位、文档内容检索和图谱上下文连接起来，同时保持授权和 freshness 可解释。
- **Agent 互操作**: MCP/ACP 是接入层，核心服务仍保持清晰 API 和授权边界，未来可扩展到 A2A 网关。

## 章节导读

- [第 1 章 2026 行业能力快照与差距分析](01-industry-capability-snapshot-2026.md): 从行业信号提炼产品差距和前瞻方向。
- [第 2 章 知识图谱技术研究总结](02-knowledge-graph-research.md): 从论文和工程研究提炼图模型、索引和质量原则。
- [第 3 章 arXiv 知识图谱论文深度洞察](03-arxiv-knowledge-graph-paper-insights.md): 将研究前沿转化为 relay-knowledge 的算法雷达。
- [第 4 章 ai-knowledge-graph 参考项目分析](04-ai-knowledge-graph-reference-analysis.md): 从开源 pipeline 中选择性吸收可产品化经验。
- [第 5 章 代码仓库 Tree-sitter 检索研究材料](05-code-repository-tree-sitter-retrieval-research.md): 明确代码图、增量索引和混合检索的工程路线。
- [第 6 章 Agent 协议图检索接入研究](06-agent-protocol-graph-retrieval-research.md): 规划 MCP/ACP/A2A 下的图检索互操作。
- [第 7 章 relay-knowledge 实现借鉴落地路线](07-relay-knowledge-implementation-reference.md): 将研究结论收敛为实现优先级和差距关闭路线。
- [第 8 章 竞争力、高性能与本机文件检索研究 2026](08-competitive-performance-research-2026.md): 从 GraphRAG、混合搜索、向量索引、代码搜索、本机文件检索、图存储和 SRE 实践中提炼优化建议。
- [第 9 章 GitNexus 功能与界面实现研究 2026](09-gitnexus-reference-analysis-2026.md): 分析 GitNexus 的 CLI/MCP/HTTP 后端、代码图谱、Web 图谱界面、Agent 工作流和后续改进点。
- [第 10 章 软件全域建模研究 2026](10-software-global-domain-modeling-research-2026.md): 从软件工程 KG、代码知识图、SBOM、SDK/依赖版本、动态图谱和代码生成研究中提炼全域建模路线。
- [第 11 章 软件全域建模、CodeGraph 与 Search Everything 对比研究 2026](11-software-global-codegraph-search-everything-comparison-2026.md): 基于 2026 年 arXiv、X.com、Reddit 和开源项目，对全域建模、代码图谱、Agentic GraphRAG、确定性 Code RAG、全域搜索和已提竞品特性 issue 做来源可追溯的对比。
- [第 12 章 分层 BM25 算法分析 2026](12-hierarchical-bm25-analysis-2026.md): 区分论文的十亿规模证据与 relay-knowledge 的 single-FTS route-intersection SQLite 落地，并明确正确性边界、fallback 门禁和待测基准。
- 第 13 章 [快照证据与图谱检索预算](13-snapshot-evidence-and-graph-retrieval-budgets-2026.md) 记录提交核对、连通邻域、按字节打包和恢复实验。
