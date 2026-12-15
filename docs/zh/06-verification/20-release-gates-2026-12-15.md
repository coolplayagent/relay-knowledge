# 1.2.0 发布门禁验证 2026-12-15

[中文](20-release-gates-2026-12-15.md) | [English](../../en/06-verification/20-release-gates-2026-12-15.md)

## 验证范围

1.2.0 新增可选的[配对评测工具](../05-benchmarks/16-cli-skill-swebench-ab-evaluation.md)，调整了门禁调度。
[上次正式发布](https://github.com/coolplayagent/relay-knowledge/actions/runs/49447131486)在启动平台构建前用了 15 分 50 秒完成验证。
新流程核对版本、文档、平台策略和 Skill 元数据后，即可并行运行平台构建和 Rust 检查。
比较正式标签运行时，应采用从创建到完成的总耗时并计入排队时间。运行资源和网络延迟会影响结果。

## 本地证据

- Python 3.12 下，评测工具的 152 项离线测试通过，行覆盖率为 92.02%。实装的 SWE-bench 4.1.0 评分器读取了通过和失败两类报告。测试模拟了 Docker 与模型边界，发布门禁不调用付费模型。
- 快速性能套件通过 115 项检查和 29 个用例。1,024 文件样例的冷建耗时为 783 毫秒，初始化增量更新为 756 毫秒。在真实报告副本中分别加入超预算、缺增量指标和缺完成记录三种情况，同一 jq 门禁均拒绝通过。这些数据用于验证本机门禁行为。
- 发布输入测试覆盖正式与预发布标签、手动触发、无效输入、过期或重复的锁文件条目。Rust 集成测试读取实际工作流，核对任务依赖、必需验证步骤及六个平台目标。

## 复核方法

在仓库根目录运行以下发布策略检查。

```bash
python3 -m unittest discover -s tools/release -p test_release_inputs.py
python3 tools/docs/check_docs.py --self-test-and-check
python3 tools/release/check_linux_glibc_compat.py --self-test --verify-workflow .github/workflows/release.yml
cargo test --locked --test relay_knowledge --all-features release_workflow
cargo package --locked
cargo publish --dry-run --locked
```

推送正式标签后，核对六个平台压缩包、CLI Skill、校验和、构建证明、crate 和中英文 Pages 页面是否对应同一提交。
参阅[安装与发布规范](../03-architecture-specs/19-installation-release-and-upgrade.md)及[升级与回滚说明](../../../pages/zh/releases/1.2.0.html)。
