# 1.2.2 索引升级与回退验证 2026-12-16

[中文](22-index-upgrade-2026-12-16.md) | [English](../../en/06-verification/22-index-upgrade-2026-12-16.md)

## 版本与范围

产品提交 `bc8c8843669917f84d3ba8e3360b7a953cd3c2cc` 调整了大字段复制、全文表读取、引用分组构建和大型增量任务的日志回写。[性能报告](../05-benchmarks/18-incremental-index-read-paths-2026-12-15.md)基于更新版本号前的构建，记录了 200 次命令和独立的恢复试验。项目输入的 12 对预读测试中，增量命令耗时中位数缩短了 9.6%。小仓库各轮结果有波动。

## 发布前检查

在 Linux x86-64 上使用 Rust 1.99.0。Cargo 清单、本地包锁定版本、CLI Skill 元数据和工作流默认预演标签均对应 1.2.2。手动预演关闭正式发布，推送匹配的稳定标签时启用。以下检查在仓库根目录执行。打包和发布预演需要使用干净的发布提交。

首次全目标测试在编译时收到终止信号，尚未开始执行测试。复测采用发布工作流的单任务编译设置，关闭调试符号，保留全部目标、功能和断言。

```bash
cargo fmt --all -- --check
cargo check --locked --all-targets --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 RUST_TEST_THREADS=4 \
  cargo test --locked --jobs 1 --all-targets --all-features
cargo build --release --locked --jobs 2
python3 tools/docs/check_docs.py --self-test-and-check
python3 -m unittest discover -s tools/release -p test_release_inputs.py
python3 tools/release/update_skill_metadata_version.py --self-test --check skills/relay-knowledge-cli/SKILL.md 1.2.2
python3 tools/release/check_linux_glibc_compat.py --self-test --verify-workflow .github/workflows/release.yml
GITHUB_EVENT_NAME=workflow_dispatch DRY_RUN_TAG=v1.2.2 python3 tools/release/check_release_inputs.py
GITHUB_EVENT_NAME=push GITHUB_REF_TYPE=tag GITHUB_REF_NAME=v1.2.2 python3 tools/release/check_release_inputs.py
CARGO_PROFILE_DEV_DEBUG=0 cargo package --locked
CARGO_PROFILE_DEV_DEBUG=0 cargo publish --dry-run --locked
```

## 升级和回退

核对 1.2.1 的 Linux x64 安装包校验和及构建证明后，分别在单库和分片 SQLite 中建立项目基线。只登记 `src/relay_knowledge`，使用性能报告中的两个提交。基线为 2,093 个文件、167,860 条引用。等写入进程退出后，保留主库和所有分片，在独立副本上完成升级验证。

1. 用 1.2.2 读取历史库，与 1.2.1 对比仓库状态、就绪度和六类查询。用 `--reuse-historical` 索引目标提交，核对任务、检查点、解析数量和目标作用域。
2. 分别用新旧版读取已完成的索引，对比定义、引用、调用方、被调用方、符号和混合检索。检查数据库、逻辑表摘要、全文文档归属和 BM25 结果。
3. 在另一目录恢复原备份，用 1.2.1 复查旧提交的状态和查询。

**回退前必须先用 1.2.2 完成使用新游标的任务。** 1.2.1 能读取已完成的索引，接管在途新游标会导致 `checkpoint_invariant` 和 `dead_letter`。请核对 `task.state`、`checkpoint.state` 及目标提交。恢复步骤见[升级与回退指南](../03-architecture-specs/19-installation-release-and-upgrade.md)。

## 本地验证结果

- 全目标测试通过 4,858 项单元测试、180 项集成测试和 1 项基准测试。另 1 个 Git 子进程夹具由父测试调用，在独立列表中标为忽略。文档自检和 244 份 Markdown 文件的检查通过。
- 两种模式下，1.2.2 均能直接读取历史库。增量任务都在首次尝试时完成，检查点为 `completed`，分别读取并解析 30 个文件。两种模式都索引了 2,096 个文件、168,372 条引用、167,595 条调用和 80,195 个引用组。
- 每种模式的目标快照均有 314,673 份全文文档，25 张表和 6 个 BM25 查询的摘要与性能报告的基线一致。另行检查的历史快照没有改变。新旧快照合计 628,463 份文档的归属吻合，SQLite 完整性、外键和 FTS5 检查均通过。
- 升级时、回读新快照时和恢复原备份后，每组 6 对查询均返回合计 74 条结果，组内内容及顺序相同。仓库状态为 `fresh`，就绪度检查仍提示 3 个原有降级文件。
- 版本、状态、服务诊断、升级计划和安装预演通过。没有实际安装系统服务。Web 构建、运行时冒烟测试和 Chromium 集成测试通过。本地中英文首页和发布页在 320、390 和 1,366 像素宽度下均通过导航、下载链接与页面宽度检查。

## 检查打包后的文档

独立工具 `tools/self_iteration` 没有随主 crate 发布。第一次检查解包内容时发现，附录 A.13、A.15 和 A.16 的中英文版本共有 8 处链接指向这个目录。改用各报告写入链接时对应的 Git 提交，并逐一核对 GitHub 上的文件摘要。在 `cargo package --locked` 后运行以下检查。

```bash
(cd target/package/relay-knowledge-1.2.2 && python3 tools/docs/check_docs.py --self-test-and-check)
```

## 发布顺序

先向 `main` 推送发布提交，核对 [中文页面](../../../pages/zh/releases/1.2.2.html)和[英文页面](../../../pages/en/releases/1.2.2.html)的部署，再向同一提交推送 `v1.2.2` 标签。发布后核对工作流、GitHub Release、六个平台包和 CLI Skill 的校验和与构建证明、crates.io 安装及 ClawHub 内容。Windows ARM64 采用交叉编译。
