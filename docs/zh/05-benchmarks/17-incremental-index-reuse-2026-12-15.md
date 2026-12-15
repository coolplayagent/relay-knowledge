# 增量索引的历史复制与派生索引重建（2026-12-15）

[中文](17-incremental-index-reuse-2026-12-15.md) | [English](../../en/05-benchmarks/17-incremental-index-reuse-2026-12-15.md)

[12 月 14 日的报告](15-code-index-build-performance-2026-12-14.md)中，应用增量、重建调用边及其检索数据合计占项目增量工作进程耗时的 76.6%。同样变更 30 个文件，本次对照里这两项合计从 **19.723 秒降到 13.867 秒**，缩短 29.7%。命令总耗时缩短 25.0%，项目的 6 对测试中新版均更快。

## 增量更新配对结果

| 指标（秒） | 项目原版 | 项目新版 | 变化 | 生成仓库原版 | 生成仓库新版 | 变化 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 命令耗时 | 25.650 | 19.225 | -25.0% | 3.865 | 3.575 | -7.5% |
| 工作进程 `workflow` | 25.387 | 18.999 | -25.2% | 3.751 | 3.467 | -7.6% |
| 历史校验、复制及增量写入 `incremental_apply` | 10.477 | 7.514 | -28.3% | 1.396 | 1.201 | -14.0% |
| 调用边和检索重建 `calls_and_search` | 9.297 | 6.317 | -32.1% | 0.984 | 0.954 | -3.1% |
| 以上两项合计 | 19.723 | 13.867 | -29.7% | 2.387 | 2.152 | -9.8% |
| 引用分组 `reference_groups` | 3.455 | 2.781 | -19.5% | 0.209 | 0.122 | -41.6% |
| 用户和内核 CPU 时间 | 24.220 | 18.225 | -24.8% | 4.035 | 3.695 | -8.4% |

项目源码测了 6 对，生成仓库测了 18 对。表中取各轮中位数。两项合计先在每轮内相加，再取中位数。它们占当轮 `workflow` 的比例也逐轮计算，项目中位数由 77.6% 变为 72.8%。原先的 76.6% 来自另一组实验。变化幅度按未取整的数值计算。引用分组单独计时，不计入该占比。

下表按秒列出项目每对结果。所有命令都从同一份已关闭的历史数据库复制出独立副本。逐对相减，两项合计节省 4.976 至 6.622 秒，整条命令节省 5.22 至 7.16 秒。

| 组 | 先运行 | 原版两阶段合计 | 新版两阶段合计 | 原版命令耗时 | 新版命令耗时 |
| --- | --- | ---: | ---: | ---: | ---: |
| 1 | 原版 | 19.312 | 14.336 | 25.060 | 19.840 |
| 2 | 新版 | 20.238 | 14.906 | 26.400 | 21.100 |
| 3 | 原版 | 19.960 | 13.872 | 25.830 | 19.120 |
| 4 | 新版 | 20.242 | 13.620 | 26.080 | 18.920 |
| 5 | 原版 | 18.890 | 13.479 | 24.700 | 18.760 |
| 6 | 新版 | 19.486 | 13.861 | 25.470 | 19.330 |

项目峰值常驻内存中位数从 626.0 MiB 变为 621.8 MiB。按 Linux `time` 的输出块数乘以 512 字节估算，文件系统写出量从 1,880 MiB 变为 1,761 MiB。这个估算值与物理设备写入量可能不同。

生成仓库的 Git 快照阶段波动较大，因此从 6 对扩至 18 对并保留全部结果。其中 15 对命令耗时下降，17 对目标阶段合计耗时下降，18 对 CPU 时间下降。峰值常驻内存中位数从 264.2 MiB 变为 265.6 MiB。

## 历史复制单独计时

