# 代码仓库基础能力

[中文](./08-code-repository-basics.md) | [English](../../en/02-capabilities/08-code-repository-basics.md)

> 文档版本: 2.2
> 编制日期: 2026-08-27
> 适用范围: 第二卷能力说明

## 能力定位

代码仓库基础能力让用户把 Git 仓库或非 Git source directory 注册为一等 source，按 clean snapshot 或 filesystem synthetic snapshot 索引，并通过同一 application service 查询代码上下文。

## 用户可见行为

```bash
relay-knowledge repo register /path/to/relay-knowledge --path src
relay-knowledge repo index relay-knowledge --ref HEAD --format json
relay-knowledge repo query relay-knowledge --query retry_policy --kind definition --ref HEAD --path src --language rust --freshness wait-until-fresh --limit 10 --format json
relay-knowledge repo query relay-knowledge --query RetryPolicy --kind symbol --exclude-generated --format json
relay-knowledge repo query relay-knowledge --query serde --kind sbom --ref HEAD --format json
relay-knowledge repo framework frontend --framework angular --kind component --path src/app --freshness wait-until-fresh --limit 50 --format json
relay-knowledge repo graph stone-star --focus knowledge/investment-research/rates.md --path knowledge/investment-research --ref HEAD --format json
relay-knowledge repo update relay-knowledge --format json
relay-knowledge repo status relay-knowledge --format json
```

需要定位耗时阶段时，先固定提交和授权目录。将 `repo index` 的 JSON 结果保存到 `index-result.json`。以下 Bash 命令先显示完整计时，再列出耗时最长的三个阶段和对应的毫秒数。缺少计时时没有输出。

```bash
jq '.summary.progress.phase_timings_ms // empty' index-result.json
jq -r '.summary.progress.phase_timings_ms // empty |
  del(.workflow) | to_entries | map(select(.value > 0)) |
  sort_by(-.value) | .[:3][] | [.key, .value] | @tsv' index-result.json
```

`workflow` 表示工作进程领取任务后到维护结束的总耗时，已经包含下表中的各项。准备工作、续租和目录核对会占用部分时间。CLI 启动、排队和调用方后续检查需要单独计时。

| 字段 | 覆盖的工作 |
| --- | --- |
| `snapshot` | 准备全量计划，或计算增量差异并解析变更文件 |
| `parse_and_write` | 全量构建中并行的解析和分批写入，重叠部分只计一次 |
| `incremental_apply` | 应用增量快照，包括历史事实和检索文档的校验及复制 |
| `reference_groups` | 分页清理旧引用、发现分组和生成检索文档 |
| `calls_and_search` | 生成调用边和调用全文索引，包含本次提交 |
| `other_finalization` | 其他收尾步骤，包括引用解析、类型归属和调用目标解析 |
| `business_projection`、`software_projection` | 业务图谱和软件图谱各自的发布工作 |
| `maintenance` | 发布后的 SQLite 维护和有界历史清理 |

只统计本次尝试。小于一毫秒或本次未执行的阶段可以为零。复用已有结果、仍在排队、读取已发布回执或使用旧版时可以缺少该字段。结合 `task.mode`、`checkpoint.state` 和指定提交的 `repo status` 判断是否真正完成。

省略 `--alias` 或传入空 alias 时，注册会使用解析后的 Git root 或 filesystem root 目录名作为稳定仓库 alias。agent 首次注册项目时应优先使用这个默认值，让后续 session 复用同一索引；`--alias` 仍可作为显式覆盖。

`repo query` 支持 `--limit`、`--ref`、可重复 `--path`、可重复 `--language`、`--exclude-generated` 和 freshness policy。`repo register` 会拒绝 language filter，确保混合语言仓库保留完整语言面；需要收窄结果时在查询期使用 `--language`。

