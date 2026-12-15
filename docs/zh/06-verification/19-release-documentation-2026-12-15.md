# 1.1.23 发布文档验证 2026-12-15

[中文](19-release-documentation-2026-12-15.md) | [English](../../en/06-verification/19-release-documentation-2026-12-15.md)

## 核对范围

本次检查面向产品提交 `fca00090` 之后的 1.1.23 发布候选，涵盖代码索引、查询证据、CLI Skill 和升级路径。性能数据来自 [A.15 的配对实验](../05-benchmarks/15-code-index-build-performance-2026-12-14.md)。该实验使用优化前后的工作区二进制，不能用来推断所有设备或两个正式发行包之间的性能差异。

## 本地文档检查

在 Linux x86-64 仓库根目录运行下列检查。文档检查器的自测及实际扫描均通过。`docs/` 内共 232 个 Markdown 文件，包括 127 个中文目录文件、104 个英文目录文件和一个公共索引。扫描核对本地链接、锚点、目录索引、章节编号、代码块与 1,000 行上限。英文卷中待翻译的历史记录沿用原编号。Skill 元数据与 Cargo 的版本一致，来源和发布归档都要求包含快照与证据指南。

```bash
python3 tools/docs/check_docs.py --self-test-and-check
python3 tools/release/update_skill_metadata_version.py --self-test --check skills/relay-knowledge-cli/SKILL.md 1.1.23
git diff --check
```

## 安装与页面

[安装入口](../01-user-guide/01-install-and-runtime.md)、[发布与升级契约](../03-architecture-specs/19-installation-release-and-upgrade.md)和[中文发布页](../../../pages/zh/releases/1.1.23.html)指向同一升级流程。打开旧库时会补充可空的 `okf_projection_v1` 列。若就绪结果为 `invalid_scope`，需在已授权范围内重建旧事实版本的索引。精确回滚须恢复旧二进制和一致备份。

在 Ubuntu 26.04 上使用 Playwright 的 Ubuntu 24.04 兼容版 Chromium 加载本地中英文首页和发布页。320、390 和 1,366 像素三种宽度均无页面横向溢出。检查了语言切换、下载和校验链接的目标、版本号以及指向仓库文件的路径。远端浏览器任务使用 Ubuntu 24.04 直接安装依赖。

## 升级与回滚实测

在隔离目录中用正式版 1.1.22 分别创建单库和分片索引。测试仓库包含一份 Rust 源文件和一份链接到该文件的 Markdown 文档。进程退出后备份完整数据目录，在相同提交上用候选版要求 `src/lib.rs` 就绪。两种存储模式均先返回 `invalid_scope`，重建后检查点为 `completed`，内容完整性为 `complete`，就绪检查通过。再次索引时变更文件数为零，两个文件均复用。查询 `Cache::new` 返回了目标提交的定义和所属类型。

恢复数据备份并用 1.1.22 打开后，SQLite 快速检查通过。排除每次请求生成的跟踪标识和反馈元数据后，状态和定义查询结果与升级前一致。

## 工具链

Rust 1.100.1 的 Clippy 会检查以布尔字面量提前返回的冗余分支。索引刷新仍匹配默认范围或本次变更涉及的范围，C/C++ 声明恢复仍要求类型前的每个标记都符合既有规则。两处直接返回判断结果，保留 `-D warnings` 门禁。

跨平台构建、线上 Pages、crates.io、校验和及构建证明需在对应发布步骤单独核验。