`incremental_apply` 还包含基线检查和变更写入。为单独测量复制，另跑了 6 对项目增量命令。观察进程使用独立的只读 SQLite 连接，每次按目标作用域查询 `code_repository_incremental_clone_progress` 后等待 2 毫秒。用单调时钟记录首次看到 `tables`、`search`、`clone_complete` 的时间。事实表阶段包括受影响路径登记。两段都包含校验和检查点提交。表中为各段独立计算的近似中位数，受采样间隔和系统调度影响，这些轮次单独统计。

| 阶段（秒） | 原版 | 新版 | 变化 |
| --- | ---: | ---: | ---: |
| 事实表 | 4.986 | 3.997 | -19.8% |
| 全文与归属 | 4.712 | 2.969 | -37.0% |
| 历史复制合计 | 9.699 | 6.969 | -28.1% |

三项耗时在 6 对中均下降。每轮均扫描 483,746 条表记录和 313,790 条全文归属，写入 232,636 条表记录、60,078 份全文文档和同样数量的归属。复制完成时页序号从 124 增至 149。新增的 25 页用于校验引用、调用、引用组和全文归属的行号，分别占 6、6、3、10 页。按历史检查点中的 236,717 条已提交事实计算，最多允许增加 40 个校验页。

同一组命令中，观察进程还读取了 `code_repository_reference_search_progress`。以首次看到 `cleanup`、首次看到 `build` 及进度记录消失为界。两段计时包括提交。最后一行取工作进程报告的 `reference_groups`。

| 引用分组（秒） | 原版 | 新版 | 变化 |
| --- | ---: | ---: | ---: |
| 清理和分组发现 | 2.275 | 1.116 | -51.0% |
| 按分组 ID 构建全文文档和归属 | 1.116 | 1.697 | +52.1% |
| 工作进程记录的引用分组总耗时 | 3.368 | 2.784 | -17.3% |

6 对中，文档构建都变慢，分组总耗时都缩短。另跟踪两对命令的 SQLite 预写日志（WAL），两次都观察到写回主库的时点从原版发现阶段的第 5 页移到新版构建阶段的第 4 页。分段耗时受写回时点影响。WAL 阈值和事务预算没有调整。

为分离提交开销，在同一份项目副本上用 Python 和 SQLite 3.46.1 交替执行两种分组写入 SQL，随后都按分组 ID 构建文档。每轮在同一事务内执行，核对分组与文档的校验和后回滚。6 对测试中，分组写入的进程 CPU 时间中位数从 1.621 秒降至 0.996 秒，文档准入、全文写入及归属合计从 1.208 秒增至 1.307 秒。这项诊断省略了发现阶段的准入和所有提交，不能直接从命令耗时中扣除。

## 改动原理

工作进程分批遍历作用域索引，确认行号形成连续区间后，按存储顺序读取引用。每页通过准入后，按文件和源码位置排序再写入，让后续查找调用方时能复用同一文件的符号。相同校验也用于调用事实、引用分组和全文归属的有界读取。目标没有待清理的引用文档时，发现阶段可按存储顺序聚合相邻记录。若后续页出现更小的引用 ID，分组改用该 ID 并保留累计次数。行号有空洞或预算不足时沿用逻辑键分页。准入与重放规则见[索引规范](../03-architecture-specs/12-tree-sitter-extraction-and-incremental-indexing.md)。

## 同一历史库上的更新策略

下表取同一轮内两种策略都执行过的 6 组中位数，耗时和 CPU 时间的单位均为秒。每个测试块都运行原版和新版的默认全量、显式增量四条命令，每次都恢复相同的历史库。生成仓库追加的 12 对只测增量，未计入此表。

| 输入 | 原版全量 | 新版全量 | 新版增量 | 新版解析文件数（全量 → 增量） | 新版 CPU（全量 → 增量） |
| --- | ---: | ---: | ---: | ---: | ---: |
| 项目源码 | 22.015 | 20.590 | 19.225 | 2096 → 30 | 33.110 → 18.225 |
| 生成仓库 | 2.935 | 2.730 | 3.590 | 128 → 64 | 3.810 → 3.730 |