`repo graph` 在已发布的最新有效快照或保留的有效历史快照上读取 [OKF v0.2](https://github.com/GoogleCloudPlatform/open-knowledge-format/blob/ad30107c31c06aec8a7d5636e0d1058118604e6f/SPEC.md) 文档关系。焦点文件必须位于显式指定的目录根内。`--path .` 表示仓库根目录。此查询不会读取工作树，也不会触发建库。Markdown 文件需要可解析的 YAML 头部和非空字符串 `type` 才能作为概念。`index.md` 和 `log.md` 是保留文件。

| 原文中的证据 | 图谱中的表示 |
| --- | --- |
| 指向目录内已知概念的正文链接 | `concept_link` 保留作者给出的方向。可沿反向查找引用者 |
| `sources` 中能定位到概念的资源 | `cites_source` 指向该概念。来源 `id` 可选 |
| 外部 URL 或范围标识 | `cites_source` 指向 `external_source`。不访问外部地址 |
| 具有路径形式但未能定位到概念的资源 | `cites_source` 指向 `unresolved_source`，保留解析状态和目标提示 |

正文支持行内链接和实际使用的完整、折叠或简写引用链接。忽略围栏代码、行内代码、图片目标和未使用的引用定义。解析器支持尖括号和链接标题，移除查询参数与片段，处理 ASCII 标点转义和 UTF-8 百分号解码。每个概念最多接纳 256 个不同的正文目标和 256 条来源记录。查看节点上的 `details.link_extraction_truncated` 和 `details.source_extraction_truncated` 以确定哪个环节发生了截断。

CLI 和 HTTP 最多遍历两跳概念，返回上限为 100 个节点和 200 条边。广度优先遍历与节点、边的组装在复制响应对象前，按请求预算限制候选数量。投影在有并发上限的阻塞工作线程中执行。

MCP 的 `relay_repository_graph` 还受访问策略中的节点和边上限约束。`max_context_bytes` 限制整个 `structuredContent` 对象的紧凑 JSON 字节数，包含元数据、作用域、回显请求、节点、边和截断标记。外层文本摘要、`isError` 与 JSON-RPC 信封不计入该预算。序列化与近线性裁剪共用独立的 4 个并发名额。最小结构化响应仍放不下时返回 `limit_exceeded`。请求超时或取消会停止等待，已运行的工作线程持有名额直到结束。

每个请求最多指定 256 个目录根，焦点路径和各路径分别不超过 4,096 个 UTF-8 字节。Rust 调用方应通过 `RepositoryGraphNeighborhoodRequest::new` 规范化路径。两条读取路径在组装邻域前都会重新检查反序列化或改写后的请求，校验遍历上限与目录根。存储选择包含焦点文件的最具体目录根，使用参数化、大小写敏感的路径范围查询。

`projection_source=indexed_okf_v1` 从所选快照读取精简事实，最多接纳 16,384 个 Markdown 文件，UTF-8 路径与事实合计不超过 16 MiB，每份编码值最多 256 KiB。`documents_examined` 包含非概念文件。解析阶段保留原始链接目标，使同一文件在不同嵌套目录中查询时，`/` 总是绑定本次请求的目录根。

合格记录中若存在 SQL NULL，整个目录改用 `projection_source=indexed_markdown`，包括升级后或混合的快照。该路径最多预检 2,049 条元数据，允许最多 2,048 个文件和 8 MiB 索引源文。源文窗口必须依次无损覆盖 `0..file.byte_len`。投影损坏、分块不连续或超过输入预算均报错，避免从部分文件推断反向链接不存在。

`text_only` 状态的 Markdown 也可能保留 512 KiB 词法窗口以后的 OKF 链接。解析工作线程只能使用完整有效的 UTF-8 文档，输入上限为 8 MiB，YAML 头部上限为 512 KiB。代码索引仍报告原有的大小诊断。分别检查 `content_integrity` 和 `truncated`。投影不可用时，必须在更小的文档预算内完成无损源文读取。同段数字金额的美元符号被误配成公式时，解析器会保留中间的链接。

两种读取方式都将规范化后的关系目标限制为合计 32 MiB。每个目标按实际字节数加一个 Rust `String` 头部计费，限制长目录下大量短链接展开时的开销。超出链接和来源数量限制或来源资源超过 4,096 字节时会设置 `truncated`，此时返回的证据不完整。

深度按焦点到概念的跳数计算，被引用的资源叶节点可以再多一跳。每个返回节点都有 `details.hop_distance`。边数过小或 MCP 按字节裁剪时，每个保留的非焦点节点仍有一条边连接到更靠近焦点一跳的节点。边方向与原文一致。目录内任一文档的抽取截断都可能隐藏反向链接，即使焦点文件完整，也需检查 `truncated` 和 `content_integrity`。没有找到文件不足以证明文件不存在。

历史提交和较新发布若具有相同的 Git 树，可以复用同一索引作用域。查询、影响分析和特性开关读取按实际拥有该作用域的请求版本标记证据，包含仍保留的提交别名。未知提交不能借用无关发布的证据。可通过[快照就绪检查](../01-user-guide/03-cli-command-reference.md)单独核验最近一次发布。

`definition`、`references` 和 `hybrid` 查询会先使用已索引代码图与 SQLite FTS；当这些层存在明确召回缺口时，才在已索引 commit 的候选文件上执行有界内部 exact-text source fallback。兜底结果以 `lexical` 和 `text_fallback` layer 暴露，不能替代 resolved reference/call/import edge。

protobuf stub、swagger/OpenAPI client、minified bundle、仓库根层 `build/`/`dist/` output 和 `target/generated/` output 等生成文件仍会被索引，以保留图完整性。索引会通过路径和文件头信号记录 generated-file metadata，report totals 会拆分手写与生成 symbol 数量，默认检索会降低生成文件命中的排序分；`--exclude-generated` 会从结构化检索和有界 source fallback 结果中排除生成文件。

冷启动 full `repo index` 返回 queued task handle，由后台 worker 在 lease 与事务级 publication generation 下写入。`repo update` 复用同一 durable path；省略 base/head 时默认最近发布 clean commit 与 `HEAD`，入队前固定 ref。原生 Git ref 变化是 hint，默认五秒的受界 HEAD reconciliation 兜底 linked worktree、漏报与重启。Admission 每仓库最多允许 32 个、全局最多 256 个未完成 task，超载返回可重试的 `qos_rejected`。`service run` 恢复过期 lease，`repo status` 暴露 task/checkpoint/finalization/retention。发布后保留 active 与 latest-two-success window 的并集（通常重叠），以及最近 incremental predecessor、active worktree overlay 的 clean base、未完成 task 和 repository-set pin；旧 fact/search/software state 先逻辑退役，后续 durable GC 每个 maintenance transaction 只推进一个 scope-GC phase，该 phase 在受影响的应用表之间合计最多删除 512 个物理行。完成态 task history 另行受界。

仓库级 retention 另行把用户管理 repository set 之外的已索引仓库数默认限制为 10。成功发布后以及有界 maintenance 期间，系统选择成功发布时间最旧的合格仓库，记录持久化 repository-retention 父任务，并通过同一套分阶段 scope GC 退役该仓库的 scope。该流程保留仓库注册和 alias，不阻止新索引准入，并保护未完成 task 的 target/base 以及父任务 cutoff 之后的新发布。Automatic-workspace membership 不提供豁免，用户管理 repository-set membership 提供豁免。

## 竞争力特性

仓库索引绑定 repository id、resolved commit、tree hash 和 path filter。查询期 language filter 会在完整语言 scope 上继续收窄。相同树可以复用 scope，rebase 或 force-moved head 需要新索引，dirty worktree 通过 worktree overlay 显式建模。

代码源码布局识别不再局限于顶层 `src/` 目录。索引器和 import 解析会识别
`external_deps/`、`packages/`、`modules/`、`plugins/`、`extensions/`、
`Sources/`、`lib/` 等目录下的真实源码，也支持
`modules/<name>/src/main/java` 这类嵌套 JVM source root。当注册 scope 覆盖整个仓库时，
Git tree 决定哪些目录是源码证据：被 Git 跟踪的 `.cloudbuild/`、`.cid/`、
`.build_config/`、`build/`、`dist/`、`vendor/` 和 `third_party/` 路径都会按
普通索引候选处理，而不会只因目录名被拒绝。文件级保护仍会跳过二进制/媒体资产和
`*.jsonl` 数据集转储，除非显式 path filter opt in。脏工作树 overlay 仍通过
Git status 处理 untracked 文件，且不会递归展开未跟踪的宽泛依赖、缓存或构建目录，
除非显式 path filter opt in。

非 Git source directory 没有 tracked tree 作为目录权威，因此默认使用白名单扫描：
根层支持的 source/config/docs 文件，以及 `src/`、`include/`、`lib/`、`Sources/`、
`packages/`、`modules/`、`plugins/`、`extensions/`、`docs/`、`config/` 等
source-like roots 会进入索引；`build/`、`dist/`、`target/`、`node_modules/`、
`vendor/`、`third_party/`、cache、virtualenv 和 coverage 目录默认跳过，只有显式
`--path` opt in 时才会扫描。非 Git 的 `HEAD` 或其他 ref selector 会解析到当前
filesystem synthetic snapshot，full、incremental 和 worktree overlay 共享同一套
filesystem fingerprint 语义。

例如，混合布局仓库可以注册 `--path external_deps/python_sdk`、
`--path plugins/example.com/nonstandard/session` 或
`--path modules/payment/src/main/java` 来索引这些授权源码；如果注册时刻意收窄为
`--path src`，那么 `vendor/pkg`、`third_party/pkg` 或 `build/` 会继续处于注册
scope 之外，直到用户显式放宽 path filter。

## 命令/API 入口

窄类型包括 `symbol`、`definition`、`references`、`callers`、`callees`、`imports` 和 `sbom`。`--kind hybrid` 同时检索 symbol、definition、reference、import、call 和 chunk。`--kind sbom` 检索索引期从 Cargo、npm、Go、Python、Maven effective `pom.xml`/BOM、Gradle 和 Conan manifest/lockfile 提取的依赖清单；它是本地 inventory，不执行包管理器、不解析传递依赖，也不做漏洞或许可证合规分析。import resolution 覆盖 parser 支持语言的同仓库本地 import/use/module 关系，包括 JavaScript/JSX、Kotlin、Scala、C#、PHP、Rust 和 Swift；没有授权索引源码的包管理器或 SDK import 保持 unresolved edge metadata，而不是 parser degradation。调用图检索会对跨语言调用目标做规范化：C/C++ 互调、Go cgo 的 `C.*` 调用和 Rust FFI/bindings 路径会解析到同仓库里的 C/C++ 符号；当 header 声明、FFI scoped 声明和实现共享同一个叶子名时，唯一实现优先作为 resolved call target，signature-only 声明不会阻断后续实现候选。`C.*` leaf fallback 只用于 Go cgo 文件，call target 只会解析到 callable 符号。普通命名空间调用不会只按叶子名合并，例如 `module::connect` 或 `module::sys::connect` 不会被当作 `connect` 的 FFI 调用别名；已解析 FFI 调用保留原始 scoped hint，因此 `rk_c_decode` 和 `ffi::rk_c_decode` 查询都能匹配对应调用边。

查询 Rust 固有方法可用 `repo query core --kind definition --query 'lang:rust Cache::new' --ref <commit> --format json`，也可指定 `--kind symbol`。返回 `type_owner` 时，符号 ID 和字节范围属于方法，`edge_target_hint` 给出类型拼写。`edge_resolution_state=resolved` 表示已确认索引中的类型声明，其他状态只能证明该 `impl` 下存在方法。同名类型分布在多个模块时需限定路径。确认调用关系还需另查调用方。这种两段式名称也支持 `Phase::Waiting` 等枚举变体。

Rust enum variant 和 C/C++ enumerator 会作为挂在 enum owner 下的结构化 `enum_member` symbol 写入索引，因此 `--kind symbol` 和 `--kind definition` 可以解析 `Color.Red` 或 `Direction.kForward` 这类身份，而不依赖 text fallback。其他语言的 enum case 形态应按语言补充 parser fixture 后再纳入结构化 enum-member 覆盖范围。

`repo feature-flags` 是独立只读入口，用于枚举或过滤 indexed scope 内的配置驱动特性开关图。它返回按开关分组的配置来源和 `defines_config`、`reads_config`、`guards_code` 关系，而不是把 feature flag 作为普通 `repo query --kind` 值。

`repo framework` 是对应的 Angular/Vue component-template 语义独立图视图。Angular 抽取会从 decorator 与 HTML template 记录 component、directive、pipe、template、input 和 output node。Vue 单文件组件保留普通 TypeScript/JavaScript symbol 与 import，同时记录 prop、emit、model、slot、template variable 和 control-flow node。类型化 edge 覆盖 template ownership、declaration、component render、input binding、output handling、read/write、directive use 与 slot provision。可重复的 `--framework`、`--kind`、`--path` filter 会下推到有界 storage query；响应独立返回 graph node/edge 并显式标记 truncation，不把这些 fact 塞进普通 `repo query --kind` 结果。

Framework fact 是普通代码图所在 durable repository snapshot 与 publication fence 内的派生状态。索引会限制每文件的 framework node/edge 数量，查询期 target resolution 也保持受界；授权 indexed scope 外的 package 或 component 保持 unresolved metadata。旧索引升级后会幂等创建增量表，并把尚未包含 framework fact 的 legacy code scope 标为 stale；需要 fresh framework 结果前，应通过普通 full `repo index` 重建。

通用配置和文档文件会进入同一代码图，而不是单独的文档索引。`.conf` 复用 INI/key-value 语法面，输出 section、config 和布尔 feature-flag facts；Markdown 输出 heading symbol，并把本地 inline link、图片链接和引用式链接定义写为 import facts；JSON 输出稳定点分配置路径，数组统一使用 `[]`。这些文件仍保留文件级 chunk，因此正文、配置值和局部 partial parse 内容可被 `hybrid` 与 BM25 召回。

## 降级与诊断

Unsupported、非法 UTF-8、二进制或超大文件会降级为 text-only chunk。包含不可恢复 error node 的 syntax tree 以 partial 状态索引，并记录 file diagnostic；C/C++ 宏密集文件如果 error node 局限在 macro expansion、有界 preprocessor directive 或 decorator declaration，且仍能抽取可靠 symbol、reference 或 import，可以保持 parsed。外部依赖源码缺失只作为 unresolved edge coverage metadata 暴露，不写入 `degraded_reason`。source fallback 候选路径、候选文件、物化字节或单行长度预算问题只降级 query-time exact-text fallback，响应必须保留 `degraded_reason`，已有结构化命中仍然可用。

## 关联架构章节

- [Source Scope 模型](../03-architecture-specs/04-source-scope-model.md)
- [Tree-sitter 抽取与增量索引](../03-architecture-specs/12-tree-sitter-extraction-and-incremental-indexing.md)
- [代码检索排序与影响分析](../03-architecture-specs/13-code-retrieval-ranking-and-impact-analysis.md)

---

导航: 上一章: [7. 多模态证据能力](07-multimodal-evidence-capability.md) | 下一章: [9. 代码图竞争力特性](09-code-graph-competitive-features.md)
