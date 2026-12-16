# Tree-sitter 抽取与增量索引

[中文](../../zh/03-architecture-specs/12-tree-sitter-extraction-and-incremental-indexing.md) | [English](../../en/03-architecture-specs/12-tree-sitter-extraction-and-incremental-indexing.md)

> 文档版本: 2.9
> 编制日期: 2026-08-30
> 适用范围: 第三卷架构与算法白皮书

## 1. 设计结论

Tree-sitter 是代码结构入口，但不是全能语义分析器。架构必须把 grammar、query capture、错误降级、增量候选缩小和索引刷新串成可恢复 pipeline，使 unsupported language 或不可恢复 parse error 只降级局部能力，不破坏整体检索；C/C++ macro、preprocessor 和 decorator 区域的可恢复 parse error 在抽取仍可靠时应继续保留结构化事实。

## 2. 语言注册

每个语言注册项包含：language id、file extensions、tree-sitter grammar、capture queries、comment rules、identifier segmentation 和 fallback chunker。缺失 grammar 时，文件仍进入 text chunk 和 BM25 路径。查询时的 source fallback 不是 grammar 替代品；它只能在已索引源码候选上补充精确文本证据，不能创建图事实。

配置、构建和模板 grammar 注册在代码配置模块下，而不是运行时配置模块。支持面包括 Markdown、XML、Bazel/Starlark、Make、CMake、Dockerfile/Containerfile、Java properties、TOML、INI/`.conf`、YAML、JSON、Go module、Ninja、Jinja2 和 Go template。这些格式写入普通 file、symbol、reference、import、dependency、feature-flag 和 chunk facts，查询 API 不需要为配置检索引入独立 schema。SQL 作为 `.sql` 文件的代码 grammar 注册，会在同一套仓库代码图表中写入 table、view/materialized view、function/procedure、trigger、type 等 schema object 符号，以及 SQL 对象引用和调用引用。层级配置格式必须写入稳定的点分路径；数组和数组表使用 `[]` 而不是数字下标，例如 `server.port`、`containers[].name` 和 `bin[].name`。

结构化文档和配置文件采用 Tree-sitter AST 加产品规则的组合。Tree-sitter 负责识别 Markdown 标题、链接定义、inline link、JSON pair/array 和 INI section/setting 的语法节点、range 与 error node；产品规则负责把 JSON 数组折叠成 `[]` 路径、把 INI section 和 setting 合成点分名称、过滤 Markdown 外部 URL 或 anchor-only 链接，并把本地 Markdown 链接写成 unresolved import metadata。Markdown 和配置文件即使存在 symbol 级 chunk，也必须保留文件级 chunk，保证正文、配置值和局部 parse failure 仍可通过 BM25/hybrid 召回。

OKF 索引在解析工作线程中使用已获准读取的完整 Markdown。普通词法窗口的 512 KiB 不足时，可以复用内存中原有的 UTF-8 文件内容，单文件总计最多 8 MiB。词法分块保持原上限，YAML 头部最多 512 KiB，编码后的投影最多 256 KiB。输入超限或文本存在有损转换时，不能把前缀作为完整投影。存储读取必须在原有上限内取得完整的索引文本，否则明确报错。原有的纯文本状态仍然可见。

