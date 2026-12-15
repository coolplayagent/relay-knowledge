# 1.2.1 增量索引发布验证 2026-12-15

[中文](21-incremental-index-release-2026-12-15.md) | [English](../../en/06-verification/21-incremental-index-release-2026-12-15.md)

## 版本与范围

本次发布包含产品提交 `2ebbd3f6`。增量任务按页校验历史记录，在数据连续时按存储顺序复制，并按文件组织引用。CLI、默认索引策略、已发布索引格式和服务目录保持不变。[配对实验](../05-benchmarks/17-incremental-index-reuse-2026-12-15.md)使用版本号更新前的工作区程序。报告分别记录了项目、生成仓库和引用顺序压力测试的结果。

## 文档和发布输入

[安装入口](../01-user-guide/01-install-and-runtime.md)、[升级与回滚](../03-architecture-specs/19-installation-release-and-upgrade.md)、[中文发布页](../../../pages/zh/releases/1.2.1.html)与[英文发布页](../../../pages/en/releases/1.2.1.html)都说明了降级前如何处理活动任务。文档目录共 240 个 Markdown 文件，其中中文 131 个、英文 108 个、共享索引 1 个。检查范围包括目录导航、链接、锚点、章节编号、命令代码块、英文翻译和 1,000 行上限。

Cargo 清单、锁文件的本地包、CLI Skill 元数据和发布工作流默认输入均对应 1.2.1。标签推送启用正式发布，手动预演关闭发布。可在仓库根目录复查。

```bash
python3 tools/docs/check_docs.py --self-test-and-check
python3 -m unittest discover -s tools/release -p test_release_inputs.py
python3 tools/release/update_skill_metadata_version.py --self-test --check skills/relay-knowledge-cli/SKILL.md 1.2.1
python3 tools/release/check_linux_glibc_compat.py --self-test --verify-workflow .github/workflows/release.yml
GITHUB_EVENT_NAME=workflow_dispatch DRY_RUN_TAG=v1.2.1 python3 tools/release/check_release_inputs.py
cargo package --locked
cargo publish --dry-run --locked
```

## 升级与发布后检查

使用已核对校验和与构建证明的 Linux x64 版 1.2.0，在单库和分片模式分别建立包含 2,093 个文件和 167,860 条引用的项目索引。进程退出后，保留主库及全部分片的备份，用独立副本测试升级。

- 本地 1.2.1 发布构建直接读取了两份历史库。每次增量更新读取和解析 30 个文件，任务成功，检查点已完成。新快照包含 168,372 条引用、167,595 条调用和 314,673 份全文文档，每份文档都有对应归属。逻辑记录和 BM25 结果的摘要与配对实验一致。
- 升级前后、两版读取新快照时、旧版恢复备份后，均比对了定义、引用、调用方、被调用方、符号和混合检索。每组 6 个查询均返回合计 74 条结果，组内顺序和内容一致。SQLite 快速检查通过。项目的 3 个既有降级文件仍然可见。
- Linux 的版本、状态、服务诊断、升级计划和安装预演通过。未实际安装服务。Chromium 在 320、390 和 1,366 像素宽度下核对双语首页和发布页，页面无横向溢出，下载与语言切换链接正确。

先核对 `main` 的 Pages 部署，再推送指向同一提交的 `v1.2.1` 标签。发布后独立检查 GitHub Release、六个平台包、CLI Skill、SHA-256、构建证明、crates.io 和线上双语页面。