项目只需解析 30 个文件。新版增量相对新版全量的命令耗时缩短 6.6%，6 组均更快，CPU 时间减少 45.0%。代价是峰值常驻内存中位数增加 3.6%，文件系统写出量增加 9.7%。引用分组的改动也覆盖全量重建。全量模式下，该阶段从 3.745 秒缩短到 2.654 秒。

生成仓库变更了一半文件。新版增量耗时 3.590 秒，比同版全量多 31.5%，CPU 时间只少 2.1%，文件系统写出量约为全量的 2.07 倍。这个输入在 6 组中都是默认全量先完成。两组输入的收益不同，默认策略保持不变。

## 引用顺序压力测试

另取项目历史库副本，把 167,860 条引用按引用 ID 重新分配连续行号。逐表核对事实和全文数据不变，同一文件的连续区段由 1,961 段增至 167,631 段。试验中直接照搬这种顺序会使调用方缓存频繁失效。最终版本在每页准入后按路径、起始字节和引用 ID 排序，游标仍跟随读取顺序。

8 对测试中，调用与检索阶段中位数由 9.152 秒变为 8.926 秒，命令总耗时由 25.585 秒变为 23.270 秒，新版有 7 对更快。两项目标阶段合计缩短 11.9%，引用分组单独计时则从 3.531 秒增至 3.646 秒，增加 3.3%。CPU 时间中位数由 24.345 秒变为 22.095 秒。两版命令耗时范围分别为 24.56 至 30.10 秒、22.10 至 34.51 秒。所有轮次均纳入统计。这是人工重排后的压力测试，与常规项目数据分开统计。

## 数据一致性与接管

每条命令都要求任务模式符合预期、检查点完成且任务成功。核对目标提交、作用域、状态、计数与增量回执。项目状态仍为 `fresh`，原有的 3 个降级文件和 `degraded`、`incomplete_content` 两项未就绪原因保持可见。`member_headers.h` 仍为 `partial`，`swift_tags.scm` 和 `windows_storage.ps1` 仍为 `text_only`。生成仓库保持就绪。

保留每组的首对数据库，按字段排序后计算校验和。核对范围包括文件、符号、引用、导入、调用、文本块、配置证据、诊断、引用组和清单、全文正文与归属。同一更新模式下，排除物理搜索行号和时间戳后，原版与新版的逻辑记录完全一致。每条元数据都按行号、作用域、类型、ID 和路径核对全文记录。每种输入另查 6 组全文查询，按 BM25 分数排序，同分时按文档类型、ID 和路径排序，结果顺序与分数一致。项目查询为 `snapshot`、`"source scope"`、`incremental`、`"clone" OR "projection"`、`"reference" AND "search"` 和 `index*`。原历史快照的事实和全文校验和保持不变。

另对比了 48 对 CLI 查询，单次上限为 20 条。两个版本各返回 534 条结果，内容与顺序、查询请求、作用域、新鲜度和降级信息均一致。比对时排除了检查点更新时间和请求跟踪信息。查询覆盖定义、引用、调用方、被调用方、符号、导入和混合检索。

| 目标 | 引用 | 调用 | 引用分组 | 全文记录与归属各自的数量 |
| --- | ---: | ---: | ---: | ---: |
| 项目源码 | 168,372 | 167,595 | 80,195 | 314,673 |
| 生成仓库 | 40,961 | 40,961 | 2,049 | 49,669 |

全量重建会产生新的快照 ID，增量复用保留未变更记录的原 ID。跨模式比较按文件路径、源码范围与规范符号映射这些标识，也核对归属字段和文本块文档中嵌入的符号 ID。每条搜索记录都能关联到对应的源事实，分组出现次数之和等于引用数。

另外两组实验检查了历史库的不同布局。

- 在生成仓库的历史副本中，将引用、调用、引用组中间各一行移到区间之外，并将一条全文记录与其元数据一起移动。数据库和 FTS 完整性检查通过。留下行号空洞后，两版都能完成增量更新，目标校验和与原始连续布局一致。
- 分别在单库和分区存储中运行原版和新版，先修改 64 个文件，再增删、重命名文件，最后删除一个文件并改动两个文件。三次更新分别解析 64、3、2 个文件。每次都复用前一次提交，保留初始快照。核对四个快照的事实、全文、归属和 BM25 结果，四种组合全部一致。