代码导入与 OKF 链接共用行内解析器。两个紧跟数字的单美元符号被语法树误配为公式时，可能遮蔽价格间的链接。参考 [Pandoc 的数学结束分隔符规则](https://pandoc.org/MANUAL.html#extension-tex_math_dollars)，工作线程仅在字节对齐的副本中遮蔽这类分隔符，对行内区域最多额外解析一次，按原始字节取回目标。行内代码、真实公式和图片目标仍然不产生概念边。Markdown 文件导入仍可包含图片。

Parser 实现必须把语言专属规则放在高内聚的语言目录中。Node kind 分类、语言专属 import 抽取、C/C++ 手工恢复逻辑归入 `src/relay_knowledge/code/parser/languages/<language>/`；通用解析流程、syntax helper、文本校验、依赖清单解析和 chunk 构建保留在 parser 层共享模块。

Bash import 抽取把 shell 转义后的 dot builtin `\.` 视为与 `.` 相同的语义。识别边界只接受完整 command token，后面必须是空白和非空 operand，因此 `\.helper` 之类的前缀不是 import。Parser 保留原始源码拼写与 range，本地 target resolution 则复用普通 dot builtin 的同一套有界路径规则。

Rust trait implementation item 使用语言内聚的结构化补充规则：`impl Trait for Type` 产生一个以目标 type 命名、覆盖完整 implementation item 的 `implementation` symbol。Inherent `impl Type` block 不产生这条补充 symbol，因为其内部 method 已提供结构化事实；对每个 inherent block 再制造候选会扩大 definition 候选集，却不会增加 trait relationship surface。

## 3. Capture Contract

Query captures 输出统一结构：definition、reference、call、import、feature flag/config usage、doc comment、symbol span、body span 和 chunk span。Capture 结果在写入前必须经过 scope、path、line/column 和 content hash 校验。

Symbol documentation 同时接受既有的语言特定 line-doc 形式和与声明直接相邻的 documentation block。`/** ... */` 是 symbol-level block 形式；`/*! ... */` 只在其语义确属 owner documentation 的语言中接受。Rust 的 `/*! ... */` 属于 module/crate inner doc；在尚未建模 module owner fact 时，明确不把它绑定到下一声明。Block 规范化会移除定界符、CRLF 残留、首尾空行和每行 leading `*`；普通 `/* ... */` 绝不能提升为文档。普通 symbol 的 owner lookback 仍限制为 4,096 bytes；class、interface、struct、trait 等 type declaration 可以在 UTF-8 边界内使用最多 16,384 bytes 的 scan window，以覆盖合法但较长的类型级 Javadoc。查找窗口与持久化预算必须分离：无论 scan window 多大，只保留文档开头最多 4,096 bytes、64 行的 UTF-8 安全摘要。Block 与 owner 之间的空白消耗同一 scan budget，更早的 block 不能伪装成相邻文档，并且摘要只绑定到紧随其后的一个声明。

Documentation owner 与 symbol extent 是两项独立 capture fact。C/C++ tag 可能只暴露 `function_declarator`，因此 documentation anchor 必须上溯到所属 declaration 或 function definition，再穿过外层 template declaration；Java annotation 则继续属于其 declaration owner。该 anchor 只用于寻找相邻文档，不能扩大 symbol byte/line range、signature 或 stable identity；同一 symbol 后续被更宽的 manual representation 替换时，也必须保留已经抽取的 owner documentation。这组语义以 `doc-block-owner-anchor-v2` 和 `bounded-type-doc-summary-v1` code-fact component 持久化，必须通过可恢复 full index 重建事实。

调用事实记录选择器在原始文件中的半开字节区间。同一行的两个选择器有独立身份。PHP 补取普通函数、相对命名空间和空安全方法，区分获取可调用对象的 `f(...)` 与实际传入展开参数的 `f(...$args)`。Swift 最多沿 16 层接近调用后缀的右操作数、导航或构造类型定位成员，泛型实参不充当调用目标。带接收者或 PHP 命名空间的未证明调用保留 `target_hint` 和 `unresolved`，避免仅靠本地同名函数绑定。

Ruby 的标签查询要求调用方提供局部绑定信息。显式方法发送沿用语法捕获，裸标识符在现有前序遍历中按源码顺序处理。参数、赋值和块内局部绑定按词法作用域保存。块可以读取外层名字，方法、类、模块有独立边界。查找最多上溯 64 层，超过后跳过无法判定的裸标识符。动态分派仍须在源码中核实。

Rust 实例方法的语法标签与手工补充必须指向相同的 `field_identifier`。对 `client.fetch()?.decode::<Item>()` 分别记录 `fetch` 和 `decode`，接收者保存在目标提示中。这样既能让同一选择器的两个来源去重，又能避免沿长链反复扫描接收者子树。关联函数继续保留 `Type::function` 限定路径。相同名字在同一行出现两次时，每个实际调用仍有自己的字节范围。

## 4. 全量构建

```text
resolve snapshot
  -> enumerate authorized files
  -> batch parse and chunk
  -> write file/symbol/reference/feature-flag/chunk facts
  -> finalize cross-batch edges
  -> refresh scoped code search document 与 software projection
  -> mark scope fresh
```

全量构建过程中旧 fresh scope 继续服务查询；新 scope 只有 finalize 成功后才成为 fresh。

fresh full-index 复用是只读 eligibility path，不是 derived-index refresh path。只有 exact content/workspace scope 的兼容 checkpoint 不存在或已是终态 `completed`、同 repository/scope 的 software projection 明确存在且非 stale，并且 disabled workspace request 不再有该仓库拥有的 automatic workspace state 需要删除时，才能立即返回 completed；不得拿 projection 与无关的全局 graph version 比较。checkpoint 仍为非终态、projection 缺失或 stale，或者 disabled-workspace cleanup 仍有实际状态要清理时，必须进入普通 durable code-index task，由 live attempt fence 覆盖 cleanup、projection rebuild、receipt publication 与 partitioned catalog handoff。真正 fresh 的 scope 复用不产生 SQLite 写入，并如实报告零写入进度。

SQLite 按有检查点的事务完成索引。查询索引的当前计划写入 `finalizing:build_query_indexes:v5:N`，`N` 是最后完成的序号。v1 有 16 个位置，v2 在序号 16 增加 `code_repository_imports_scope_path_line_lookup`。v3 保留 17 个位置，停用序号 1 对应的 `code_repository_symbols_lookup (source_scope, name, qualified_name, path)` 的创建。v4 扩展到 19 个位置，v5 扩展到 23 个。系统不会自动删除已停用的索引。同名索引存在时，启动、游标验证、修复与发布仍要求所属表、非唯一且非部分索引的属性、列顺序、升序方向和 `BINARY` 排序规则完全匹配。v1 和 v2 游标只有在该物理索引存在且匹配时才能通过序号 1。v3 至 v5 游标与当前计划的全局检查允许该索引缺失。在旧计划范围内推进仍保留其原始版本，超出已验证的旧计划范围才升级到当前版本。格式错误、序号越界和未知版本都会中止操作。

单个事务校验完整 file prefix 与 fence、最多创建一个 required index、以 CAS 推进 checkpoint、再次校验 fence后提交；crash 后 index 与 token 要么同时存在，要么同时不存在。未完成的 current plan 写 version-5 ordinal，完成时写 coarse `finalizing:build_query_indexes`。任何 retained 非终态 coarse state 都必须在后续工作或 Ready 前重新校验 current plan。每事务最多修复一个缺失 required descriptor，并写 `finalizing:query_index_repair:v5:N:resume:P`；v2 至 v4 的修复与引用检索包装令牌仍按原计划验证，v2 保留对序号 1 的严格要求。稳定 `P` code 跨 reopen 保存 exact coarse phase。终态 `completed` 仍只校验既有 shape、允许 required descriptor 缺失且不做机会式改写；自动终态修复必须另建 durable leased migration task。未来若重新解释 ordinal，必须再次提升 plan version并提供显式恢复规则。

终态例外只适用于 catalog 已 active 的历史 `completed` checkpoint。若 inactive staged partition 保留遗留 raw `completed` token，而 public projection 仍为 `finalizing:partitioned_publish` 且 current query plan 不完整，exact begin 只能在当前 task fence 下重新打开它：单个 shard transaction 对完整 raw token 做 CAS，锁定并校验 control authority，证明 catalog route 仍由该 task staged，再把 raw state 恢复为 `finalizing:partitioned_publish`；随后才进入普通的 durable one-index repair。已有 receipt 不能绕过该 eligibility gate。

查询索引计划 v5 保留 23 个位置，其中 22 个必需，序号 1 已停用。Database startup 不创建也不删除 descriptor，只严格校验已经存在的同名索引。Fresh `Restart` 清理目标 scope 后统一采用保守策略，不再根据 path count 推断 single/multi-batch，也不受后续 byte/row 分批影响：仅当共享的 `code_repository_chunks` owner 全局为空时预建 ordinal 13/14，即 `(source_scope, path)` 与 `(source_scope, symbol_snapshot_id)`；这样 content-bearing chunk row 不会在 finalization 再承受整表 CREATE INDEX 扫描。其他 populated-heavy required index 仍全部延后，chunks owner 已有任意 row 时两个索引都不提前创建。Resume session 不预建任何索引。Snapshot/import publication 只能在 fact mutation 前预建 required empty-owner index，随后要求所有 required slot 完整；populated owner 缺 required index 时 fail closed，旧 active scope 保持不变。Retired slot 缺失即视为完整，但同名索引若存在仍必须是 exact legacy shape。

Reference-search finalization 使用 staged-only grouped v2 协议 `finalizing:rebuild_reference_search:v2:{cleanup|discover|build}:N`。Cleanup 通过 `(source_scope, document_kind, record_id)` 对 metadata owner 做 keyset，并删除对应 group、FTS 与 metadata；discovery 按 `reference_id` 或经校验的连续行号区间读取基础事实，按精确的 `(name, kind, path, coalesce(target_hint, ''))` 分组并持久化归属，保存 `MIN(reference_id)` 与 occurrence count；build 按 group ID 做 keyset，并对规范化 reference 字段调用 canonical search-document encoder，不执行一次性全 scope `DISTINCT`。每页同时预留 progress CAS 与 checkpoint CAS，因此按每条输入保守计三个 owner mutation 时，最多接纳 `min((max_rows_per_batch - 2) / 3, 32768)` 个输入行。Byte limit 是整个 writer quantum 的 `min(max_bytes_per_batch, 16 MiB)`，包括 owner、progress、checkpoint 与 EOF manifest 的完整记录保守上界。单条 lazy 主键 scan 只暴露整数 lookup key、cursor 长度与 owner byte 上界；Rust 遇到第一个超预算候选即停止，并只在准入后获取 cursor 文本。Build sizing 用各字段长度代数计算，不预先拼接任意大的 search document。EOF 由每个受界页维护的冻结计数证明，然后原子发布 v2 manifest 并删除 progress。每页校验 live lease/fence、未发布 route、exact query-index plan、checkpoint token 与 partitioned `staged_task_id`；query-index repair wrapper 保留 inner protocol version 与精确 page。保留的 v1 cleanup/build row 只用于 leased recovery：同一事务校验 v1 token 与冻结 checkpoint count，从 durable resource budget 重新派生更严格的 v2 row/byte limit，并从 v2 cleanup page zero 重启。Publication 与 fresh serving 都要求 current manifest；畸形或已越过 v1 progress 的旧 scope fail closed，由新的 fact-versioned full task 替换。

对 fenced、尚未发布的 full-replacement scope，普通 reference resolution 使用 `finalizing:resolve_references:v1:resolve:{completed_page_ordinal}:{completed_reference_count}:{cursor_digest}`。Progress row 持久化 exact cursor 与 limits；每次 reopen 都要求 token 的 page/count/digest、checkpoint 冻结的 `committed_reference_count`、progress count 与 cursor identity 完全一致。Page zero 不得有 cursor；续页用索引点查证明 cursor row；completed count 不得超过 `page * page_document_limit`；zero-count 初始化证明 fact 表确实为空；EOF 无需 prefix count scan，而是同时证明 frozen total 与 exact 最大 reference ID。每页先为 progress/checkpoint 两次 CAS mutation 留位，最多扫描 `min(max_rows_per_batch - 2, 32768)` 个 reference 位置。Lazy keyset scan 先读取 row identity 与长度，仅对非 call reference 获取受界 path/name；每页 name 与 `(name,path)` cache 对 owner 只做至多两条索引 length probe，ambiguous symbol ID 不进入缓存。Call reference 仍计入 durable cursor 与 frozen total，但本阶段不获取其 payload、也不更新它；stale binding 校验与 callable resolution 全部由专属 call-target phase 负责。每页只读取最后一个已接纳的持久游标。非调用引用的归属判断只做一次。把引用行号、可选的目标符号行号和歧义标记编码为有界 JSON，由一条静态 UPDATE 按行号写回。首条页与续页分别核对作用域、主键区间、引用类型和目标归属，并要求受影响行数与准入数一致。只有调用的页面不发出 UPDATE。物理行号只在当前写事务内有效，持久进度仍使用 reference ID。Byte admission 在 mutation 前计入完整 owner mutation、progress 与 checkpoint 记录的保守上界。Direct token 与 nested query-index-repair token 在完整进程重开后都会跳过 blob fetch/parser restart。Queryable/unfenced 与 direct-incremental scope 继续采用既有受界 coarse admission，不能进入 staged protocol；coarse normalization 遵循同一 call-target ownership 边界。合并后的 checked finalization bound 仍保守保持 `CODE_INDEX_FINALIZATION_MAX_STEPS + 4 * committed_reference_count + 6`；row、byte、timeout、lease、FTS 与 freshness budget 均不放宽。

Reference-search 初始化只做常量工作：冻结 checkpoint reference count 并创建空 progress row，不扫描 facts 或 FTS。Transactional search persistence 在每次受界 INSERT 后推导新增 FTS interval，不再对虚表执行 `max(rowid)` 扫描，并使用 non-replacing metadata insert，因此每个已提交 group document 都有一个 exact owner，否则整页回滚。Database open 绝不扫描 runtime facts 来 backfill group。Exact schema validation 要求 group primary/unique key、binary text identity、path index、manifest/progress `NOT NULL` 与 `CHECK` constraint，以及 owner capability marker；空的畸形 owner 会在事务内重建，非空不兼容 owner fail closed。Metadata 是枚举权威；durable staged writer、受界 direct copy 与显式 recovery import 从 indexed owner 枚举，绝不通过 FTS 的 `UNINDEXED` scope/kind 列反向 COUNT。没有 metadata 的 raw FTS row 不复制、不服务，并留给受界 `search_orphans` GC；metadata row 缺少 exact FTS peer 时 fail closed。Direct full snapshot 只接纳既无 scope、也无 checkpoint reservation 的 target；它先按全部 fact 与 search 双写做 row-count 拒绝，再用不分配整包的 bounded serializer 在 byte budget 处短路。Direct incremental snapshot 会先证明 base fresh、非 retiring、属于当前 fact version 且没有 GC job。任何 mutation 前，它只通过 `source_scope` 前导索引枚举 base facts/group owner，通过 metadata rowid exact ownership 枚举 FTS，并把 clone、最坏 path replacement、新 facts、search owner 与 publication bookkeeping 一起计入同一个 row/byte quantum。只有通过 admission 的 snapshot 才能原子 clone exact owned rows 并替换 changed paths。超预算增量会在 target 零写入时返回类型化 `DurableStagingRequired`；既有 target 与 workspace projection 也必须进入 checkpointed pipeline。Serving 先用 manifest 对整个 fresh scope 做 gate，再对受界 group candidate 集合执行 MATCH，并按 capped water-filling quota 展开 occurrence。代表 occurrence 必须保留，其余成员按 reference ID 确定性排序；固定 SQLite VM-step guard 返回可观察的 `CapacityExceeded`，而不是对 hot 或 residual-heavy group 静默截断，并且 connection 复用前始终清除 handler。

增量 base selection 是 fail-closed storage boundary。Queue admission 会在解析前证明 clean base，single-SQLite writer 又会在 publication transaction 内复验 freshness、retirement、GC、filters、fact version、index shape 与 projection ownership。带 fence 的 clean incremental 始终使用 durable clone 协议。没有 auto-workspace projection 的 worktree overlay 仅在完整 clone/delete/insert surface 装得进 authoritative budget 时先走 direct transaction；一旦超限，同一 task 与 fence 会建立 content-addressed overlay、按有界 page 克隆 immutable clean base，再把完全相同的 dirty delta 按确定性的 file-owned batch 写入。该路径保留 synthetic worktree identity，绝不把请求转换成语义不同的 clean full index。在持久、受界的 workspace manifest 能跨 clone/finalization recovery 前，带 auto-workspace projection 的 worktree request 仍是显式 fail-closed boundary。Application 只会为带 lease、且 built target 与 task fence 完全一致的 clean `Incremental` 请求捕获 `DurableStagingRequired`，随后以同一 task、fence、target scope 与 resource budget 转入 durable full pipeline。已有 clone 或 batch checkpoint 会立即 resume。Worktree base 缺失或不兼容、unfenced authority conflict 与 target mismatch 都 fail closed。Partitioned control-to-shard 同步只复制 canonical repository row 与当前 alias，不在无 budget 时导入 scope fact；shard 缺少 base 时会在 fact publication 前返回同一 typed staging signal。

每次 buffered search-document flush 都以 pending-document count 为权威值。对于本批待写入的 N 行，写入前用一次带索引的 `EXISTS` 查询检查是否已有 `rowid > INT64_MAX - N`。存在时拒绝整批，避免批内中途达到上限，导致后续行使用随机编号。刚好剩余 N 个连续编号时允许写入。调用文档、引用分组和增量克隆也按各自实际待写入的行数检查。受界 INSERT 后，以 `last_insert_rowid - pending_count` 推导 exclusive interval start，并要求 FTS affected-row count、interval count 与 metadata affected-row count 都等于 pending count。Flush 前已经存在的高位或同事务 raw FTS row 位于新推导 interval 之外，保持 unowned，不会被扫描或误认领。

## 5. 增量更新

增量算法先缩小工作集：

1. 使用 Git diff/status 和 blob hash 找 changed files。
2. 加入 deleted/renamed/moved files。
3. 用反向依赖和 import/call/reference edge 扩散 affected files。
4. 只刷新受影响的 code facts、chunks 和 index families。

手动 `repo update` 与常驻 commit reconciliation 都会先把所选 base/head ref 解析为不可变 commit，再把 `Incremental` request 提交到 durable code-index task queue。手动省略 base 时选择最近发布的 clean snapshot，包括 worktree-overlay identity 内的 clean commit；省略 head 时选择 `HEAD`。仓库没有该 base 时必须先完成 full index。Git diff 在应用注册 path filter 前按整个 commit pair 计算，最多接受 512 个 changed path；超过上限明确要求 full index，不能借此把 queue、parse set 或 write transaction 变成无界。

提交间的 NUL 分隔差异使用 `--raw --no-abbrev --find-renames -z` 同时读取变更状态与两端模式。每次最多 512 个路径，重命名和复制各计两个路径。保留 8 MiB 标准输出、64 KiB 错误输出和 30 秒时限。只有普通修改 `M` 且两侧都是普通文件、对象标识完整、路径没有替换字符时，历史复用检查和增量索引才使用这条证据免去两次按路径查询。新增、删除、重命名、类型变化、子模块和无法确认的记录沿用原有展开及限额校验。

Git 工作线程通过容量为 1 的通道接收标准输出读取结果或完成通知。等待受命令的绝对截止时间限制。读取完成后立即检查退出状态，若子进程仍在运行，从 250 微秒开始将检查间隔逐次翻倍，最多为原有的 10 毫秒（受限输出）或 25 毫秒（批量对象读取）。标准输出关闭后仍检查退出码，超时仍终止并回收子进程。

增量构建仅并行解析已在授权范围内、已校验内容且哈希发生变化的普通修改。工作线程借用同一预取批次中的字节，沿用完整构建的文件数、字节数和可用并行度约束。按原始差异顺序合并成功结果，再统一计算符号身份和引用目标。工作线程不读 Git 或写库。未预取的记录仍逐个核验。

常驻 FileWatcher 把 `.git/HEAD`、ref、packed-ref 和 HEAD log event 作为低延迟 hint。启动时及受界 periodic interval（默认 5000 ms）会独立解析 checked-out HEAD/tree，因此 linked worktree 与漏报/合并 event 仍可恢复。HEAD 推进后，将最近发布 clean base 与新 head 固定进 durable task。每个 repository、checked-out ref 与 filter set 使用稳定 fingerprint，在任务槽未完成时合并重复 hint；queue admission 每仓库限制 32 个、全局限制 256 个未完成 task。Attempt-scoped lease 与单调递增的 publication generation 共同构成 single-writer authority；snapshot、batch、workspace 与 software-projection transaction 都在 commit 前校验 live generation，因此 commit event 或 lease 过期后的游离 attempt 不能绕过有界 retry/backoff、recovery 或 dead-letter。full rebuild 保留 batch checkpoint；clean incremental request 会在任何 direct fact write 之前，以同一 task 与 fence 转入该 checkpointed full pipeline。

产品 source boundary 与 self-iteration file-count observer 的只读 Git subprocess 必须设置 `GIT_OPTIONAL_LOCKS=0`，避免 ref、status、diff、tree 与 blob 检查触发可选 index refresh 及伴随的 `.git/index.lock`。该环境变量不会把写命令变成只读，也不能替代 durable task lease、publication fence 或 fixture writer coordination；任何有意修改 ref、index 或 worktree 的流程都必须拥有独立、显式的 mutation boundary。

Import 依赖扩散必须优先使用已索引代码地图和版本化 import edge。若 import 指向的外部依赖或跨仓库目标没有代码地图，索引器只记录 unresolved target hint、resolution reason 和受影响的本仓库事实，不为了补齐该依赖而触发未授权全仓扫描；这个 coverage gap 不是 parser、file、scope 或 response 降级。查询层可在同一 scope 内用该 hint 触发受限内部 source fallback。

本地配置关系只在同一 indexed source scope 内解析。Finalize 可以在该 scope 的全部文件写入后解析确定性的本地文件引用、模板 include 和构建目标引用。有歧义的本地匹配以及外部 image、package、remote label 或 template 继续保留为 unresolved 或 ambiguous metadata，而不是 parser degraded state。

Feature flag 抽取属于索引阶段。运行时配置读取、布尔配置声明和 guarded-code 关系必须随文件 scope 写入版本化事实；查询层只能读这些事实和对应 FTS 文档。TOML、YAML、JSON、INI、Java properties 等配置格式中的布尔声明复用 configuration 抽取器产出的结构化 config-key fact，而不是维护第二套 feature-flag 来源。更新抽取规则、配置文件或 guarded 分支后，必须通过 full 或 incremental index 刷新相关 scope。

配置事实的相邻注释按当前文件的行首定位。索引第一次需要时记录 CR、LF 和 CRLF 的换行位置，行内偏移二分查找前一个换行，落在 CRLF 中间的偏移仍按已读前缀处理。提取器只缓存最近两行的 `domain` 和 `hot_reload`，包括两者均缺失的结果，方便在 Java 字段声明行与变量行之间交替查询。每条记录仍保有自己的范围、绑定和默认值。检测块注释时只在既有的 8,192 字节范围内查找起始符，保留 32 行限制。缓存随本次文件提取结束而释放，不进入快照或检查点。

应用层用单调时钟统计[本次索引各阶段耗时](../02-capabilities/08-code-repository-basics.md)。`summary.progress.phase_timings_ms` 仅保存在有测量值的响应中，不写入租约、检查点、回执或作用域标识。收尾阶段只累计固定数量的时长，按实际推进前后的检查点归类。版本化引用分页累加后再转成毫秒。只有从 `finalizing:rebuild_reference_search` 成功推进到 `finalizing:rebuild_calls` 的存储调用才计入调用边耗时。恢复时不累加前一次尝试的数据。

索引完成响应只需软件图谱状态。带租约的任务仍完整生成实体、语句、诊断与检索数据。发布提交后，SQLite 只回读当前作用域的状态记录，再核对仓库状态并保留软件投影报告的错误。显式请求完整投影的接口仍能读取发布的明细。

只有新 scope 及其 software projection 完成后才运行有界 retention。protected set 是 active scope 与最近两个成功发布时间窗口的并集（窗口通常已包含 active）、最近一次成功增量的 predecessor、active worktree overlay 的 clean base，再加所有未完成 task 的 target/base 和 repository-set pin。清理先原子地把一个旧 scope 标为 `retiring`，使它退出 read/base resolution，并持久化可恢复 job。之后每个 maintenance transaction 最多推进一个 scope-GC phase，该 phase 在受影响的应用表之间合计最多删除 512 个物理行，包括 facts、code FTS/search document、software projection、checkpoint、workspace state 或 scope metadata。同一 pass 另行最多删除 512 条 succeeded task audit、512 条 failure-class task audit 和 512 条 commit alias，使主清理合计最多 2,048 个物理行，另加最多一个终态 GC-job bookkeeping 行。同 tree commit 复用内容图，并使用每仓 256 条的 commit alias 窗口。在分区 SQLite 中，已经激活的 shard 仍把原始 checkpoint 保持为 `finalizing:partitioned_publish`，由 catalog 支持的对外 checkpoint 投影报告 `completed`。即使 catalog scope 已 active，raw query-index repair token 仍是 pending，绝不能投影为 `completed`；只有 repair 恢复 exact raw partitioned-publication state 后，catalog activation 或 completed-state materialization 才能继续。同 tree adoption 可以更新本地 `completed` checkpoint 或该原始分区状态中的 commit metadata，但必须保留原始状态，使 control catalog 与 publication receipt 继续作为跨数据库 authority。完成态 task history 限制为每仓库 128 条 successful 与 64 条 failed/dead-letter/cancelled，同时为每个 retained scope 保存最新 success。状态报告 pending/job phase/deleted rows/error，常驻 maintenance worker 在失败后续跑。被淘汰 commit 必须 full reindex。这里不是 generic Knowledge Graph 或独立 semantic/vector generation 的原子发布声明。

Search retention 先按每页最多 256 个 metadata owner 删除成对 FTS/metadata row，使物理删除总数不超过 512；随后进入 `search_orphans`，按 FTS 内建 rowid 递增对全局表做每页最多 512 行的 keyset 扫描，而不是用 `UNINDEXED` scope 列做全表过滤。页内只删除已经 `retiring` 的目标 scope 中没有 exact metadata owner 的剩余 FTS row；exact owner 必须同时匹配 rowid、scope、kind、record 与 path。若目标 row 仍有任意 metadata owner，该页保留两侧并在推进前 fail closed，不能制造 metadata-to-FTS orphan。即使交错页没有目标行，nullable `search_rowid_cursor` 也必须在同一事务推进；rollback 或 reopen 会重放同一页，EOF 切换到下一 phase 时则原子清空 cursor。

每个显式或隐式解析 scope 的 code read，必须从初始 scope/`retiring` resolution 到后续所有相依 SELECT 全程使用同一个 SQLite deferred read snapshot。该承诺包括 code fact/search read、repository status/list/scope-status/latest-scope-status 以及 repository-set status/cross-edge read，但不泛化到无关的单 SELECT reporting。并发分阶段清理只能让该请求看到完整旧快照，或让后续请求明确收到 retiring 错误，不能返回混合的部分 scope state。

## 6. 高性能边界

使用逻辑键时，分组引用检索的清理、发现和构建各自区分首页和续页的静态 SQL。首页省略游标条件，续页使用索引范围 `id > cursor`。长度扫描遇到超预算记录就停止，只读取最后一个获准持久化的游标。发现阶段先按引用身份聚合，再为每组查询一次文件语言。首页直接插入，续页遇到已有组时只增加出现次数。引用 ID 单调推进，所以最早的组 ID 保持不变，且必须小于或等于上一页游标。每组只返回是否新增的标记，分别为首页的 `1` 和续页的 `group_id > previous_reference_cursor`。标记和返回行数共同确定新增组数与本页总组数。任何归属冲突或计数不一致都会回滚该页。

如果没有待清理的归属记录，且冻结的引用数和文档页上限都达到 32,768，工作进程可以用空出的清理页分批校验引用行号是否连续。每页都为标记和两项检查点更新预留预算。v2 清理进度记录上次校验的行号和归属摘要。进入发现阶段时，两个清理游标列分别保存下界和带 `rowid-v1:` 前缀的上界。续页先核对前一条引用的 ID 和行号，再逐条校验获准读取的位置。每页按路径和分组身份聚合，每组查一次文件语言。只有此前页面中身份相同的归属才能合并，合并时取较小的 ID 并累加次数。写入前校验行号余量，写入后用返回行号与原最大行号比较，统计新增组数。修改最小 ID 不改变已有组的行号。

连续的引用可能合并为同一组，也可能在两页之间穿插其他作用域的写入。引用全部处理完后，只有使用行号发现且最终组数达到 32,768 时，工作进程才尝试独立校验分组区间。按 `(source_scope, group_id)` 分页检查行号，每页最多 32,765 个键，另留一行预读和两个锚点。校验只使用发现阶段剩余的页序号。开始前检查剩余步数、检查点、发现游标和 256 字节的标记空间。中间页把校验位置、累计行数、上下界和归属摘要存入暂时闲置的 `build_cursor_group_id`，以原检查点和游标为条件提交。分组和引用计数保持不变。

只有全部组恰好占满一个区间时，构建阶段的 `cleanup_cursor_rowid` 才记录起点。`build_total_count` 固定区间长度，`build_cursor_group_id` 恢复记录每页最后一个组的确切 ID。续页和结束前都要复核上一条记录的行号、作用域和 ID。每页同时限制行数、字节和行号上下界，区间内缺行会中止事务。分组稀疏、键过长、预算不足、执行过实际清理或已有逻辑游标时，仍按组 ID 分页。两种顺序都保留最小引用 ID、出现次数、规范正文、元数据归属和清单校验。最终处理的步数上限保持不变。

解析具名导入时，按作用域和名称查询符号索引，逐行核对源码根目录和目标路径。只保留第一个匹配，出现第二个即判为歧义。调用目标解析只对需要推断的记录加载候选索引，已具备目标提示且置信等级为 `exact` 或 `extracted` 的记录保持原值。每次最多读 1,024 条输入，释放读游标后才更新引用。

带持久化增量回执的任务，只有已提交引用数达到一次批处理的行数预算且至少为 32,768 条时，SQLite 写入工作进程才在引用检索清单提交后、调用关系重建前尝试一次 `PRAGMA main.wal_checkpoint(PASSIVE)`。这样调用重建有机会复用日志空间。修复缺失的查询索引后，即使恢复到相同阶段，也不会再次触发这次回写。该操作只针对当前数据分库，保持附加的发布权限库和自动检查点阈值不变。[被动检查点](https://www.sqlite.org/c3ref/wal_checkpoint_v2.html)遇到活跃读者可能只回写部分内容，日志峰值仍可能升高。未完成或被拒绝时记录调试信息，保留已提交进度，下一步按原协议校验租约并重建调用边。任务结束后的维护和诊断照常执行。

构建调用边时，在同一事务中用数量和最小、最大行号证明作用域的输入连续。连续时按行号读取，否则在作用域内按引用或调用主键翻页。每页最多 32,768 行，并受批次行数约束。调用方仅按实际调用路径读取符号，缓存最多 512 个路径、8,192 个符号及 4 MiB 的路径和符号数据，各项上限同时受会话配置约束。大文件按起始字节排序，以第一个未接纳符号的起点作为窗口的排他上界。若一个位置自身的嵌套候选已超预算，按同一字节包含和排序规则精确查找一个归属。被调用方按作用域和符号 ID 左连接，缺失目标仍保留原边和提示。

调用 ID 复用长度前缀哈希的仓库和作用域部分。调用检索使用 `INSERT … SELECT` 和共享的 Rust 文本编码器，单条语句最多写入 `min(8192, max_rows_per_batch / 2)` 个文档，并为每个文档保留一行归属元数据。写前检查最大行号，写后核对连续区间、文档数与归属数。以上窗口属于原有调用阶段的同一写事务，持久检查点、租约、发布校验和失败回滚边界保持不变。

软件主题阶段在同一事务内按路径和起始行分别遍历 Markdown 标题和已授权的知识地图条目。每个只读符号游标只走一遍，每次构造并验证一个主题。两个游标共用一条写入独立主题表的预编译语句。保留根文档对分片的路径、主题名称和身份校验。计数取去重后的持久化结果，校验失败随阶段检查点一起回滚。

Grouped build page 通过既有 row/byte 上限后，使用一条有序 `INSERT ... SELECT` 把全部已接纳 group 直接投影到 FTS owner，不再在 Rust 中为每个 group 物化六个字符串并反复执行 `VALUES` statement。该投影保持规范 reference content 的 field 顺序和空字段规则；写入前检查整页所需的连续 rowid 空间，再由 `last_insert_rowid` 推导新增连续 interval，精确校验该 interval，并用一条带 scope 约束的 `INSERT ... SELECT` 建立 metadata owner。FTS、metadata、page progress、checkpoint CAS 与 fence validation 继续位于同一事务。Named performance gate 要求 1,025-group page 恰好执行一条主 FTS insert 与一条 metadata insert，另有 regression 覆盖空字段和 maximum-rowid 拒绝。这些是 statement amplification 与原子性保证，不构成真实仓库 wall-time 证据。

12 列 `code_repository_chunks` 基础事实采用受界 multi-values statement，每条最多包含按输入顺序排列的 1,024 行、12,288 个 bind，低于 bundled SQLite 的 32,766-variable 上限。Runtime SQLite variable limit 会进一步收窄分组，并在低于 inclusive 12-variable 单行边界时 fail closed。固定满组 SQL 只初始化一次并使用 connection statement cache；每次调用最多另行 prepare 一个更小的 tail shape。基础分组完成后，chunk search document 仍按原始顺序传给 `SearchDocumentInserter`。基础事实、FTS ownership、checkpoint advancement、staging publication 与 fence validation 保持在同一个 caller-owned transaction 中，因此 tail failure 会回滚此前的完整分组，并让 durable staged manifest 保持可 replay。

代码索引采用 Sourcegraph/Zoekt、GitHub Code Search、ripgrep 和 Tree-sitter 类系统的共同原则：先用路径、语言、trigram、symbol name 和 blob hash 缩小候选，再做 AST capture、edge resolution 和语义/向量刷新。AST chunk 应沿函数、类型、模块、doc comment 和 import block 边界切分；fallback text chunk 只在结构解析不可用时接管。

过长符号的检索分块只标记实际保留的 UTF-8 前缀，符号事实继续保存完整范围。前缀后半段有换行时优先截到完整行。非密集文件先为顶层语句保留原有空隙窗口，再用剩余额度补充被截断的内容。所有补充窗口共用每文件 64 个、每窗口 8,000 字节和 200 行的上限。密集文件复用已有源码窗口。调用方摘录优先取包含该位置的符号分块，缺失时只查同一作用域、路径和文件内覆盖该字节与行的源码窗口。已有索引不自动改写，重新索引受影响文件后可获得补充窗口。新增文档可能改变 BM25 分值。

全量 cold index、语义 embedding、跨 batch edge finalization、large file skip/hash 和 parser-heavy work 都属于 master 监督的后台 worker 或 maintenance 边界，不能阻塞查询热路径。Code-index worker 必须通过 application service claim durable task，持有 attempt-scoped lease，并执行有界 parse/write batch；接口层和查询路径不能直接调用 tree-sitter full indexing。增量索引必须记录 changed file count、affected file count、parse throughput、write batch count、candidate window 和 stale lag，便于区分真正增量和隐藏全仓扫描。

Tree-sitter parse 与 tag-query extraction 使用确定性的 progress-callback 工作预算，不使用 wall-clock deadline。每次 callback 消耗一个 work quantum；每个阶段获得 4,096 个基础 quantum，并按每 24 个源码字节增加一个，最多 32,768 个。Tree-sitter 0.26.9 每完成一组 100 个内部 operation 检查一次 callback；合法的 28,701-byte、2,048 层 JavaScript 回归分别消耗 430 次 parser callback 与 450 次 query callback，基础预算仍保留一个数量级的余量；24-byte 扩展率约在旧预算达到上限的 688 KiB 区间触及硬上限。零预算在第一次 callback 检查时取消。该约束既能硬性限制异常 grammar 或高成本错误恢复，又不会把 worker 被调度器抢占的等待时间误算为 parser 工作。预算耗尽时，file diagnostic 记录阶段和 callback-work 上限，syntax parse 标记为 failed，并保留原有 text-chunk fallback。

已编译 tag query 是进程级不可变 parser artifact。Parser 按静态 language id、language factory identity 与 query identity 最多缓存 64 个 query，编译失败不会写入缓存。Cache miss 在全局 cache lock 外完成编译，之后重新持锁并 double-check，再执行受界写入；grammar 或 query 构造 panic 因而只影响当前文件，不会 poison 其他语言。若 guard 曾被 poison，也只在不运行 grammar callback 或 query 编译的 lookup 与受界 insert 临界区内恢复。每个文件仍独立创建 `QueryCursor`、callback budget、capture collection 与 diagnostic context，因此缓存复用不会共享可变遍历状态，也不会削弱 cancellation。显式上限高于当前静态 grammar 注册面，同时防止测试注入或未来注册错误让 parser 内存无界增长。

可变 Tree-sitter `Parser` 实例只允许在当前 OS parser worker thread 内复用，按静态 language id 与 language factory identity 隔离，每线程最多缓存 64 个实例；达到上限后的新 identity 使用单次临时实例，不扩大缓存。每次 parse 前必须调用 `Parser::reset`，包括新实例、成功后的复用以及 callback 取消或错误后的复用，防止 Tree-sitter 从前一文档的暂停状态继续。实例在一次 parse 期间独占借用，不跨线程共享，也不改变 per-file work quantum、parse status、facts、batch/checkpoint 或路径顺序。该复用用于减少同一 worker 连续处理多文件时反复 `Parser::new`/`set_language` 的固定开销；端到端 wall time 仍必须由 release-binary performance evaluation 实测，不能由直属单测推断。

全量索引批次必须同时受文件数、字节数和写入 row 数约束；为了提升大仓库 cold index 吞吐，可以扩大有界批次、并行 parser worker、减少空 scope 上的冗余 SQLite 探测、复用 prepared statement、使用可索引 FTS metadata 清理或增加分阶段 finalization checkpoint，但不得跳过 FTS/search-document 写入、edge finalization、checkpoint、freshness 校验或 degraded/status 上报。任何注册后索引性能优化都必须在 self-iteration `fast` 或 `--categories performance` 中留下可回归的 `index_ms`、`register_index_ms` 和 finalization 后 ref 可查询性的预算或 guardrail。

Batch-persistence owner 对 16 列 `code_repository_references` 基础事实采用受界 multi-values 写入：每条 statement 最多包含按输入顺序排列的 1,024 行、16,384 个 bind parameter，低于 bundled SQLite 的 32,766-variable 上限；若 connection 暴露更低的变量上限，实际行分组还会继续收窄，小于单行 bind 数时直接拒绝。SQLite 的最大 host-parameter 编号是 inclusive。参数通过 `ToSql` 借用既有 record field，不再逐 reference clone 字符串。固定满组 SQL 只初始化一次并使用 connection statement cache，单个 tail shape 另行 prepare。所有分组仍位于 durable staging 之后、checkpoint、staging-state 与 fence 校验提交之前的既有 fact transaction 内；任一分组失败都会把 file facts、此前全部 reference 分组和 intermediate search documents 一起回滚，而已经持久化的 `staged` manifest 继续可 replay。Active scope 的 `SearchDocumentInserter` 仍按原始 reference 顺序接收输入。该批处理不改变任何其他 fact owner，也不改变 reference-search finalizer。

符号写入使用 19 列 `code_repository_symbols`，包括角色 JSON、类型归属 JSON 与归属标识。每条语句最多按输入顺序写入 1,024 行，占用 19,456 个绑定参数。运行时变量上限继续约束批次，低于 19 个参数时报错。完整批次复用预编译语句，尾批单独准备。符号事实、检索文档和归属元数据在同一写事务内提交或回滚。符号和路由检索保留原始 UTF-8 字段。标识符扩展把每个 ASCII 词元转成小写一次，让下划线和驼峰分词共享这段文本，排序去重后再追加。

`SearchDocumentInserter` 对六列 FTS projection 使用同样的受界 statement 复用策略。完整 flush 由 runtime SQLite variable limit 钳制，最多包含按输入顺序排列的 1,024 个 document 和 6,144 个 bind；默认 full-shape SQL text 在进程内只初始化一次并通过 connection cache prepare，较低 runtime full shape 也进入 connection cache。较小的最终 tail 每次 flush 只 prepare 一次，且不会进入按 row count 扩张的 cache；可用 variable 少于六个时在任何写入前拒绝。固定的 rowid 上界范围检查、rowid interval count 与 metadata `INSERT ... SELECT` statement 也使用 connection cache。构造器不执行 FTS aggregate。每次 flush 在 INSERT 前检查是否能连续分配整批行号，再以 `last_insert_rowid - pending_count` 推导 exclusive interval start；FTS affected rows、interval rows 与 metadata affected rows 都必须等于 pending count。高位 unowned orphan 以及此前的同事务 raw write 都位于该 interval 之外。任何 owner conflict 或 interval mismatch 仍在 caller transaction 内报错，rollback 会同时移除先前的完整 flush 与 tail。Fast performance gate 以高位 orphan 跨越 1,024-document 边界，要求恰好两次主 FTS insert、两次与批次大小对应的上界范围检查、零 `max(rowid)` statement，并验证 FTS virtual-table 的 rowid 下界约束计划。这些 guard 只固定 statement amplification 与恢复语义；wall-time 仍以 release-binary performance evaluation 为准。

一次 source fetch/parse 全部成功后，plan 的 fetch cursor 只对完整受界 group 前进一次。若 write-row 上限使本批只能接纳该 group 的一部分，剩余逐文件 parsed build 留在有序 FIFO 中，由后续批次直接消费，不再读取 blob 或重新解析。FIFO 最多保留一个 fetch group，并继续受配置的 file/byte 上限约束；单个文件仍不可拆分，和原语义一样可以使一个批次超过 row 上限。Group 尚未完成读取、校验和解析时发生错误不会推进 cursor。Crash recovery 可以从 durable checkpoint 重放尚未提交的工作，但一次成功的内存 plan attempt 对每个 selected path 只读、只解析一次。

durable partial-index retry 可以让新准备的 plan 把 parser cursor 恢复到已提交文件前缀，并从 `batch_count + 1` 继续。worker 使用 claimed task 持久化的 resource budget，receipt shortcut 的响应 metadata 也报告该值；只有没有 task 的直接调用才使用默认值。恢复采用 fail-closed 校验：repository、source scope、resolved commit、tree、filters、total path count、resource budget、可恢复 state、parsed/committed 计数相等、计数边界、batch count 与精确 last path 必须全部匹配确定性 plan；finalizing 或 completed checkpoint 还必须覆盖完整路径前缀，内存 parsed overflow 必须为空。只读校验会捕获完整 checkpoint 或其不存在状态，`begin` 在写事务内、任何 repository/checkpoint 修改前比较该 expected token。missing-to-present、token changed race 与普通损坏都属于内部一致性故障，不映射成用户 `InvalidArgument`；已 claim task 会立即进入持久 `checkpoint_invariant` dead-letter。恢复必须显式分类已校验 token：resolved commit 相同走 `Resume`；只有 checkpoint 已是 `completed`，且 repository、内容寻址 scope、tree、filters、path count 与 resource budget 均一致而 resolved commit 不同，才允许走 `ContentEquivalentRestart`。后者绝不复用旧 completed cursor：storage 先按完整 completed token 做 CAS，再替换为绑定新 commit 的 `indexing` checkpoint，其 file/fact/batch 计数必须全为零且 last path 必须为空；application 在开始解析前还要校验该返回值。indexing/finalizing 状态的 commit mismatch，以及任何其他 identity、budget、progress 或 token mismatch，仍属于 invariant，并沿用立即 dead-letter 路径。Batch 发布只接受精确 next index，并在 staging 前拒绝跳号；checkpoint 已覆盖的 index 只执行 fence 校验并安全 no-op，因此 conflicting duplicate 内容不能修改其 manifest、facts、计数或 last path。checkpoint 一旦离开 `indexing`，任何尚未覆盖的新 batch 都必须在 staging 之前被拒绝，其中包括已经存在 durable reference-search page 或 query-index repair cursor 的阶段。Checkpoint 前进必须在 `indexing` 状态对精确 prior batch count 做 CAS，manifest 发布也必须对恰好一条 `staged` row 做 CAS；转换失败会回滚全部 fact 与 FTS 变更，同时保留既有已提交 progress。该机制只避免 retry 时重新解析已经提交的前缀，不会加速首次 cold-index attempt，也不会跳过任何索引阶段。

所有带 fence 的 clean incremental snapshot，以及 direct admission 超限且不带 workspace projection 的 worktree overlay，都使用同一 durable clone 协议。首次写 target 前，task 冻结 repository/base/target/tree/filter identity、affected-path 集合、row/byte limits、精确 grouped-reference totals，以及 base checkpoint 中非零的 `committed_fact_row_count`。缺少 checkpoint 或 legacy proof 为零时，系统在 target progress 零写入的前提下返回类型化 full-staging fallback；worktree task 不得把该 fallback 重新解释成 clean snapshot。该 proof 是实际累计 batch fact count；部分升级的 legacy session 会一直保持零；Maven dependency refresh 通过精确 delete/insert delta 调整它，并导出基础步数上限 `B = 5F + table_count + 4`。路径登记最多再用 `A` 步，`A` 为受影响路径数。若 `F >= 32768` 且当前行数预算至少为 32,772，还需为四项可能的区间校验预留 `floor(B / 32765) + 4` 步。步数计算检查溢出。当前 row/byte quantum 不得小于 immutable base 已冻结的 quantum。任何 base scan 开始前，affected-path ownership 都按字典序分页登记，并分别受冻结的 file、row 与 byte limits 约束。每个 ownership transaction 都通过 clone progress/checkpoint CAS 持久化 cursor 和数量，因此 lease takeover 会从最后提交的路径继续；单页 file limit 绝不能再充当整个 delta 的上限。后续克隆事务每次推进一页区间校验或一页来源数据，并在 mutation 前后执行同样的 fence 校验。Affected owner 会被跳过，但仍消耗 scan budget 并推进 cursor。Search copy 以 exact metadata owner 枚举，先按长度准入再获取 payload，准入后验证 canonical content，按页将可复用文档写入连续的 FTS 和元数据区间；不得反向扫描未索引的 FTS scope 字段。Dirty delta 按 file ownership 和冻结的 file/byte/row budget 确定性分批，每个 worker step 最多提交一个 replay-safe batch。每批都为四次必要 control mutation 及其保守字节留位：staged-manifest insert、checkpoint update、repository-status update 和 manifest publication；call 会计入所属文件的 batch，并在 finalization 从 call-shaped reference 重建。Terminal control transaction 另行把 affected-owner cascade cleanup、tombstone、fence/checkpoint bookkeeping 与 task-bound 多批收据共同纳入预算，并在交接完整但尚未发布的 target 到 `indexing` 前，把 `last_path` 恢复为整个 scope 的真实最大路径。Delta batch 之间发生 lease takeover 时，会从精确 batch count 续跑，不重放已提交 work。随后复用既有 full finalizer，依次完成 query-index repair、reference/import/call resolution、按 `F' = F - D + I` 更新 proof 的 Maven effective dependency refresh、grouped reference search、call rebuild、publication、workspace 与 software projection；不得跳过任一 phase。响应丢失时从 checkpoint 继续，不重新 clone 或 parse。Partitioned storage 必须在第一个 shard page 前持久化由 task 持有的 staged catalog route，使每个已提交 shard checkpoint 在 crash 后都能重新定位。

增量克隆仍按原表顺序逐页校验来源记录，保留扫描计数、字节预算和检查点。对于引用、调用、引用分组、功能开关（`code_repository_feature_flags`）、代码块和全文元数据，工作进程可按逻辑键顺序先遍历作用域覆盖索引。每页最多校验 32,765 个键，另留一行预读和两次锚点检查。校验预算为 270,320 字节，覆盖整数位置和两个各不超过 4,096 字节的键。只做校验的事务推进页序号与检查点，数据扫描与复制计数保持不变。首尾行号之间的区间长度必须等于互异行号数。全文元数据还要求每条记录的行号与搜索行号相同。出现空洞、键过长、预算不足或已有逻辑游标时，继续使用逻辑键分页。

功能开关摘录和代码块正文按连续行号读取，避免按散列 ID 反复访问大字段。符号仍按逻辑键复制，保留同一位置有多个外层符号时的决胜顺序。

工作进程在当前事务中核对 FTS5 建表语句和[内部正文表](https://www.sqlite.org/fts5.html#the_table_contents_content_table_)的结构。只有两者都与项目定义匹配，且没有同名临时检索表时，才可按主键读取 `main.code_repository_search_content` 的 `id` 和 `c0` 至 `c5`。这条只读路径用于历史文档准入、正文校验、复制与写入后的元数据登记。其他布局继续从虚表读取。全文写入、删除和 `MATCH` 均使用 FTS5。写入前检查行号余量，登记时核对实际插入数、连续区间行数和归属写入数。单作用域页还要验证目标作用域。任一不符都回滚该页。

校验通过后按有界行号区间顺序读取。复制前复核上一条归属的摘要和本页获准读取的区间。无论按行号还是按逻辑键读取，写入时都只在已准入页内按路径、起始字节和引用 ID 排序。即使导入的连续区间中多个文件的引用交错排列，调用方查找仍可复用同一文件的符号。调用 ID 包含作用域，引用分组取决于解析后的目标提示。新任务在最终解析后写入目标调用边、引用分组以及调用、导入和引用检索文档。暂存阶段逐条核验元数据与全文记录的归属。准入后只对引用分组复核规范正文，按所选顺序的首尾引用限定范围，也核验受影响的路径。按行号读取全文记录时，作用域、类型、记录 ID 和路径仍须与元数据完全匹配。扫描计数包括所有来源记录，复制行数只计实际写入。

事实表和全文元数据页按写入后的检查点计费。先计算下一页序号、扫描总数的十进制长度、游标摘要和切换表或阶段的开销。按键顺序读取时只保留当前前缀和可连同新游标一起写入的最长前缀两份统计。源行字节已包含所有游标列，只有剩余空间小于这项上界时才按行号查询实际键长，双字段游标两项都计费。读到表尾时按清空游标后的开销独立判断。写入后仍按实际进度检查行数和字节数，并在同一事务内比较并更新检查点。若没有一行能合法推进，继续返回容量错误。

若旧版本已复制部分分组，接管任务会完成该表的复制。冻结的 `cloned_reference_group_count` 大于零时，复制可复用的引用文档，供最终阶段按元数据清理临时分组。随后仍执行完整的分组发现、检索文档构建和清单校验。临时 `rowid-v1:` 游标在单键事实表使用两个字段，在全文检索阶段使用一个字段，从而把区间校验、连续读取和回退标记与原有逻辑键区分开。检查点摘要覆盖标记。租约接管、增量回执与发布前的新鲜度校验保持不变。

同一轮增量发布的各页共享只读 `CodeIndexPublicationInput`。SQLite 工作线程首次需要摘要时，按原有序列化顺序流式计算 `code-incremental-delta`，以后只读该输入的摘要。单库与分区存储的 `apply_code_index_snapshot_page` 均沿用此输入，已有的按值传参接口保持兼容。进程重启或重新生成变更集时重新计算摘要。每页仍从存储读取和校验任务租约、资源预算、基线与进度，核对持久化摘要，并按原条件提交检查点。即使提交号与树标识相同，变更内容不一致也会拒绝续写。

只有变更集通过逐文件预算校验后，才为同一输入保留按文件路径排序的每批末路径。以流式计数得到原 JSON 字节数，保留原有批次划分、单文件超限错误及延迟写入边的预算规则。每次取批都与任务的文件、字节和行预算逐项比对。确认所有事实都有归属且各记录数组按路径有序时，用二分查找截取前一批末路径之后至本批末路径的记录。路径混排时按相同区间稳定筛选，保持输入顺序。恢复时基于重新校验的输入重建相同边界，并按持久化批次计数继续。

Application 在查询 worktree 恢复 checkpoint 前，按 task id 重新读取已持久化任务，严格校验 owner、attempt、publication generation、filters 和 resource budget，再以已经持久重绑定的内容 identity 替换内存中的 pending scope。恢复因而能在 crash 后跟随 task 持有的 checkpoint，且不弱化 attempt fence。

Writer authority 属于同一 checkpoint protocol。在 `single_sqlite` 中，unfenced snapshot、checkpoint 或 automatic-workspace cleanup transaction 会先对已注册 repository authority row 做一次精确 no-op update，从而在检查 `queued`、`running`、`retrying` task 之前取得同库 writer lock。未完成的 direct checkpoint 会阻止另一个 target 入队，除非已有未完成 task 持有该 checkpoint；同 scope task 可以接管，接管后每个 unfenced batch-staging transaction、fact transaction、finalization quantum 与 workspace-cleanup transaction 都重新检查 authority，并在写入前 fail closed。Terminal task 及其保留的审计 fence row 不会误阻止新的 direct snapshot 或 workspace cleanup。在 `partitioned_sqlite` 中，snapshot、session begin/resume、batch、finalization 与 workspace cleanup 一律要求 durable task publication fence。对应 unfenced 产品入口会在打开 shard 或发布 catalog route 之前返回稳定 `InvalidInput`，因为预读无法消除独立 shard/control WAL 写入之间的竞态。

Partitioned catalog 的 schema compatibility probe 与 migration writer boundary 必须分离。已有 control database 先通过带受界 read busy timeout 的只读连接校验 `storage_repository_shards` 与 `storage_repository_shard_scopes` 的完整 required-column contract；当前 shape 直接返回，不执行 DDL、`ALTER TABLE` 或 `BEGIN IMMEDIATE`。只有 database/table 不存在或 legacy column 缺失时才进入既有 immediate transaction，原子完成建表与迁移。损坏或不可读状态必须 fail closed，不能伪装为空 catalog。新增 catalog migration 时必须同时扩展 required-column contract、迁移逻辑和并发回归测试；该启动优化不改变 publication fence、task lease 或 shard writer authority。

生成源码检测是 metadata 步骤，不是索引跳过规则。检测器同时使用 `.pb.go`、`.pulsar.go`、`.generated.ts`、`.auto.ts`、`.min.js`、`.min.css`、仓库根层 `dist/`/`build/` output、`target/generated/` 等路径形态，以及 `Code generated by`、`auto-generated`、`@generated`、swagger/OpenAPI generator 注释等有界文件头 heuristic。没有路径或文件头生成信号的超大文本文件仍属于普通源码 metadata，并由独立 large-file degraded policy 处理。生成文件仍要写入 file、symbol、edge、chunk、FTS 和 index facts；file row 携带 `is_generated`，summary/report 拆分 handwritten 与 generated symbol 数，representative query seed 忽略 generated symbol，查询可设置 `exclude_generated` 从结构化检索和有界 source fallback 中移除生成文件。

Query-time source fallback 与 Git blob 读取一样必须进入 blocking-worker 边界。产品路径使用内部 fixed-string scanner 搜索临时物化的有界已索引 blob，先应用 path/language/scope 过滤，并在候选路径、候选文件预算或物化字节预算触发时返回 degraded reason，而不是把查询热路径退化成全仓扫描。开发者或 agent 检查源码时，可以使用 `rg` 或 `grep -RIn --exclude-dir=.git --exclude-dir=target ...`，但这些命令必须留在产品运行时索引和查询循环之外。

## 7. 降级策略

本地源路径隔离覆盖 Git worktree 文件、子模块 worktree，以及非 Git 全量/增量索引。范围和 preset 排除应先于不必要的源文件 I/O。选中路径的局部权限、共享锁、不支持操作和无效路径错误生成类型化诊断；目录迭代中途失败时丢弃该目录的整个不完整枚举结果。根目录访问、Git/对象库、索引存储、资源耗尽、取消和不变量错误仍作为任务失败处理。

新快照不继承跳过文件或子树的事实、文本块及搜索文档。稳定的类型化跳过结果参与本地不可变快照身份，本地化错误消息不参与。checkpoint 使用独立的 `processed_path_count`，与已解析/已写入文件数区分，支持仅有诊断的批次；租约、有界队列、重放和发布隔离仍须生效。非 Git 解析阶段出现新 I/O 故障时，该批次不得推进旧身份的 checkpoint；worker 完成有界计划的故障观测后，使用部分快照身份重放，且本次尝试不再次读取已经失败的路径。每次尝试最多重规划两次，持续变化超过边界则任务失败；成功读取的内容仍必须通过计划哈希校验。

读取竞态导致任务需要切换 filesystem 身份前，worker 必须在 attempt fence 下清理自己尚未发布的解析 session。清理复用现有有界 GC 步骤，持久保留任务归属直到完成；中断后在重新规划前续跑。该流程禁止清理已发布 scope。分片存储先完成 shard 清理，再删除该任务暂存的 catalog route，避免遗留 checkpoint 阻塞修复后或源码再次变更后的立即索引。

内容完整性与版本新鲜度分别表达：完成的部分快照可以版本最新。后续显式索引或现有 worktree 对账重新观测访问状态，恢复后清除当前快照的诊断；历史快照及死信记录继续遵循现有保留策略。路径 I/O 隔离不会就地覆盖历史快照，也不会自动重启历史死信任务。


不可恢复 parse error、grammar panic、capture mismatch 或 unsupported language 生成 parse status 诊断，并回退到 text chunk。C/C++ 文件如果 error node 局限在 macro expansion、有界 preprocessor directive 或 decorator-like export macro，且 symbol、reference 或 import 抽取成功，可以记录为 parsed。降级结果必须出现在 repo status、health 和 context pack metadata 中。外部依赖源码缺失保持 unresolved edge metadata，不写成 `degraded_reason`。查询时 exact-text source fallback 的候选路径或预算降级应出现在 code query 响应 metadata 中，而不是写入索引状态。人工 `rg`/`grep` fallback 是 agent 检查源码的操作说明，不应作为产品 index health 上报。

## 8. 验收标准

- 大仓库索引能报告 progress，不替换旧 fresh scope。
- 增量更新只处理 changed 和 affected files，不能全仓扫描伪装为增量。
- commit 推进可通过受界 reconciliation 与 durable task replay 从 watcher 漏报和服务重启中恢复。
- 产品与 harness 的只读 Git 检查会关闭 optional index lock，同时不削弱 durable writer 或 publication fence。
- 持续 commit 会保留 recovery base 与 repository-set pin，同时限制 scope 和完成态 task history 的增长。
- 合法语法不会仅因 parser worker 被调度器抢占而降级；parser 与 tag-query 工作仍受确定性 callback quantum 硬上限约束。
- 已编译 tag query 只作为不可变语言 artifact 复用；逐文件 cursor 与工作预算保持独立，非法 query 不进入缓存。
- 可变 Parser 只能在线程内按静态语言 identity 有界复用，每次 parse 前 reset；取消后的实例必须能安全解析下一份独立文档。
- 相邻的有界 documentation block 只写入下一个 symbol owner；C/C++ declaration anchor 不扩大 symbol range，Rust inner block 不绑定下一 symbol，普通或超限 block 不生成 symbol doc fact。
- Row-budget overflow 保持文件顺序与不可拆分的单文件事实，一次成功 plan attempt 内不会重复读取或解析同一 fetched path。
- Durable partial retry 只从通过 identity 与 prefix 校验的 checkpoint 继续；无效或未提交进度绝不跳过，首次 cold-index 成本不变。
- 当前 partitioned catalog 的 CLI/read-only 重开只执行受界只读 required-column 校验，不取得 writer lock；只有缺表或 legacy 列时才进入 immediate migration。
- 解析失败文件仍能通过文本检索召回。
- 索引 trace 能说明候选缩小、parse、写入和刷新各阶段耗时。

---

导航: 上一章: [11. 代码知识图谱模型](11-code-knowledge-graph-model.md) | 下一章: [13. 代码检索排序与影响分析](13-code-retrieval-ranking-and-impact-analysis.md)

类型归属与跨语言配置证据在索引 worker 中复用语法树。可选 `type_owner` 符号元数据保存声明/直接成员/trait 成员身份及目标提示。SQLite 同时保存 JSON 和独立的身份查询列。符号 owner 每行写入 19 列，并按运行时绑定变量上限收缩 1,024 行批次。快照导入及增量作用域复制保留两列，旧快照缺失列默认 NULL。延迟查询索引计划 v4 在序号 17 引入 `(source_scope, type_owner_identity)`，v5 保留该单元。writer 验证旧检查点原前缀后再推进。启动过程不在已有数据的表上直接创建查询索引。事实版本 `config-registry-v56-portable-evidence-source-io-isolation-v1-rust-qualified-calls-v1-okf-v1-call-sites-v6` 与一次性 stale 标记要求通过持久化任务重建后才能把旧事实作为当前结果。每文件配置分析最多接受 262,144 个 AST 节点、1,024 个导入节点、16 层展开及 1,000,000 次表达式访问，查询及元数据预算保持不变。

类型归属终结阶段位于导入解析与调用目标解析之间。schema marker 9 校验可空归属列及检查点 `type_owner_cursor`；游标与每页符号在同一个写事务内提交。已发布 scope 拒绝分阶段分页修改。旧的原位更新必须在一个资源预算允许的原子写批次内完成，否则报错并要求重建到暂存 scope。候选元数据、模块证明、分页写入和检查点字节均计入字节预算，SQLite 步数和时间预算保持有界。restart/clone 初始化新游标，回滚和租约接管从已提交游标重放。调用位置按字节包含关系归属，能区分同一行中的不同方法。Rust 模块声明使用辅助归属证据 `module_declaration`，不参与类型成员聚合。 每页最多扫描 8,192 个键，处理最多 256 个带归属元数据的符号。任一上限、配置的行数或字节预算先到即停止。没有归属的符号仍计入游标和输入字节预算。

类型归属写入的字节准入包含完整符号记录（含签名和文档注释）、替换后的元数据及身份、候选与模块证据，以及含增量摘要回执的检查点。仅查询长度的 SQL 在分配载荷前计算保留字段；回归测试验证大注释、大回执拒绝和前缀分批推进。

归属分页检查点在 `finalizing:resolve_type_ownership:` 后编码精确游标；恢复时先校验状态标识与持久化游标一致，再允许查询索引修复改变状态。每个成功页面都会改变公开进度标识，使任务层能够发现真实停滞，并接受正常分页。计划恢复与存储恢复共用阶段解析；字节准入计入游标和状态两次写入的完整检查点，包括两份增量回执。预算合同位于 `storage/contracts/code/finalization.rs`，发布状态检查归发布模块负责。

没有归属事实的快照通过归属索引上的有界查询完成该阶段，不重写无关函数记录，也不创建归属游标进度，保留既有函数索引的小额预算。


v56 portable-evidence 升级持久化可选的调用字节范围；旧 JSON 和 ATTACH 导入的旧 SQLite 快照默认保持未知。查询索引计划 v5 保留 v4 的前 19 个单元，在序号 19–22 追加配置身份/键及 caller/callee 身份索引。配置绑定身份采用事务内倒排表：插入、替换、更新、增量复制和附加数据库导入从有界元数据生成绑定，删除同步移除绑定。查询按索引身份定位，避免逐条扫描全部元数据 JSON；2 秒及 2,000,000 SQLite 步数预算保持不变。

schema marker 10 和一次性 portable evidence 迁移将旧事实标记 stale，通过持久化任务重建。迁移后若绑定表、触发器或清理索引缺失或不兼容，启动明确报错，不会在已发布事实之上静默创建空投影，也不会修改 writer 的租约和检查点。应恢复匹配的运行时备份，或在新运行时目录重新索引获准仓库后切换服务配置。二进制回滚使用相应升级前备份，或由所选版本在干净目录重建索引。

注册与请求的语言约束采用组内 OR、组间 AND。scope 身份、预览、持久化任务、增量基线和分片路由保留规范化后的约束组；范围复用必须能证明请求谓词蕴含已存范围谓词。这保留了 Rust 与 TOML 约束共同包含 Cargo.toml 等清单路径的行为。内部组编码沿用现有筛选数组持久化，公开 selector、查询限定词和仓库集输入拒绝该编码。内部解码最多接受 32 组、1,024 个元素及 65,536 字节；公开语言列表最多接受 256 项和 16,384 字节。源码准入逐组求值，语言元素并集仅用作已准入 scope 内的证据筛选，不能据此授权源码读取。

内容语言检测排除的候选保留 `excluded` 文件行，让每条计划路径都有持久化进度和内容哈希。排除项不产生解析降级、指向已索引目标的导入解析、搜索候选或 software 文件事实。可选的 `excluded` 状态计数在读取旧 JSON 时默认零。源码回退在读取显式路径前检查其属于已发布且未排除的 scope 文件，识别受支持的无扩展名 shebang；即使所有候选都未通过语言谓词，达到候选预算仍报告不完整。

cgo 接收者证明要求未取别名的 C 导入，且文件内不存在冲突声明；无法证明遮蔽关系时保留未解析。C 目标按名称预先汇总一次，保留声明/实现歧义并排除已知 static 符号。这是有界源码证据，不模拟编译器或链接器。[Issue 405](https://github.com/coolplayagent/relay-knowledge/issues/405) 记录了 scope 与检查点回归的验收条件。

范围复用同时证明源码范围与事实语言覆盖：仅有 Java 依赖事实的 POM 索引，不能因为文件相同就满足 Java 与 Kotlin 的联合约束。cgo 遇到无法证明外部链接的有界展示签名时保留未知目标，包括合并换行后的行注释和截断声明；同文件声明传播已知内部链接，参数数组及函数体中的 static 不作为函数链接属性。

C++ 归属复用已恢复声明的真实范围与名称，排除只有装饰宏名称的短 class 捕获。宏形态包装内的显式命名空间在身份中保留不透明的包装标识，不执行宏展开。分离实现复用同快照内已解析的导入目标，包括条件块中的尖括号 include；每个写入页按文件缓存至多 64 个目标，并计入已有字节和 SQLite 预算。普通局部函数边界与有歧义的导入声明仍保持独立。

原始 POM 依赖提取使用已有的流式 XML 读取器，将单行及多行依赖坐标与项目坐标、排除项、注释和插件任意配置分开。仅项目或 profile 的依赖、对应的管理/BOM 区段及独立区段片段产生原始依赖记录；保留源码行号、CDATA 和内置 XML 引用。预算为嵌套 64 层、每个坐标 65,536 字节、16,384 个依赖和 1,000,000 个 XML 事件。读取器检测到的 XML 事件错误、坐标歧义和预算耗尽会以 POM 分析不完整错误明确中止索引，不发布成功的空依赖结果。该片段读取器不校验完整 POM/XML 文档结构：空内容、无关文本和多个区段根可能没有依赖记录。

Rust 的具名调用要求选择器是标识符、限定路径或具名字段。`(hooks.finish)()` 的调用位置只包括 `finish`。带注释的括号和解引用最多检查 16 个具名子节点，排除注释后须有唯一操作数。立即调用闭包、执行工厂的返回值或调用下标选出的值时，外层表达式不提供具名目标。继续遍历内部调用。例如 `(|| { save(); report!(value) })()` 分别保留 `save` 与 `report`，不会把整个闭包挂到最后的宏名上。该限制只涉及静态调用名称。

Rust 宏调用使用独立的宏命名空间。按源码顺序遍历时，用语法作用域和名称记录已遇到的 `macro_rules!` 定义。后出现的局部定义只在其作用域内遮蔽外层定义。遇到带属性或无效的定义时，放弃该作用域内的同名推断。最多检查 128 层祖先和定义前的 32 条注释。超过限制、限定路径或缺少定义时保留 `extracted` 边，禁止按裸名回退到函数。选择器与 `!` 超过 256 字节时使用 `<macro>!` 提示，名称和末段字节范围仍可定位。索引不展开宏，也不解释条件编译。快照构建和 SQLite 发布共用一次扫描的候选选择规则。普通 Rust 调用排除所有宏，其他语言也排除 Rust 宏，原生预处理器宏仍可在其适用语言中作为候选。

Python 调用由同一次语法树遍历提取。名称与属性都只记录末段标识符的位置，接收者保留在目标提示中。括号最多剥离 16 层，单层有注释时最多检查 16 个具名子节点。下标、匿名函数、条件表达式和其他调用返回值没有直接的具名目标，继续遍历其内部调用。针对解析器将 `type(obj).field = value` 归入类型别名的情形，仅在赋值左侧能沿属性或下标回溯到以括号开头的接收者时恢复 `type` 调用。该检查最多走 16 个节点，不从参数或右侧猜测名称。

Rust 路径调用保留选择器范围和 `target_hint`。例如 `Codec::encode::<T>()` 的成员名为 `encode`，提示为 `Codec::encode`。解析器最多展开 16 层泛型实参、括号、借用或解引用，路径保留上限为 256 字节，超出后使用复杂接收者标记。复用已有接收者遍历，每文件工作量上限为 1,000,000。核对局部名称时最多检查 128 层祖先，以及每个块或类型参数列表内的 128 个直接项，按语法节点缓存遮蔽信息。

Rust 路径调用的精确边要求在同文件同模块内找到所属类型唯一、已解析的固有实现成员，或通过词法作用域确认固有实现中的 `Self`。块内导入、名称遮蔽、无法区分的特化以及归属歧义会中止局部名称推断。跨文件、trait 限定和多段接收者在缺乏归属证明时保留提取证据。内存和 SQLite 发布阶段均保留这一判断，避免按短名把 `Vec::new` 错连到本地构造函数。

保留此前 `ffi`、`bindings`、`libc` 和 `*_sys` 前缀的原生候选通路。每组同名符号只选择一次 cgo 的 C 目标和 Rust 的 C 或 C++ 目标。优先唯一的定义，缺少定义时接受唯一的声明。排除内部链接及签名不完整的候选，多个定义并存时保留歧义。该启发式方法无法验证最终链接的 ABI。持久化性能用例发布 98 个包含重复成员名的调用点并核对全部目标状态。

Java 类型限定的静态调用根据 package/明确导入及未被遮蔽的接收者保留精确候选通路。已有归属 JSON 保存可选的 AST 静态分派证明，不从展示签名推测 static。未知继承绑定、静态导入、匿名类和遮蔽会终止该证明；目标类型存在未建模的继承重载时保留未解析。内存与 SQLite 仅匹配 Java 归属限定的精确候选，重复候选保持歧义，不按短名或同文件优先选择。测试覆盖 switch 类型模式及 record 解构绑定。

Java `this` 调用涉及 Object 成员名、枚举成员或 record 成员时，缺少重载或合成成员证明便保留未解析。匿名类体（包括枚举常量的专属类体）不会向外层具名类型贡献直接成员。

历史索引复用的持久任务 JSON 保留公开 selector 的语言列表；实际语言组约束继续保存在 session/task/scope 元数据中。旧版带语言限制的注册配置与请求语言组合后，不会生成 worker 拒绝反序列化的请求。单元回归覆盖任务 JSON 往返、重复任务复用与完成、不兼容的增量/overlay 基础范围、context/视图/业务投影边界，以及已发布分片和旧 control 数据库的读取。

直接快照发布与批量路径一样持久化框架节点和边。框架图语言过滤在 LIMIT 前使用同一索引范围内的源文件语言，不按框架名称推测；Angular 事实可能来自 TypeScript 或 HTML。节点/边回归查询要求通过索引查找文件，并拒绝跨快照同路径的语言误匹配。直接写入的准入预算计入每条框架记录的事实、搜索元数据和 FTS 行，发布进度也计入框架事实。

托管 Git 对账发现已发布快照仍有 I/O 缺口时，即使工作区观察未变化，也通过现有任务队列重新检查。同一源状态复用未完成的持久任务，保留退避、尝试次数和租约；成功发布部分快照后，间隔 60 秒才允许再次检查，死信任务不自动重启。恢复成功后清除此条件，继续遵守已有对账周期和单仓库单写者约束。

显式 `filesystem:<hash>` 在发现和解析阶段都保持固定身份。后续读取故障如果改变快照身份，该固定版本请求必须失败；使用动态 `HEAD` 的请求可以发布部分快照。无法确定目录项类型时，丢弃当前目录已累积的枚举结果，并诊断这个已知目录边界，不能根据过滤结果猜测文件或目录类型。子模块脏文件利用 Git 类型证据在访问文件系统元数据前执行文件过滤，目录和 gitlink 继续执行边界检查。诊断路径过滤应包含覆盖目标子路径的祖先目录故障。