另从运行中的项目任务保存 5 份一致的 SQLite 备份，分别停在引用校验、引用复制、全文复制、引用分组校验和分组写入阶段。仅在测试副本中让原租约过期。同一任务由第 1 次尝试切换到第 2 次，发布代次从 2 增至 3。接管后首个观察到的页序号都紧随原页，5 份最终数据均与不中断时一致。新版还接续完成了 3 份使用旧逻辑键游标的备份。反向测试时，旧版拒绝了三种新游标，均未发布。切换版本前请查看[回滚说明](../03-architecture-specs/19-installation-release-and-upgrade.md)。

在新版完成发布后，用旧程序打开项目和生成仓库的副本。两个仓库的状态与就绪信息一致，18 对查询各版本均返回相同的 199 条结果。

快速评测中的 `code_index_persistence_performance_suite` 检查有序和交错输入在每页的文件聚集情况、复合键定位、行号双边界查询计划及回滚重放后的合并次数。性能回退可由这些确定性指标检出，不依赖特定机器的运行速度。

按[性能评测说明](https://github.com/coolplayagent/relay-knowledge/blob/v1.2.1/tools/self_iteration/README.zh-CN.md)运行 CI 选取的三组索引样本。最终 115 项检查和 29 个用例全部通过，其中持久化套件运行 73 项测试，命令用时 12.423 秒，预算为 30 秒。早期运行在临时目录配额紧张时报告过 SQLite 写入错误。改用独立磁盘目录后通过复测，清理测试副本后在默认临时目录也通过复测。

单元测试还核对回退后的首页确实按逻辑键结束。全文测试会改错上一页末条文档的路径，要求下一次接管拒绝前进、保留检查点，并在恢复精确归属后完成复制。另用含多字节字符的文档验证页预算。正文、归属和恢复游标恰好能放下时允许提交。预算少 1 字节时，目标全文表和归属表都不写入，复制进度保持不变。

## 复现方法

对照版本为 `2a81a5e37bd2105a3b347b8f110de24920cb073c`。两个版本都使用 `cargo build --locked --release --bin relay-knowledge`、Rust 1.99.0 和内置 SQLite。测试机器运行 Linux x86-64，处理器为 Intel Core Ultra 9 285H，测试固定在共享主机的 CPU 0 至 5。相邻两对交替先运行原版或新版。计时前复制整个历史目录及存在的 WAL 和 SHM，CLI 退出时停止计时。状态检查、结果比对和独立恢复实验均在计时之外进行。

项目输入为下方两个提交的 `src/relay_knowledge`。[生成仓库](15-code-index-build-performance-2026-12-14.md)有 128 个 Rust 文件，每文件 16 个目标和一个调用方，每个调用方循环调用 320 次，最后一个文件再追加一次调用。前 64 个文件把第一个目标的表达式从 `value ^ 0` 改为 `value ^ 70`。两个 Git 树分别为 `0ae346692ff287fffb4a685a7e7d120f699acd6c` 和 `eb68ef9c700c1d828697a7b761f2b92f9204d12c`。

以下 Bash 示例需要 Linux、`git`、`jq`、`taskset` 和 GNU `time`。在包含两个提交的项目根目录运行，确保 CPU 0 至 5 可用。将 `OLD_BINARY` 和 `NEW_BINARY` 指向两份发布版程序，`TMPDIR` 指向至少有 16 GiB 可用空间的卷。示例保留历史库、首组 4 份结果数据库，以及所有 JSON 和计时记录。末尾输出两项合计的中位毫秒数、占比中位数和命令耗时的中位秒数。

```bash
set -euo pipefail
old="$(realpath "$OLD_BINARY")"
new="$(realpath "$NEW_BINARY")"
base=0271f5e30ad7086ce9fadd04436f558645c598e4
head=6b5dc0860a850b4a6d59243a935fb87a7118399a
work="$(mktemp -d -p "${TMPDIR:-/tmp}" relay-bench.XXXXXXXX)"
echo "$work"
export RELAY_KNOWLEDGE_SEMANTIC_BACKEND=local RELAY_KNOWLEDGE_VECTOR_BACKEND=local
export RELAY_KNOWLEDGE_HOME="$work/seed"
"$old" repo register "$PWD" --alias code --path src/relay_knowledge --format json >/dev/null
"$old" repo index code --ref "$base" --format json >"$work/base.json"
jq -e '.task.state == "succeeded" and .checkpoint.state == "completed"' "$work/base.json"

run_index() (
  tag="$1"
  binary="$2"
  shift 2
  export RELAY_KNOWLEDGE_HOME="$work/$tag"
  cp -a "$work/seed" "$RELAY_KNOWLEDGE_HOME"
  taskset --cpu-list 0-5 /usr/bin/time -f '%e %U %S %M %I %O' -o "$work/$tag.time" \
    "$binary" repo index code --ref "$head" "$@" --format json >"$work/$tag.json"
  "$binary" repo status code --expect-commit "$head" --format json >"$work/$tag.status.json"
  jq -e --arg head "$head" '.task.state == "succeeded" and .checkpoint.state == "completed"
    and .summary.resolved_commit_sha == $head
    and .summary.source_scope == .checkpoint.source_scope
    and .summary.source_scope == .scope.scope_id
    and .summary.reference_count == .checkpoint.committed_reference_count' "$work/$tag.json"
  jq -e --arg head "$head" '.status.state == "fresh"
    and .status.last_indexed_commit == $head and .status.stale == false
    and .status.indexed_file_count == 2096 and .status.reference_count == 168372
    and .status.content_integrity.degraded_file_count == 3
    and (.readiness.reasons | sort) == ["degraded", "incomplete_content"]' "$work/$tag.status.json"
  if [[ "$tag" == *-incremental-* ]]
  then
    jq -e --arg base "$base" '.task.mode.incremental.base_ref == $base
      and .checkpoint.incremental_summary.task_id == .task.task_id
      and .checkpoint.incremental_summary.parsed_file_count == 30
      and .checkpoint.incremental_summary.blob_read_count == 30' "$work/$tag.json"
  else
    jq -e '.task.mode == "full"' "$work/$tag.json"
  fi
  jq '{mode: .task.mode, ms: .summary.progress.phase_timings_ms}' "$work/$tag.json"
  if [[ "$tag" != 1-* ]]
  then
    rm -rf -- "$work/$tag"
  fi
)
for pair in 1 2 3 4 5 6
do
  order=(old new)
  if (( pair % 2 == 0 ))
  then
    order=(new old)
  fi
  modes=(incremental full)
  if (( pair == 2 || pair == 3 || pair == 6 ))
  then
    modes=(full incremental)
  fi
  for mode in "${modes[@]}"
  do
    args=()
    if [[ "$mode" == incremental ]]
    then
      args=(--reuse-historical)
    fi
    for side in "${order[@]}"
    do
      run_index "$pair-$mode-$side" "${!side}" "${args[@]}"
    done
  done
done
for side in old new
do
  jq -s --arg side "$side" '
    def median: sort as $a | length as $n |
      ($a[(($n-1)/2|floor)] + $a[($n/2|floor)]) / 2;
    map(.summary.progress.phase_timings_ms) | {
      binary: $side,
      pairs: length,
      combined_ms: (map(.incremental_apply + .calls_and_search) | median),
      workflow_share_pct: (map(100 * (.incremental_apply + .calls_and_search)
                               / .workflow) | median)
    }' "$work"/*-incremental-"$side".json
  awk '{print $1}' "$work"/*-incremental-"$side".time | jq -s '
    sort as $a | length as $n |
    {elapsed_s: (($a[(($n-1)/2|floor)] + $a[($n/2|floor)]) / 2)}'
done
```
