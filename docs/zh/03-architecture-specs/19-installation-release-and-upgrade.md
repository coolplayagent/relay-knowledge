# 安装、发布与升级

[中文](../../zh/03-architecture-specs/19-installation-release-and-upgrade.md) | [English](../../en/03-architecture-specs/19-installation-release-and-upgrade.md)

> 文档版本: 3.19
> 编制日期: 2026-12-16
> 适用范围: 第三卷架构与算法白皮书

## 1. 设计结论

安装和发布是产品架构的一部分。稳定版本必须可验证、可回滚、可卸载、可诊断；二进制安装路径和运行时状态必须分离；后台服务必须交给平台 service manager 管理。

## 2. 发布渠道

- GitHub Releases 发布跨平台预构建压缩包、checksums 和 release notes。
- crates.io 保持 `cargo install relay-knowledge` 可用。
- Homebrew、Scoop、winget 或发行版包应引用同一 release tag 产物，不重建分叉快照。
- Release tag 使用 `vX.Y.Z`、`X.Y.Z` 或 `vX.Y.Z-rc.1` 这类 prerelease 形式；数字版本必须在推送 tag 前与 `Cargo.toml` 和 `Cargo.lock` 保持一致。手动 dry-run dispatch 复用同一版本契约，但不会发布 crates.io 或 GitHub release 产物；workflow 默认 dry-run tag 必须随每次 release 版本提升同步更新。
- v1.1.17 release 将 `Cargo.toml`、`Cargo.lock`、CLI skill metadata 和 release workflow dry-run 默认值统一固定到 `1.1.17`；发布仍由 tag 驱动，只有推送 `v1.1.17` 或 `1.1.17` 到 GitHub 后才会开始。该版本引入 Repository Map v4 recent-only history contract。源码开发版本必须领先于 crates.io stable，禁止未发布行为与不兼容的已发布 binary 共用版本号。
- v1.1.17 同步提供中英文 Pages 发布说明与首页入口。将已审查的发布提交推送到 `main` 触发 Pages，再将指向同一提交的 `v1.1.17` tag 推送到 GitHub 触发 Release。宣布完成前，必须核验两条 Actions、六个平台压缩包、CLI skill 包、checksums、crates.io 版本以及线上发布页面。
- v1.1.18 将 manifest、lock、CLI skill metadata 与 workflow dry-run 默认值同步提升到 `1.1.18`，并新增对应的中英文 Pages 发布说明。将同一已审查提交推送到 `main` 并确认 Pages 成功，再运行 `v1.1.18` dry-run Actions；验证通过后推送指向该提交的 tag，等待 Release、crates.io 与 CLI skill 发布完成。核验六个平台压缩包、checksums、发布说明、两种语言的线上页面和版本链接。schema 9 Maven 投影、Windows 账户 SID 数据目录及降级备份要求见[1.1.18 发布说明](../../../pages/zh/releases/1.1.18.html)。
- v1.1.19 同步 Cargo、CLI skill metadata、workflow 输入和双语 Pages，发布原子地图批处理、研究证据及软件反馈功能。先通过既有本地门禁与 publish dry run，再将同一已审查提交推送至 main 和 v1.1.19 tag；tag workflow 依次验证质量、打包六个平台、发布 crates.io、生成 checksums 与 attestation 后发布 GitHub Release。完成前核验双语线上页面及下载的 Skill 包。升级和回滚须保留私有反馈 journal 与仓库拥有的研究材料，见[1.1.19 发布说明](../../../pages/zh/releases/1.1.19.html)。
- v1.1.20 补丁为 staged delta 准入与队列恢复同步 Cargo、CLI skill metadata、release workflow 输入及双语 Pages。本地门禁通过后，将同一提交推送至 main 和 v1.1.20 tag；Release 验证阶段在正式发布前执行 `cargo publish --dry-run --locked`，本地无法访问 registry 时也保留该门禁。核验 Release、crates.io、六个平台压缩包、CLI skill 包、checksums、attestation 及双语线上页面。不增加 schema migration 或运行时目录。升级须保留持久任务、lease、checkpoint 和重试期限；回滚至 1.1.19 可能再次遇到原准入错误。见[1.1.20 发布说明](../../../pages/zh/releases/1.1.20.html)。
- v1.1.21 为索引任务永久失败恢复、有界 SQLite 影响分析与来源回退路径范围交集同步 Cargo、CLI skill metadata、workflow 输入及双语 Pages。本地门禁通过后，将同一提交推送至 main 和 v1.1.21 tag；Release 在正式发布前保留 package 与 locked publish dry-run 门禁。核验两条 Actions、crates.io、六个平台压缩包、CLI skill 包、checksums、attestation 及双语线上页面。不增加 schema migration 或运行时目录。保留终态任务与 checkpoint 历史；在新提交中修复超大来源文件，不通过 reset 复活 dead letter。见[1.1.21 发布说明](../../../pages/zh/releases/1.1.21.html)。
- v1.1.22 为代理兼容与有界健康诊断同步 Cargo、CLI skill metadata、workflow 输入及双语 Pages。本地门禁通过后，将审查后的提交推送至 main，确认 Pages 成功，再推送指向同一提交的 v1.1.22 tag；Release 保留 package 与 locked publish dry-run 门禁。核验两条 Actions、crates.io、六个平台压缩包、CLI skill 包、checksums、attestation 及双语线上页面。不增加 schema migration 或运行时目录。发布前预览双语桌面与移动页面，长配置标识在正文中换行，不撑宽页面。保留运行时状态，更改健康预算后重启托管服务，回滚前恢复完整 HTTP(S) 代理 URL。见[1.1.22 发布说明](../../../pages/zh/releases/1.1.22.html)。
- v1.1.23 同步 Cargo、CLI Skill 元数据、工作流默认输入和双语发布页。先完成本地质量检查和发布预演，再推送至 `main`。确认 Pages 成功后，向同一提交推送 `v1.1.23` 标签。核对六个平台的压缩包、Skill、校验和、构建证明、crates.io 和两个语言版本的线上页面。Apple Silicon 使用 `macos-15`，Intel 使用 `macos-15-intel`。锁文件将已撤回的 `pin-project-lite` 0.2.17 更新至 0.2.19。`Cargo.lock` 还将 `rustls` 从 0.23.45 更新至 0.23.46。浏览器测试环境的 `uv.lock` 将 `certifi` 从 2026.4.22 更新至 2026.11.20。升级涉及可空的 `okf_projection_v1` 列和 `call-sites-v6` 事实版本。备份、重建与回滚见[1.1.23 发布说明](../../../pages/zh/releases/1.1.23.html)。
- [1.2.0 发布版](../../../pages/zh/releases/1.2.0.html)在源码中新增可选的 [CLI Skill 配对评测工具](../05-benchmarks/16-cli-skill-swebench-ab-evaluation.md)，与 CLI 和系统服务分开运行。从 1.1.23 升级时数据库结构、事实版本、目录、服务定义和卸载方式保持不变。请同时备份数据库及全部分片，重启托管服务后核对目标提交。回滚时停止写入，恢复原程序和对应备份。新评测请使用单独的输出目录。
- 发布预检核对请求标签、Cargo 清单与锁文件中唯一的本地包，再校验文档、Linux ABI 策略和 CLI Skill 元数据。手动触发时从环境变量读取标签，禁止发布，默认标签随 Cargo 版本更新。本地锁定发布预演和 Pages 部署通过后，可在已验证的 main 提交上直接推送匹配的版本标签。
- 预检通过后，Rust 验证与六个平台构建并行执行。验证保留格式、锁定 Clippy、所有目标的测试、锁定打包、一次 `cargo publish --dry-run --locked` 和工作区检查。Linux 与 Windows x64 产物用于生成 CLI Skill 包。正式版必须等待验证、构建和 Skill 打包全部成功，才能发布 crate。正式版的 GitHub 发布要求 crate 发布成功，仅预发布标签可跳过 crate。ClawHub 在 GitHub 发布成功后执行。详见[验证记录](../06-verification/20-release-gates-2026-12-15.md)。
- 1.2.0 的 Pages 工作流为每次运行尝试分配独立的产物名称。上传和部署使用同一名称，部署前以只读权限查询本次运行的产物，要求名称唯一、ID 与上传输出相符且未过期。元数据暂时不可见时最多查询五次，每次限时十秒，退避累计十五秒。验证失败应修复问题后重试，保留旧尝试的产物。
- [1.2.2 发布版](../../../pages/zh/releases/1.2.2.html)加快了大字段复制和引用分组重建。按[发布验证记录](../06-verification/22-index-upgrade-2026-12-16.md)核对 Cargo、CLI Skill 和工作流输入。将发布提交推送到 `main` 并核对双语 Pages 后，向同一提交推送 `v1.2.2` 标签。验证六个平台包与 Skill 的校验和及构建证明、crates.io 安装和线上发布说明。
- 从 1.2.1 升级可直接使用已发布索引，并能接管原有的逻辑键游标。数据库结构、服务、运行时目录和卸载流程均保持不变。
- 回退到 1.2.1 前，先停止接收新任务，用当前版本完成正在复制功能开关、复制代码块或重建引用分组的任务，并留存一致性备份。核对 `task.state=succeeded`、`checkpoint.state=completed` 和预期提交的 `repo status`。只检查进程退出码可能漏掉失败。
- 如果 1.2.1 已接管新游标，任务会以 `checkpoint_invariant` 进入 `dead_letter`。上一次发布的作用域仍在，仓库可能标为过期。此时应停止写入，保留故障副本，在隔离目录恢复接管前的一致性备份，用支持该游标的版本完成任务并复核结果。直接重试或切换为全量索引可能仍遇到旧任务和检查点。
- [1.2.1 发布版](../../../pages/zh/releases/1.2.1.html)加快了历史复制与派生索引重建。沿用 1.2.0 的已发布索引、数据库结构、运行时目录、服务定义和卸载方式。降级前用当前版本完成或取消仍在使用临时游标的任务。先向 `main` 推送[已验证的发布提交](../06-verification/21-incremental-index-release-2026-12-15.md)，核对双语 Pages 后，再向同一提交推送 `v1.2.1` 标签。核验六个平台包和 Skill 的校验和及构建证明、crates.io 版本和 GitHub 发布说明。
- Release verify 的单元及集成测试仍覆盖全部 target 和 feature；测试编译限制为一个 Cargo job，并禁用测试二进制的调试信息，以控制大型 crate 在 hosted runner 上的编译峰值内存。该设置不跳过测试、不更改断言或产品 release 构建。
- macOS x64 release job 必须使用仍可用的 Intel runner label，例如 `macos-15-intel`，不能继续依赖已退休的 `macos-13` 镜像。Artifact upload/download 和 attestation action 必须保持在兼容 Node 24 的版本，确保 GitHub-hosted runner runtime 迁移后 release workflow 仍可运行。
- 仓库 Pages 站点必须由管理员一次性启用并设置 `build_type=workflow`。Pages workflow 使用兼容 Node 24 的 `configure-pages`、`upload-pages-artifact` 与 `deploy-pages` release，不得让权限受限的 `GITHUB_TOKEN` 在每次 push 时重复创建或启用站点。上传前必须从 `Cargo.toml` 推导当前 package version，并要求中英文 release page、首页入口、GitHub Release 链接和 crates.io 链接一致；页面仍停留在旧版本或只更新一种语言时必须拒绝部署，不能静默发布过期内容。
- Linux GNU release job 必须在架构匹配的 GitHub-hosted runner 上，分别使用固定 digest 的 manylinux 2.28 x64 与 ARM64 容器原生构建 `x86_64-unknown-linux-gnu` 和 `aarch64-unknown-linux-gnu` 产物。容器必须在构建前断言实际 glibc 为 2.28，并在容器内启动新 binary；如果产出的 ELF 需要任何高于 2.28 的 `GLIBC_*` 符号，release 必须失败。CLI skill 内置的 Linux x64 asset 打包后也必须通过同一 ABI 检查。
- OpenTelemetry 依赖构成一个发版兼容族：`opentelemetry`、`opentelemetry_sdk` 与 `opentelemetry-otlp` 使用相同 minor 版本，`tracing-opentelemetry` 使用对应的集成版本。依赖自动化必须整体升级并验证该兼容族；发版候选不能同时包含多条 OpenTelemetry core 或 SDK major/minor 版本线。当前安全基线为 `opentelemetry_sdk` 0.32.1；它按照 GHSA-w9wp-h8wv-79jx / CVE-2026-48504 拒绝超过 8,192 byte 的 W3C Baggage，并最多解析 64 个 list member。
- XML parser 的安全基线为 `quick-xml` 0.41.0；它按 RUSTSEC-2026-0194 与 RUSTSEC-2026-0195 将重复属性检查保持为线性复杂度，并限制每个元素的 namespace declaration 数量。Informational unsoundness warning 如果已有补丁，必须升级 lockfile，不能直接忽略。
- Release archive attestation 使用生成的 `checksums.txt` 作为 subject manifest，使 GitHub artifact attestation 覆盖用户本地校验的同一批 archive digest。
- CLI 新版本发现使用可配置双源：GitHub Releases 和 crates.io。检测必须走 `env`、`paths`、`net::http` 边界，继承代理、TLS、timeout 和 runtime cache 策略；普通命令只能提示稳定新版，不能静默替换二进制。
- GitHub Releases 包含从 `skills/relay-knowledge-cli` 构建的 `relay-knowledge-cli-skill-<tag>.tar.gz` skill 产物；其版本跟随 `Cargo.toml`，并会以数字 semver 写入生成后的 `SKILL.md` metadata。GitHub Release 产物包含根目录 `README.md`，并在 `assets/` 下内置 Linux x64 和 Windows x64 二进制，要求 agent 在匹配平台的内置二进制通过 `version --format json` 校验时优先使用它。只有内置二进制不可用、宿主 Linux glibc 低于内置 asset baseline，或用户明确要求系统安装版本时，agent 才回退到 `PATH`。配置 `CLAWHUB_TOKEN` 时，workflow 会向 ClawHub 发布相同版本的指令与 references，但不嵌入二进制，因为 ClawHub 要求单文件小于 10 MB；缺少 asset 时会按既有路径解析已校验的 GitHub Release 或 crates.io 安装。该 skill-over-CLI 产物与 MCP 协议打包分离。
- 发布流程检查 Skill 源码中的快照与图谱指南 `references/evidence-workflows.md` 非空，并确认归档中含有该文件。Skill 产物还包含 Draft 2020-12 的 `knowledge-map.schema.json`、`codespec-map.schema.json`、`business-glossary.schema.json`。Metadata gate 解析全部三个 schema，保护 Knowledge Map v4 的 map/shard/redirect branch 与 recent-history bounds、CodeSpec 强类型目录根、Business Glossary v1 bounds、代表性正反例和未知字段兼容策略。GitHub Release archive 必须显式包含全部 schema。基于目录的 ClawHub 发布自动包含相同 reference。Schema 接受不能替代 `map validate`，也不授权直接编辑生成 artifact。

Knowledge Map schema rollout 受 release gate 约束。PR CI 同时使用当前源码 binary 与 crates.io 最新 stable binary 校验仓库 map，并把完整结果发布为 artifact。低于 `1.1.17` 的 stable reader 无法读取可见的 v4 CodeSpec 与 Knowledge map 且源码版本更高时记录为 `staged_pending_reader_release`；源码与 stable 同版本不兼容时以 `incompatible_same_version` 硬失败。stable 达到 `1.1.17` 后，任何不兼容都必须使门禁失败。后续 writer schema 只有在上一 stable reader 已能接受时才可成为默认格式。该门禁只诊断，不会重写仓库 map，也不会静默升级已安装 binary。

Repository Map v4 使用可见的 `codespec/` 与 `knowledge/` 根目录，每张 map 的根文件只保存 `omitted_through` checkpoint 与最近 16 条历史。reader release 必须先于 writer migration release。迁移最后发布 `knowledge/knowledge-map.yaml`，随后在 `.knowledge/knowledge-map.yaml` 写入 v4 redirect，使旧 reader 明确失败。不再保留 repository map history 目录或数据级 rollback 命令；更早审计与恢复依赖 Git 或仓库备份。仓库 `docs/` 内容不会自动移动，卸载也不得删除任一仓库拥有的 map 目录。

forward migration 在复制任一 legacy artifact 前，会以 no-follow 方式读取 live root，并按 legacy policy 完整验证其 graph；raw redirect、任一引用 artifact 腐坏、tree directory/entry symlink、不安全 destination 或 immutable target 冲突都会在 visible root 发布前 fail closed。引用的 archive chain 必须在 v4 publication 前完成校验。writer 随后按需再次发布相同 v4 root，保证 current 与 `.previous` reader root 都不再引用 archive；只有此后才能退役 history 文件。cleanup 限定在 owned contract directory，只接受名称严格匹配的普通 archive/index 文件以及自有 reader-grace marker，并在删除任何 archive 前启动 60 秒 grace，让已经观察到上一版 root 的 reader 完成读取；此后每次最多删除 1,024 项。若仍有剩余，已提交的 map mutation 仍返回成功，同时发出可观测的 cleanup-pending warning，由下一次 `map init` 续跑，`map validate` 在清理完成前保持 invalid。未知 entry、directory、link 或路径逃逸一律 fail closed 且不得删除；如果它们是在 root 持久发布后发现，则报告为 post-commit maintenance state，不得反向把已提交 mutation 报为失败。只有 legacy live root 不存在或已成为受支持 redirect 时，才能清理 legacy namespace history；仍然存活的 legacy manifest 所可能引用的全部 archive 必须保留。grace 期间或批次间崩溃仍保留有效 v4 root，重试可以幂等续跑；topic-shard GC 继续保留 current 与 reader-fallback root 引用。

v4 迁移不提供数据级 rollback surface。仓库自有 map 内容通过 Git 或 operator backup 恢复；binary 回滚前必须先恢复迁移前 map snapshot，再启动旧 writer。redirect recovery 继续保持 crash-safe，并在替换 legacy root 前从保留 map route 解析 glossary URI。legacy root 的 business route 可使用历史 `.knowledge/business-glossary.yaml` URI 或 canonical `knowledge/glossary/business-glossary.yaml` URI。每个当前 Knowledge Map mutation 都先取得 legacy lock、再取得 current lock，并把 legacy lock 持有到最终 legacy-state probe 与 publication 完成，避免 legacy writer 创建第二个可写 root。目录 mutation 对 legacy snapshot 做 preflight，并在迁移出的 v4 snapshot 中修复 reserved repository route。

Repository Map 是仓库拥有的版本化 contract，不是平台 runtime state。writer 使用被忽略且带 marker 的 OS advisory-lock inode 与唯一 prepared 名称；no-follow reopen 会拒绝 symlink、reparse point 与非普通文件。crash residue 扫描有界，保留活跃或未知 entry，也不会抢占旧 writer 可能持有的无 marker lock。升级前先停止旧 writer，并提交或备份完整 map contract。v4 迁移只删除经过校验的生成式 history archive/index 文件，不删除 authored document、仍被 reader root 引用的 topic shard 或其他仓库内容。卸载 binary 或 service 不会删除仓库拥有的 map 内容。

带 archive chain 的 legacy v2/v3 root 在完成校验与 forward migration 前仍可读取。`map validate` 严格只读，会报告损坏 chain 或缺失 legacy index，不改变磁盘状态。`map init` 或 `map migrate --type knowledge --to-v4` 在 repository writer lock 下校验引用的 legacy chain、发布 v4，并执行上述有界 cleanup。v4 不再创建 archive 或 index node。省略 `map history --from` 时从最早保留条目开始；显式请求 `omitted_through` 及以前版本会返回历史不可用错误。长期审计保留是明确的 Git/backup 责任，不再由产品无限增长存储承担。

升级后可运行 `map init` 续跑过期 topic-shard 清理，无需制造内容更新或新增 history。仍被恢复根引用的分片保留；退役后的 60 秒内不删除，每次最多处理 1,024 个未引用普通分片，后续 init 继续。相同字段的 source update 不再消耗 source/map version 或写入新分片，必要的 legacy 迁移仍执行。本优化不改变 schema 或 SQLite 布局，不要求数据库重建；卸载与回滚的 Git/backup 边界不变。

## 3. 安装体验

Installer 或安装脚本支持：版本选择、安装目录选择、dry run、校验和验证、service definition 生成、失败回滚和 uninstall plan。默认不会把数据写入 release 解压目录。

服务化部署安装体验必须显式说明拓扑：`embedded_cli` 不安装常驻服务，`resident_single_process` 安装一个平台 service，`resident_partitioned_sqlite` 还要把 shard 目录纳入备份/迁移/卸载确认。`service plan install|upgrade|rollback|uninstall --format json` 必须在 `runtime_state_paths`、`lifecycle_steps`、`rollback_steps`、`permission_requirements` 和 `warnings` 中列出主库、配置/状态/日志/缓存路径、service definition 路径、service 名称、权限要求、失败回滚计划，以及 partitioned 模式下的 shard 目录覆盖要求。`service lifecycle <action> --dry-run` 是默认可审计输出；只有显式传入 `--execute` 才能写 service definition、checkpoint 或安装目录，并调用 systemd、launchd 或 Windows Service 命令。未来 `split_worker_preview` 必须分别生成控制服务和 worker 服务定义并说明每个进程的权限、环境变量、日志和 shutdown 行为。

安装的常驻服务还必须显式说明 commit-loop policy。`RELAY_KNOWLEDGE_WATCHER_ENABLED` 同时控制源码监听和 Git HEAD reconciliation；`RELAY_KNOWLEDGE_WATCHER_COMMIT_RECONCILE_INTERVAL_MS` 默认为 `5000`。service definition、lifecycle plan 与 doctor output 必须保留或解释这些值，不能把只对安装 shell 生效的 export 当作安装配置。reconciler 在平台 service manager 下执行受界周期检查并提交 durable code-index task；installer 不得额外安装仓库专用 Git hook 或 unmanaged polling process。

Web Knowledge Map 请求必须显式指定已注册仓库。安装后的服务从托管仓库状态解析该身份，绝不把进程工作目录当作隐式仓库。从早期 cwd 绑定行为升级时，需要先注册 Web workspace 将查询的每个仓库；无需移动仓库文件，rollback 只恢复旧版选择行为。

包含 Web 静态资源的发行包必须把 Software 页面与同 tag 的 schema-version-6 binary 一起发布，不能把新前端与旧 software API 混装。页面只列出已有完成 scope 的托管仓库，不新增运行目录、credential 或后台进程；升级后在 projection 重建完成前会如实显示 stale/degraded，binary-only rollback 可恢复旧前端但不会逆转已经完成的新 projection migration。

实现必须通过明确所有权保持该合同可审计：生命周期步骤策略留在 `application::service::lifecycle_plan`，服务定义渲染、平台权限以及 systemd/launchd/Windows Service 命令统一放在 `lifecycle_plan::platform_service`。CLI 与 resident-service bootstrap 只捕获一次当前 executable path，并通过 typed `ProcessRuntimeConfig` 注入；preflight、copy、upgrade、rollback 与 checkpoint recovery 必须复用该值，不能重新查找进程状态。修改任一边界都必须维持所有支持平台一致的 dry-run 计划与执行合同。

精确代码源码兜底由产品内部实现，运行时不能依赖 `rg`。面向 agent 的 setup 说明可以提到使用有界 `rg` 或 `grep -RIn` 做人工检查工具，但安装器不能把递归 grep 作为 service 依赖，也不能把它当成已索引查询行为的替代品。

## 4. 运行时状态

Windows 新安装的数据目录为 `D:\relay-knowledge\users\<user-sid>\data`，
主库为 `relay-knowledge.sqlite`，分片位于 `stores/repositories/`。
SID 通过安全的 WinSafe advapi 包装直接调用 `OpenProcessToken` / `GetTokenInformation`，
无需脚本引擎；迁移用户配置目录或修改 LocalAppData 不会改变账户存储标识。paths 边界通过 OS `GetSystemDirectoryW` API（兼容 MSRV 的 WinSafe kernel
包装）定位 PowerShell，不依赖 SystemRoot 或 PATH。子进程仅保留从 OS 派生的 SystemRoot/WINDIR
和系统模块目录，不继承模块/CLR profiler 注入设置。非交互命令使用
每进程 10 秒超时和 4096 字节输出上限；超时或取消会终止子进程，不回退到环境变量或账户名称。
其他 Windows 运行时目录
继续使用 AppData/TEMP；Linux、macOS 的默认规则不变。数据目录优先级固定为
`RELAY_KNOWLEDGE_DATA_DIR` > `RELAY_KNOWLEDGE_HOME/data` > 已有 Windows LocalAppData 数据目录 >
新平台默认值，环境变量必须是非空绝对目录且不含 `..`。新安装需要可写的 D 盘目录或显式覆盖。
`RuntimePaths::resolve` 在 Windows 上要求显式 data/home 覆盖；应用启动使用 `resolve_for_runtime`，最多执行两次
异步 metadata 探测，每次在当前二进制的可终止原生子进程内执行，超时上限 5 秒。
内部 `--internal-windows-storage-probe` 模式仅调用 `GetFileAttributesW`，在 CLI 配置和存储启动前退出；
子进程不继承环境，只接受一个有界路径并返回有界输出。CLI 启动时固定注册自身绝对路径；
嵌入式库宿主须先通过 `paths::initialize_windows_probe_executable` 注册已安装的 CLI，避免递归启动任意宿主程序。旧目录发现和生命周期存在性探测均不依赖 PowerShell。
文件系统 I/O 不进入 Tokio blocking pool，因此离线或挂起的 LocalAppData 不会留下阻止
runtime 退出的后台文件探测。显式 data/home 覆盖不做目录发现。
旧目录缺失时选择新默认值；已有旧目录或符号链接继续被选中。非目录路径、探测错误和超时
必须显式失败。旧目录与新目录同时存在时要求显式数据覆盖，不推测哪一份是权威。
路径解析期间不会打开数据库或搬迁数据。

此默认值变化不修改 SQLite schema，也不会自动迁移旧的
`%LOCALAPPDATA%\relay-knowledge\data`。升级会自动保留存在的旧目录，让 CLI/Web 与已固定旧路径的服务保持一致。
选择搬迁时必须先停止服务及所有 writer，备份并整体复制主库、WAL/SHM 和全部仓库分片，
保留旧副本。服务定义必须保存解析后的数据目录；已有服务不能仅依靠安装终端的环境变量
变更目录，需刷新并应用生命周期计划。回滚应显式选择原数据目录并遵守数据库备份合同，
卸载仍默认保留数据。路径 UT 覆盖 Windows 主库/分片隔离、稳定账户 SID、环境覆盖优先级、
旧目录保留、冲突目录和探测错误。集成测试验证环境覆盖后的 CLI 跨进程持久化，并在两种存储拓扑下
通过升级后的 CLI/Web 配置重新打开含有实际图谱数据的旧库。
原生 ACL 夹具恢复权限时，将保存的 access 描述符导入新的 FileSecurity 对象，
明确标记 access 部分已修改再写回；仅传回读取的对象不会恢复注入前的 ACL，
依据 [.NET Framework 的持久化规则](https://github.com/microsoft/referencesource/blob/main/mscorlib/system/security/accesscontrol/filesecurity.cs)。
`windows-storage` PR job 在 Windows 上执行 PowerShell ACL、Rust UT 和旧 SQLite 升级集成测试，
覆盖私有目录和文件继承、校验前后落盘 ACL 保持不变、已有目录及父目录宽松 ACL、junction 拒绝、稳定 SID 和已有图谱。
Windows UT 还覆盖伪造 SystemRoot、模块/profiler 环境和只读校验不创建目录；存储工厂与服务测试
证明策略失败先于 SQLite 打开，且数据路径不可用时仍能生成生命周期计划。
生命周期预检测试覆盖安装/升级/回滚执行前拒绝，以及 dry-run/卸载跳过预检；测试清空外部
执行步骤，避免回归时修改真实服务。
服务路径测试验证显式 DATA/HOME 重载保留原 SID 策略。Windows ACL 测试仅在测试作用域
替换令牌和管理员角色查询来覆盖授权分支，其余 ACL、owner 和 junction 检查均读取真实文件系统；
验证安全目录可访问、权限改动和 junction 在新启动校验时被拒绝。Linux UT 验证子进程失败、
输出限制、超时和取消，不模拟 Windows 账户令牌。新增回归覆盖只读诊断不授权首次打开、
服务计划/执行拒绝拓扑冲突、服务定义固定拓扑、Windows 探测超时后 runtime 能及时退出、
保留显式 ACL 的搬入数据库及恢复文件、文件符号链接、分片 junction 和树深度上限。
新增原生回归逐一移除账户、SYSTEM、Administrators 授权，并向目录与文件加入主体及 Everyone 拒绝规则，
验证拒绝且不修复 ACL。撤销授权的夹具重建显式测试 ACE，因为 [`PurgeAccessRules` 会保留继承 ACE](https://github.com/microsoft/referencesource/blob/main/mscorlib/system/security/accesscontrol/acl.cs#L2674)；
测试先重读落盘 DACL，确认授权已撤销或 deny 已写入，再检查产品校验器。
健康回归确保不会再次扫描全树；拓扑回归重定向后续路径，验证仍通过保留句柄读取原库。

路径解析仅保留 SID 策略，不创建目录。工厂通过异步互斥锁串行执行首次 ACL 校验；
只读诊断不能授权后续 SQLite 打开，每次工厂打开都会重新校验。成功打开后，工厂保留真实的
只读 control 连接供 topology 查询复用，不把历史权限结果用于授权新的路径打开。冷 topology 查询
仍在每次新建连接前检查 control 文件、恢复文件和父目录；这类打开遇到受管理的主库缺失时明确报错。
定向检查不扫描无关分片。SQLite 工厂在实际打开存储前创建 SID 目录及其 `data`
子目录，并原子设置创建账户、LocalSystem 或代管的 Administrators 组为 owner 及受保护 DACL，
仅授予目录所标识的账户、SYSTEM、Administrators 可继承的完全控制。已有私有目录和文件
必须为这三类主体分别保留完整授权，目录同时包含文件和目录继承标志。拒绝任何 deny ACE
（包括组拒绝）及适用于父目录的 deny ACE，避免猜测组成员关系导致误判。已有目录必须满足同一 ACL 合同，
存储边界不会自动修复宽松 ACL。只读存储诊断仅校验已有目录，不创建目录。自卷根逐级检查最多 32 个父目录，拒绝重解析点、不可信 owner，
以及允许其他账户删除、修改属性、修改权限或夺取所有权的 ACL；卷级父目录可允许创建子目录，
应用拥有的两级共享父目录只向普通账户授予读取和遍历权限，防止 SID 目录抢占。已有数据库、WAL/SHM/journal、仓库分片及所有后代目录也必须
验证 owner、ACL 和重解析点，不能因父目录私有而信任保留宽松 ACL 的搬入文件。
初次校验按需枚举，最多 65,536 个条目、32 层，且受同一子进程 10 秒超时约束；
超过任一限制都明确失败。每个分片首次打开还会在现有 blocking worker 中通过有界异步
子进程检查具体路径、父目录和 sidecar，由独立的 `catalog::store_access` 模块负责，
缓存句柄不重复启动校验，安全检查期间不持有共享 cache 锁。同步分片入口先以 open-or-create 策略校验 control 路径，再创建目录、打开 SQLite 和迁移 schema。新建分片诊断连接前
在完整图谱诊断中统一批量校验数据树。有界健康检查（默认 500ms，可由 `RELAY_KNOWLEDGE_HEALTH_STORAGE_BUDGET_MS` 配置）改用保留的 control 连接池及已校验分片句柄，
为已打开的分片保留 WAL 汇总、维护状态和仓库统计，不在每次轮询时扫描全树。
任何 active 分片尚无缓存句柄时，健康检查返回 stale、unhealthy 的 `storage_cold` 状态，
不启动 ACL 校验、可写打开或完整图谱诊断回退。业务请求负责校验和打开冷分片，
重复健康探针不会预热；只读缺失分片清单通过 status/doctor 查询。发布围栏首次 `ATTACH`
还会在附加前独立校验 control 文件、sidecar 和父目录，后续变更复用已经附加的句柄。
所有新建 catalog 读写连接也会从路径恢复保留 SID 策略，并在打开前重新检查数据库、sidecar
及父目录。仓库导入 ATTACH 使用同一 worker 校验边界；完整诊断使用请求内批量校验。
它从保留的 control 句柄读取 active 清单，在文件系统操作前检查最多 1,024 个分片的上限，
超限明确失败。worker 获准后仅校验整树一次，随后在该 worker 内逐个只读打开分片，
不会为每个分片再启动 PowerShell。受管理路径仍执行完整 ACL 检查，LocalSystem 的旧目录/
自定义路径执行有界重解析点检查；结果不授权其他请求或可写打开。缺失分片保留独立错误
且不创建数据库；取消请求会终止权限子进程或在下一分片前停止，每次仅持有一个 SQLite
读取连接。工厂的冷 topology 读取保留
可取消的异步预检，之后直接进入只读打开 worker，避免在 worker 内再次启动权限子进程。
路径解析最多 4096 字节，权限检查仍由有界子进程执行。保留连接不授权后续路径重开，
健康检查继续只使用缓存句柄。同步入口无需外部 Tokio runtime：有作用域的安全校验线程
拥有独立的 current-thread runtime，并在返回前 join；最多允许一个此类线程/子进程，
使用条件变量最多容纳 16 个等待者，等待上限 11 秒；普通并发等待前一个检查完成，
仅队列溢出或准入超时返回可见的 `Busy`。这些入口仍是阻塞 API，异步应用使用工厂和
SQLite worker 边界；冷 topology 诊断保留可取消的异步预检，健康检查不用同步校验线程预热分片。只读检查不创建目录，也不自动修复 ACL。缺少或不安全的 D: 会明确报错，缺失的共享 `relay-knowledge`、`users` 目录需要管理员首次配置：创建时原子设置
Administrators owner 和受保护 DACL，SYSTEM/Administrators 完全控制，Authenticated Users
仅在共享目录本身具有读取和遍历权限。已有共享根若由普通用户拥有、继承 ACL 或授予普通
账户创建/写入权限则拒绝，不自动修复。每个 SID 目录需提权管理员或 LocalSystem 首次配置，
普通账户随后使用已有私有目录，不能创建兄弟目录。提权管理员可以校验或代为配置其他
安装者的 SID 路径，新目录由 Administrators 组拥有，原账户仍保留完全控制；其他普通账户
无权代管。卷根和其他父目录也必须满足共享信任策略。
也可通过环境变量显式选择私有目录。自动路径要求 Windows PowerShell 5.1
及支持 ACL 的本地卷。保留的旧库及保留 SID 布局之外的显式 HOME/DATA 继续由操作者管理 ACL，
但 Windows 服务预检仍检查这些路径、所有父目录及 SQLite 恢复文件的重解析点，不改写 ACL。
LocalSystem 在启动以及新建 catalog/import/diagnostic 打开前重复检查，防止安装后将旧目录
替换成 junction 绕过服务准入。用户态旧目录发现仍可保留目录链接；服务检查需要 Windows
PowerShell 5.1，使用同一有界子进程超时。SID 策略恢复前拒绝 Win32 尾部点/空格、父路径遍历、
设备命名空间以及保留 D: 根的短文件名别名。也拒绝 UNC、管理共享、扩展 UNC 和卷 GUID 根，
Windows 存储必须使用本地盘符绝对路径。
`D:\relay-knowledge\users\<user-sid>\data` 布局始终恢复目录中原账户的 SID 策略，
包括服务定义固定的显式路径。每个新服务进程在打开 SQLite 前重新检查 ACL 和重解析点，
生命周期预检不能代替启动校验。该存储边界允许原账户、LocalSystem 或提权管理员；LocalSystem
创建缺失私有目录时以自身为 owner，仍授予原账户、SYSTEM、Administrators 权限。
卸载和回滚不迁移 ACL。
实际执行安装、升级或回滚前，生命周期边界也会创建或校验受管理的 SID 数据目录，确保服务将目录
固定为显式覆盖并以 LocalSystem 启动前，目录已具有私有权限。计划会提示这项预检，失败时
不执行服务管理步骤；该预检不创建 SQLite 数据库，dry-run 和卸载跳过它。
Windows 升级或显式回滚停止现有服务前，还会读取旧安装定义或检查点中的定义
（最多 64 KiB、XML 深度 32，只允许一个 service 根，拒绝额外根及根外非空白文本、DTD
和重复存储设置），按 DATA_DIR 优先于 HOME
解析其固定路径并只读校验。即使当前运行时选择另一目录，旧库缺失、SID ACL 不安全
或存在 junction 都会在修改服务之前失败。旧定义必须固定存储路径；预检不补建回滚库，
数据库路径必须是普通文件，目录及 reparse/symlink 条目在预检时拒绝；启动时仍会重新校验。
Linux/macOS 执行安装、升级或回滚时也会拒绝数据目录或任一父路径为文件的配置，在任何
生命周期修改步骤前失败。dry-run 和卸载保持无需存储，缺失目录仍可在后续正常配置。原生 Windows CI 同时执行旧定义解析和检查点存储预检回归，
实际验证 Windows 盘符、SID 策略恢复、跨主体共享 owner 稳定性、路径别名拒绝、
同步入口不依赖外部 runtime、首次 control 打开前的校验、并发准入的队列和超时边界，
以及安装后旧目录被替换成链接的拒绝行为。批量诊断回归覆盖只读容量、取消、保留
control 句柄的清单读取，以及独立的缺失分片错误。原生 ACL 回归从保存的
SDDL 恢复一次性夹具，并回读比较实际权限和保护属性，兼容 Windows 对 SDDL 控制标志的规范化，
避免注入的权限污染后续用例。公开的 `KnowledgeStoreFactory::validate_lifecycle_storage` 为不含
catalog 的工厂提供默认空实现，保持源码兼容；SQLite 覆盖该方法执行权限和 catalog 检查。
生命周期计划及执行会只读检查已有 control catalog，不初始化图存储或 schema。
已有 active partitioned catalog 却选择 single_sqlite 时，在渲染计划或执行服务步骤前报错，
要求设置 `RELAY_KNOWLEDGE_STORAGE_TOPOLOGY=partitioned_sqlite`。数据库路径缺失时仍可
规划或卸载且不创建目录；已有 catalog 无法安全检查时明确失败。未打开存储时计划 metadata
使用图版本 0。systemd、launchd 和 Windows 服务定义同时固定数据路径及存储拓扑，
避免新服务进程丢失安装终端选择的拓扑。
实现依据微软的 [SID 合同](https://learn.microsoft.com/en-us/windows-server/identity/ad-ds/manage/understand-security-identifiers)
[系统目录查询](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/nf-sysinfoapi-getsystemdirectoryw)
[带安全描述符的目录创建](https://learn.microsoft.com/en-us/dotnet/api/system.io.directoryinfo.create?view=netframework-4.8.1)、
[文件 ACL 检查](https://learn.microsoft.com/en-us/dotnet/api/system.io.fileinfo.getaccesscontrol?view=netframework-4.8.1)
和[链接属性行为](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getfileattributesa)。

配置、数据库、索引、日志、缓存、临时文件和 dead-letter 数据写入 `paths` 管理的平台目录。升级时必须保留 runtime state，并显式执行 schema/index migration。早期数据库的 `code_repository_schema_migrations` 可能只有 `name` 列；schema 初始化必须先幂等增加 `applied_at_ms INTEGER NOT NULL DEFAULT 0`，再运行任何会写 capability marker 的 retention、search-owner 或其他迁移，不能要求 operator 重建数据库或手工补列。
Code-search ownership v2 升级不会在同步 database open 期间重写 legacy FTS 数据。Startup 安装 non-replacing writer 与 exact metadata serving gate，以 `search-owner-v2-writer-and-serving-gate` 一次性把既有 scope 及其 active repository 标 stale，并把 source-scope identity 推进到 `search-owner-v2` fact component。该 marker 只证明 writer 与 serving boundary 已安装，不认证旧 FTS row 或 imported FTS row。每个 FTS `MATCH` read 都要求 metadata ownership 的 rowid/scope/kind/record/path 精确匹配；随后由普通 durable full-index task 复用既有 lease、checkpoint 与 publication fence 替换 stale scope。Database import 只有在 attached source 具有该 marker、完整 search/metadata schema shape、每个 indexed metadata row 都按 rowid 与完整 identity JOIN 到一个 FTS row，并且 fact-versioned Git scope 的 identity 与 imported repository、tree、filters 和当前 fact version 匹配时，才能保留 search freshness。Import 与 incremental clone 以 indexed metadata owner 表为枚举权威，只复制这些 JOIN row；绝不通过 FTS 的 `UNINDEXED` scope/kind 列做反向 COUNT。没有 metadata 的 raw FTS row 不复制、不服务，并保留给受界 `search_orphans` GC。Metadata-side orphan、duplicate owner identity 或 affected-count mismatch 必须让 repository metadata、facts、已复制 search row 与 scope publication 一起回滚。缺少该 capability 的 legacy import 可以保留 base facts 以便恢复，但不得复制 search row，并且必须用 full-reindex 原因持久化为 stale；owner exact 但 fact-version identity 过旧的 import 同样必须显式 stale。Manual/custom 非 fact scope 继续遵守既有兼容合同。Upgrade 与 doctor output 不能仅因 database open、marker 创建或 base-fact import 完成就把 search ownership 报告为 fresh。

Framework graph support 是增量 derived-state migration。Schema initialization 会幂等创建 framework-node/framework-edge table 及其受界 lookup index，然后记录 `framework-graph-reindex-v1` 并把 capability 之前的 code scope 及 active repository 标为 stale。Database open 不会从 legacy chunk 同步合成 Angular/Vue fact。在要求 fresh `repo framework`、Web framework-graph 或 `relay_code_framework` 结果前，operator 必须执行普通 durable full `repo index`；既有 lease、checkpoint、retry 与 publication fence 仍是权威边界。只有 source schema 包含这些 table/index 且携带该 migration capability 时，import 才保留 framework freshness；否则 imported base fact 可保留，但 scope 必须显式 stale。Binary-only rollback 可保留这些增量 table；精确回滚则恢复升级前事务一致的 database 与 shard 集合。
Partitioned incremental-base handoff 会在 copy transaction 内重新验证 attached control scope。Stale 或 retiring scope、durable GC job，或无法证明 retirement state 的 legacy schema 都必须在 target metadata 改变前拒绝 handoff；operator 必须执行 full index，不能 clone partial retirement state。
commit-loop retention 属于 runtime state。每次发布保留 active 与最近两个成功发布时间窗口的并集（窗口通常已包含 active）、最近一次成功增量的 predecessor、active worktree overlay 的 clean base，再加未完成 task 的 target/base 和 repository-set pin。SQLite 会幂等增加 `retiring` scope state 与 durable GC job：逻辑退役保持原子，后续每个 maintenance transaction 推进一个 scope-GC phase，该 phase 在受影响的应用表之间合计最多删除 512 个物理行，包括旧 facts、code FTS/search row、software projection、checkpoint、workspace state 或 scope metadata；task-audit 与 commit-alias 的独立配额使每个 pass 的主清理合计最多 2,048 个物理行，另加最多一个终态 GC-job bookkeeping 行。同 tree commit 复用内容图，并使用每仓 256 条的 commit alias 窗口。完成态 task history 限制为每仓库 128 条 succeeded 和 64 条 failed/dead-letter/cancelled，同时为每个 retained scope 保留最新 success。升级后会恢复持久 GC job；旧 binary 不理解 retirement state，不能与新 binary 共用 database，也不能从 task row 重建已淘汰 scope。GC 会限制 live generation 并让 SQLite 复用释放页，但不承诺数据库文件立即在 OS 层缩小；回收物理 high-water mark 需要另行执行显式、有界 compaction。

GC job schema 会增量增加 nullable `search_rowid_cursor` 与独立的 `scope-gc-search-orphans-phase-v1` capability marker。Marker-v6 fast-path validation 同时要求 cursor 列、exact search-owner marker 与该 phase marker，因此即使增量列和旧 global marker 已在一次失败的 initialization 中持久化，下次打开仍会重试；该检查不会重建无关 BM25/code fact。一次性 phase migration 保留处于 `search_documents` 或更早阶段的 job，但会把已越过新增阶段的遗留 job rewind 到 `search_orphans` 并清空 cursor，同时保留 deleted-row 计数、时间戳与错误；后续 phase 都是幂等的。Phase 更新与 capability marker 原子提交；marker 写入后，已经完成 orphan cleanup 的当前 job 绝不会再次 rewind。升级、备份和回滚必须把两个 marker 与 cursor 同数据库及 WAL/SHM 文件一起保留；旧 binary 不识别该 phase checkpoint，不得并发推进同一 job。
repository-set 迁移会增加持久 refresh-task queue 及其 claim/capacity/audit 索引，overlay selector 迁移还会在 SQLite schema 初始化时幂等增加虚拟 origin-path 列和 origin/target 复合索引。升级后 managed service 会恢复可执行的 refresh task。手动 refresh 在所有 member 间共享 4,096 个 chunk、16 MiB 和 32,768 个 derived item 的 manifest 预算。升级计划必须为一次性索引构建预留时间；回滚应保留增量 queue table、列与索引，不得删除或重建 overlay facts。遗留手动 overlay 超过 8,192 条 edge 时，系统会在无界删除前保持数据不变并拒绝；整仓删除遇到超过 64 个受影响 set 或任一受影响超限 overlay 时也会原子拒绝。当前版本没有有界 repair 命令，operator 需要后续升级提供 repair tool，不能假设 migration 已闭环该清理路径。这些手动 set 上限不适用于显式启用的 automatic-workspace cross-edge builder；scope GC 会限制过期状态删除，但尚未限制该路径的单次 build。

SQLite graph-store schema marker v4 是一次明确的 forward derived-retrieval-state migration。它以包含 scope64 partition token 与 scope-qualified group token 的 indexed、zero-weight `routing_key` 重建 global `graph_bm25` FTS5 table，并新增 route state/document/group/term tables 与持久 global route-term document frequency。Route document 保存 document identity/kind/scope/path、`created_graph_version`、可观测 `label_gram_state`、group token、有界 term-count JSON，以及 `fts_rowid NOT NULL UNIQUE` sidecar。权威 evidence、graph facts、code symbols 与 code chunks 不变，因此所有 v4 retrieval structure 都能从这些 source 重建。

当前 document-write transaction 会一起更新 `routing_key`、route sidecar、route-state document count、每组 collection frequency 与持久 global document frequency。Fresh-open reconciliation 检查 schema、`simhash10-topical4-indexed-scope64-partition-ascii-subset128b-256t-a1-docidlen1-v4` route fingerprint、freshness/version state、持久 semantic/vector generation marker，以及 authoritative/active-global/route-document/group/semantic/vector/state population count；它不会在每次 open 时做无界 identity、逐行 tokenizer 或 aggregate 深扫。Canonical identity 与 tokenizer consistency 只在其他 stale/schema/count 条件已经触发重建后校验；仅有 equal-count per-row drift 不会在 open 时触发 rebuild。

重建会取得带 owner/expiry 的 durable lease，并连同 phase/cursor checkpoint 与固定 semantic/vector rebuild plan 发布 `building`，创建 `graph_bm25_rebuild`；旧 attempt 过期后可接管并从持久 checkpoint 续跑。每个 transaction 最多接纳 128 篇文档、4 MiB 估算权威 source bytes、8,192 个 labels 和 8,192 个 links。单篇文档若超过一个或多个工作预算，会独占 transaction 并发出 identity 受界的 warning；该行为保证前进，不代表单文档绝对 byte bound。旧的 flat `graph_bm25` 保持可读，semantic、vector 与 fuzzy lexical fallback 在 `building` 期间暂停，之后以有界 rowid keyset cleanup 删除 stale label/semantic/vector row。当前 evidence/code writer 使用 `IMMEDIATE` transaction，并在 rebuild 活跃时拒绝写入。完整性校验通过后，一个短事务把 active `graph_bm25` 改名为 `graph_bm25_retired`、提升 shadow、把 route state 发布为 `fresh`，并记录 schema marker v4。Retired table 只在提交后删除，因此 crash 或 rollback 不会发布 partial FTS generation。升级计划必须为 active 与 shadow FTS 同时存在、sidecar、WAL 和短暂 retired cleanup 预留时间及临时磁盘余量。

Schema marker v6 是一次增量式 code-index publication migration。数据库首次打开时，初始化会幂等创建 `code_repository_publication_receipts` 及 repository/scope lookup index，即使该数据库此前已经处于 marker v5。receipt 记录 durable task、repository、target scope、发布 fence generation 与发布时间，并通过 `ON DELETE CASCADE` 随 task 一起删除。receipt 是收敛与审计证明，不是权威 code/software fact；因此升级继续要求独占 writer，但不需要重建源码索引。旧 binary 可以忽略该增量表，但 binary rollback 不会撤销新版已经发布的 scope；精确 runtime rollback 仍需恢复升级前 database checkpoint。

Schema marker v7 为 `entities` 增加 scoped ontology identity 列，并幂等创建 `business_domains`、`business_terms`、`business_term_aliases`、`business_mappings` 与 `business_knowledge_status`。这些表是从版本控制下 glossary 派生的 projection；升级不改写旧 label-only entity id，它们继续标记为 `untyped`。旧 scope 没有可证明 fresh 的业务投影，必须通过正常 durable `repo index`/`repo update`、同一 lease 和 publication fence 重建后才能重新发布或同树复用。备份必须包含主库、WAL/SHM 与所有 repository shard；binary-only rollback 可忽略新增表，但无法恢复被新版 supersede 或 retention 淘汰的旧投影，精确回滚必须恢复升级前事务一致的整个 runtime state。仓库拥有的 `knowledge/glossary/business-glossary.yaml` 与 map topic shard 不在 runtime database backup 内，应通过 Git 或单独仓库备份恢复。

Software projection schema version 6 是独立的 derived-state compatibility migration，不是 graph-store v4 marker。它保留 version 5 对重复 lockfile derived component 的合并语义，并幂等增加 `ontology_version`、`source_coverage_json`、provenance completeness、freshness、conflict/entity/statement/diagnostic count，以及 `software_entities`、`software_statements`、`software_ontology_diagnostics`。遗留 v1 `publish` checkpoint 映射到新增 ontology phase，不能提前返回 success。

Projection schema version 7 保留上述表，并推进派生分类：常规 JSON/YAML OpenAPI 与 Swagger 文件会物化为 `api_schema` file/API entity。Schema 初始化把所有低于 7 的状态标为 stale、把记录版本推进到 7，并在没有既有错误时记录 `software global projection schema changed; refresh required`。它不会改写权威 code fact，也不能宣称 projection refresh 已完成；受影响 scope 必须经过正常 fenced software-projection v2 的 reset、dependencies、SDK usages、lifecycle、files、topics、relationships、ontology、publish 九阶段重建后才能恢复 fresh。Upgrade 与 doctor 输出必须区分“schema migration 完成”“API-schema projection 已重建”和“software projection 已 fresh”。回滚到只理解 version 6 的 binary 时必须把较新的派生 row 视为不兼容并重建自己的 projection，不能编辑权威 code fact。

Projection schema version 8 停止重复写入兼容图关系。旧数据库打开后 software projection 标为 stale；既有 fenced 九阶段 repair 重建投影，并清除该 scope 的遗留 `software_relationships` 行。空的兼容表与索引继续支持旧 import/retention cursor，常规受界 scope retention 也会回收旧 payload。打开数据库不会全库删除或执行 VACUUM；SQLite 复用空闲页，不承诺文件立即缩小。计数与 freshness 仍通过同一 lease/checkpoint barrier 发布。回滚到 version 7 reader 前须停止服务，恢复升级前事务一致的主库及全部 shard，或使用独立 runtime home 由旧 binary 重新索引；旧 reader 不能把新版空兼容表当成完整投影。Repository Map YAML 仍为 schema v4，不修改 authored source 或 map history 格式。

SQLite graph-store schema marker v8 证明 software ontology schema 与 scope-GC phase contract 已安装。升级会幂等创建 occurrence/statement/diagnostic 表及索引，并记录 `scope-gc-software-ontology-phase-v1`；已经越过新增 ontology 清理阶段的 legacy GC job 会在一次原子迁移中回退到 `software_entities`，保留累计删除数、时间和错误，再按每事务现有 512 行总预算恢复。二进制回滚可以忽略新增表，但旧 writer 不得与 v8 writer 或正在推进的 v2 software checkpoint/GC job 并发共享数据库；精确回滚必须恢复升级前事务一致的主库、WAL/SHM 和全部 shard。SPDX、CycloneDX 与 PROV-O export 是只读派生接口，不创建独立 runtime state，也不需要额外卸载步骤。

Partitioned control catalog 还会在 `IMMEDIATE` transaction 内执行幂等增量迁移：为 `storage_repository_shard_scopes` 增加 `state TEXT NOT NULL DEFAULT 'active'` 与 nullable `staged_task_id`。因此遗留 route 继续是无 staged owner 的 active route，新 publication attempt 则可保持 task-owned staged 且对 active-only routing 不可见，直到 control transaction 激活；该迁移不改写 shard fact。Binary-only rollback 会保留这些列，但不执行 active-only routing 的旧 writer 不得在仍有 staged route 时运行；精确回滚必须一起恢复升级前 control database 与全部 shard。

Query hot path 读取持久 version/count/DF，不运行 full-table `COUNT` 或 `SUM`。对每个实际 query term，它会把持久 global DF 与仅限定 business column、最多探测 `df + 1` 行的 `MATCH` 对比；每个 term 都必须不超过 corpus 的 20%，所有探测合计最多预留 65,536 个 postings。Scoped FTS 还会与 scope64 routing token 求交，普通 SQL scope predicate 仍独立承担硬授权。Single-FTS reader 通过 hidden rank column 排序有界 identity window，再经 `fts_rowid` sidecar hydrate；跨越该 window cutoff 的完全同分不承诺确定 membership。Historical unscoped fallback 的 authorized-corpus、label-state 与 `label_lower` probe 使用 version-leading global indexes，scoped index 继续保留。一次完整 graph search 共用一个 deferred read transaction，因此并发 FTS activation 不会拆分其 SQLite snapshot。不能仅因表已存在就报告 routing 为 fresh。

虽然 v4 scorer 把 `routing_key` weight 设为零，FTS5 仍把该列计入 document length 与 corpus average document length，因此 v4 的数值 BM25 baseline 可能不同于 v3。支持的 parity invariant 仅是：同一个 v4 table 上 routed 与 flat 执行的公共文档具有 bitwise-identical score。

既有 v1.1.13 时期的 code index 可能包含已裁掉首尾空白的 Markdown source window；一次性 code-index migration 会在同一原子事务内把含 Markdown 的 scope 标为 stale 并记录 migration marker，但未持久化的字节无法由 database schema migration 恢复。repository graph 物化还会按 indexed file length 校验连续 chunk byte range，并对受影响 scope 返回明确的 lossless/re-index 错误。该 scope 首次使用 `repo graph` 前，operator 必须显式执行完整 `repo index`；incremental `repo update` 会拒绝 stale base，不能完成这项恢复。Markdown window 通过正常的 durable task、single-writer lease、checkpoint、有界重试与 freshness 发布流程重建。安装或替换二进制不能仅因 schema initialization 成功就宣称这项数据刷新已经完成。

本地文件定位索引的 SQLite/FTS5 状态也写入同一运行态数据区。安装器和 service
template 不能默认扫描全盘、Linux `/opt`、挂载盘或 Windows 非系统盘；只有用户显式配置
或通过 CLI 传入这些 root 时才建立索引。

当启用 `RELAY_KNOWLEDGE_STORAGE_TOPOLOGY=partitioned_sqlite` 时，主数据库仍保存控制状态，每个代码仓库的 shard 数据库位于运行时数据目录的 `stores/repositories/` 下。备份、迁移、doctor、卸载确认和回滚计划必须把主数据库与 shard 目录视为同一个 runtime state 集合；不能只移动或校验主数据库后宣称升级成功。
shard catalog 路由是可迁移的，恢复时会基于当前 runtime data 目录重新解析；但这只有在 shard 目录随主数据库一起移动时才成立。

安装或升级后的 partitioned code-index mutation 同样必须走 managed durable-task path。Snapshot、checkpoint begin/resume、batch publication、finalization 与 workspace cleanup 会在创建或修改 shard 之前拒绝 unfenced call，并要求调用方先 queue、claim，再携带当前 publication fence。这是 runtime contract，不是 schema rewrite：既有 terminal task history 与 fence 审计 row 继续有效；此前直接调用 partitioned storage 的 service/CLI integration 必须迁移到生产使用的同一 leased-worker workflow。`single_sqlite` 只为 fresh 且通过 budget admission 的 direct full snapshot 与显式 unfenced compatibility call 保留 direct 兼容。所有带 fence 的 clean incremental task 无论大小都走同一 durable clone/finalization 协议；无法进入该协议的 worktree snapshot 会可观察地零写失败。准入使用以作用域开头的归属索引、精确全文行查找以及经索引校验的有界行号区间，绝不反向扫描全文表。Base 缺少新的非零 fact proof 时会在 schema/fact/search mutation 前返回类型化 `DurableStagingRequired`，application 随后转入 full staged task。Partitioned control import 仅同步 metadata（一个 repository row 及 canonical alias），且 staged shard route 会在第一次 clone/checkpoint mutation 前持久化，确保 backup/reopen 后可以定位并 resume。没有 owner 的 raw FTS row 保持隔离并交给 retention GC；repository removal 的兼容路径继续保留 legacy raw fallback，直到独立的 global orphan lifecycle 取代它。

未来外部 graph/vector/storage 后端或复制 SQLite 后端也属于 runtime state。安装器、doctor 和升级计划必须记录后端类型、endpoint 或本地目录、认证配置来源、schema/index migration 状态和回滚说明；不能只替换二进制后宣称数据面升级完成。

Query-index finalization plan 当前为 version 3，共 17 个稳定 slot；ordinal 或 repair cursor 继续写入既有 checkpoint `state`，不增加 schema column 或 marker。Version 2 曾向冻结的 v1 plan 追加 unit 16。Version 3 保持每个 name/owner/column ordinal 不变，只退役 unit 1 `code_repository_symbols_lookup` 的创建动作：既不新建也不自动删除。若同名索引存在，每次 open 与 publication path 仍严格校验 exact legacy shape；若缺失，只有 v3 cursor 或 current coarse scan 才视为 complete。规范 v1/v2 subphase token 及 v2 普通/reference-search repair token 继续可读，并在 writer quantum 之间保留原 version；legacy token 若没有物理 legacy unit 1，就不能越过该 ordinal。Current formatter 输出 v3 token。每个 retained 非终态 coarse token 都重新校验 current plan，每事务最多修复一个缺失 required descriptor；显式稳定 resume code 跨 reopen 保存 original phase。Software/partitioned-publication repair 保持在 finalization 并跳过 parsing，partitioned public projection 不能把它报告为 completed。历史终态 `completed` checkpoint 保持不变，自动终态修复必须另行调度 durable leased migration。

每次 database open 只对已经存在的 index 做只读 exact-shape preflight。每个 fresh `Restart` 无论 path count 或后续 byte/row 分批如何，都仅在完整 chunks owner 为空时预建 unit 13/14；owner 已 populated 时两者都延后。所有 resume session 与其他 descriptor 都交给逐 unit durable finalization。Direct snapshot/import writer 在 fact mutation 前预建 required empty-owner index，随后要求所有 required slot；populated owner 缺 required index 时 fail closed，旧 active scope 不变。Upgrade、rollback、backup 与 doctor 必须原样保留 v1/v2/v3 checkpoint text，保留既有 retired unit 1 而不得删除，也不能把 database open 成功当作全部 required query index 已完成的证明。

当前 schema 新增 exact-shape 的 `code_repository_reference_search_progress`、group owner 与 grouped manifest 表。Upgrade/open 只执行结构性工作：空的畸形 derived owner 会在事务内重建，非空不兼容数据 fail closed；绝不扫描 runtime fact 或 raw FTS 推断完成状态。规范 grouped-v2 cleanup/discover/build token 必须有匹配 progress row 与精确冻结 totals。保留的 v1 cleanup/build state 以 projection version 1 迁移，并且只允许在 exact live lease/fence 下与 checkpoint 同事务重置到 v2 cleanup page zero；重置前必须从 durable task budget 重新派生更严格的 row/byte limit。Task 未完成时，安装器与 rollback 流程必须把 database、WAL/SHM recovery file、checkpoint、progress、group 与 manifest 作为整体保留。若要回滚到不识别 grouped v2 的旧 binary，必须先由当前 binary drain，或显式取消并重启 leased task；不得手工删除 owner row 或改写 token。Publication 与 reconcile 会要求 manifest reference count 匹配 scope；缺少 v2 manifest 的遗留 coarse/post-publication state 会 fail closed，并由新的 fact-versioned full task 恢复，而不会被改标为 fresh。

Durable incremental clone 还新增 exact-shape clone progress/affected-path owner，以及两个 checkpoint 列：`committed_fact_row_count INTEGER NOT NULL DEFAULT 0` 与 nullable `incremental_summary_json TEXT`。初始化必须先 ensure 两个 checkpoint 列，再校验或修复 active clone owner；因此 additive DDL 与 marker validation 之间升级中断时，下次打开仍会安全重试。新 full batch 在同一个 checkpoint transaction 中维护实际累计 fact proof，Maven effective-dependency refresh 的精确 delete/insert delta 也必须同步调整它。Legacy 或 attached checkpoint 导入时 proof 为零、receipt 为 null；部分升级 session 的零 proof 会一直保持零，并让后续增量在 target 写入前转入 full staging。Null receipt 表示 generic summary recovery，并不表示 facts 缺失。非空 canonical receipt 受 checkpoint budget 约束且只属于一个 task；该 task 完成前必须与 checkpoint/progress/WAL 一起保留，后续同内容 task 只能在 fenced terminal adoption 中清除它。若要做精确 binary rollback，必须先由当前 binary drain 或取消 active clone/finalizer，并恢复 transaction-consistent runtime database。Operator 不得伪造 proof、跨 task 复制 receipt、删除 clone progress，或手工改写 `indexing`/`finalizing:*` token。

按存储顺序克隆和发现引用分组复用现有进度列，无需迁移表结构。已发布的事实、全文文档和 v2 清单保持兼容。新工作进程按原顺序接续已有逻辑键分页。区间校验和读取期间，须连同任务、检查点、数据库和恢复文件一起保留克隆游标的两个字段以及引用分组清理游标。旧工作进程会拒绝这些临时游标形态。若让旧版本接管这样的任务，任务可能以 `checkpoint_invariant` 进入死信队列。降级前先用当前版本完成任务，或通过租约流程显式取消并重启任务。切勿手工清除或改写进行中的游标。

Partitioned upgrade recovery 不能把 receipt 存在本身当成 eligibility 证明。若 inactive staged 遗留 raw `completed` checkpoint 缺少 current descriptor，只允许其 exact leased task 在 raw-token CAS、live fence 与 catalog staged-owner 校验下把它重新打开为 raw partitioned publication；active 历史 `completed` 不得由该路径重新打开。

若 rollback 目标 binary 不识别 query-plan v3，必须先由 current binary 把 checkpoint drain 到该旧版可识别的 coarse/terminal state，或显式取消并重启 leased task；不得把 v3 token 手工改写成 v2，也不得删除 checkpoint 强制回滚。

## 5. 升级与回滚

使用 `--remote` 时建议先升级服务端。旧客户端可能把 `lang:`、`kind:`、`path:` 与 `name:` 条件拆到独立字段，旧服务端重新解析剩余文本时会丢失条件。新版服务端兼容两种表示，新客户端也保留原始查询。升级后对同一提交比较本地和远程的过滤字段、符号 ID 和字节范围。仅修复过滤条件传递无需重建索引，调用事实格式升级仍需按下文检查。

SQLite 打开数据库时检查 `code_repository_files.okf_projection_v1`，在旧库及代码分片中幂等添加这个可空文本列。升级前按正常服务流程备份。已有行保留 SQL NULL，打开数据库时不重新解析 Markdown，也不发起后台扫描。新的解析批次写入该字段，增量克隆复制该字段。JSON `null` 表示已检查且不是概念，SQL NULL 表示该目录需走有界的旧版源文读取路径，混合快照同样处理。[图谱输入预算](../02-capabilities/08-code-repository-basics.md) 与输出大小分别生效。

升级前保留原二进制和一致的数据备份。升级后即使 Git 提交未变，旧索引仍可能显示 `fresh`。先用 `repo status <alias> --expect-commit <完整提交号> --require-path <目标文件> --format json` 检查。新版本保留 Rust 调用的限定路径，并用预算内的完整 Markdown 生成 OKF 投影。旧索引的事实版本不匹配时会返回 `invalid_scope` 和 `readiness.ready=false`。确认注册范围和目标提交，等已有任务结束后再用 `repo index <alias> --ref <完整提交号>` 重建已授权范围。等待持久化任务完成并复查就绪结果，再用 `repo graph` 检查 `projection_source`。只有当前事实版本的已完成作用域才可能直接复用。

如需为大型历史目录填充新数据，可在独立配置的数据目录内为已授权来源建立全量索引，验证后通过正常服务管理流程切换，保留旧目录以便回滚。禁止编辑检查点或并发重建。必要时恢复旧版本与升级前的备份。安装程序、服务路径、默认网络访问和卸载行为保持不变。

请求就绪检查时，CLI 和服务端都需要支持该功能。普通状态查询和旧 JSON 仍可读取。手工构造 Rust 结构体时，需补齐可选文件投影、状态就绪字段、图谱输入诊断字段和 `CodeGraphImpactHint.call_site_line_range`。旧 JSON 缺少该行范围时按 `None` 读取。升级不会自动恢复已进入死信状态的任务。先查明并解决故障原因，再发起新的已授权索引请求。

源路径 I/O 隔离升级为文件诊断增加可空 `io_json`，为 checkpoint 增加默认零的 `processed_path_count`，为 scope GC 任务增加可空归属列 `source_replan_task_id`。旧诊断保持可读，旧 checkpoint 保留按文件计数的解释。未发布 filesystem session 的清理中断后，在所属任务的当前租约下续跑，完成后才切换快照身份。备份须将清理状态与任务、checkpoint 一致保存；分片模式还须包含 catalog 与 shard 数据库。`source-io-isolation-v1` 事实身份阻止不兼容旧 scope/checkpoint 被当作当前索引复用，应使用正常索引命令重建。二进制/数据库回滚使用升级前运行目录备份。本次变更不重置死信，也不改变安装目录。

数据库快速打开检查会校验这三个新列，即使现有 schema marker 已是当前版本。缺列时先执行兼容迁移，再开放查询或索引；升级后的重开保留原有诊断、checkpoint 与 GC 行，并使用兼容默认值。


升级流程：

```text
preflight doctor
  -> operator 停止所有 ad hoc CLI writer
  -> operator 创建事务一致的 runtime-database backup
  -> lifecycle executor 记录 binary/service-definition rollback checkpoint
  -> lifecycle executor 停止 managed service
     -> stop 成功且不存在 ad hoc writer 时建立独占访问
  -> 复制/安装新 binary 并刷新 service definition
  -> 通过 platform service manager 启动新 binary
     -> 首次同步打开 database 时运行 schema/index migration 与 shadow rebuild
     -> 该次打开完成后 service 才可用
  -> post-upgrade doctor
```

Plan rendering 与 execution 必须使用 bootstrap 捕获的精确 source executable。Preflight、binary copy、upgrade、rollback 与 checkpoint recovery 必须复用该 typed process input；不得稍后调用 `current_exe` 而选择到另一个 binary。

停止 ad hoc CLI writer 并创建事务一致的 runtime-database backup 是 operator precondition。Lifecycle 成功停止 managed service 后，结合不存在 ad hoc writer，才建立 migration 所需的 database 独占访问。Lifecycle executor 不会独立探测 exclusive access，也不会创建 runtime-database checkpoint；它的 rollback checkpoint 只覆盖 binary 和 service definition。如果 operator 要求独立的 exclusive-access 检查，必须用外部 maintenance procedure 分阶段执行文档化步骤，不能把一次性 `--execute` 当作该验证。

失败时 lifecycle executor 回滚 binary 和 service definition。Database rollback 使用 operator 创建的 runtime checkpoint；如果没有该 checkpoint，v4 derived-index migration 将按下文说明保持 forward-only。

首次启用 commit reconciliation 的升级应先停止旧 service，备份完整 runtime state set，再以期望的 watcher switch/interval 安装新 service definition；新服务启动时先恢复 lease，再对账 HEAD。升级后必须用 `service status --format json` 检查 watcher state、`total_commit_reconciliations`、`total_commit_tasks_queued`、`total_commit_reconcile_failures`、code-index queue/lease 与 retention。回滚只恢复上一版 binary/service 配置，不会恢复成功发布后已淘汰的 scope；精确恢复历史 scope 需要 runtime database backup，或从源码仓库重新 full index。

只把 binary 回滚到 pre-v4 release 并不会撤销 forward derived-index migration。旧二进制可以忽略 routing sidecar 并使用既有 flat query path，但保留的 v4 `graph_bm25` table 与 v3 index 在数值上并不等价。旧二进制若写入 derived document，不会一致维护 `routing_key` 与 v4 sidecar，此后必须把全部 hierarchical metadata 视为 stale。旧 writer 还会写回旧 schema marker，因此后来启动 v4 时，即使 route state 表面兼容，也会显式将其 invalid，再从权威 document 重建 `routing_key` 与 sidecar，完成后才能重新启用 routing。精确恢复旧 scoring baseline 需要还原 pre-v4 runtime-database checkpoint，而不只是换回旧 executable。v4 的 `IMMEDIATE` 应用 fence 不是跨版本 lock protocol：已经运行的旧 binary 不检查 `building`，可以绕过该 fence 写入。权威 facts 才是 recovery boundary；不能把 route metadata 当作用户数据的唯一副本，upgrade、rebuild 与 rollback 都必须独占 database，不能让新旧 writer 并发写入。

`service lifecycle upgrade --execute` 按现有 dry-run 阶段执行：记录 binary/service-definition rollback checkpoint、停止 managed service、按需复制 binary、写 service definition、刷新平台 service manager、启动 service，并在 post-upgrade doctor 前后保留执行报告。它没有独立的 exclusive-access 验证、runtime-database checkpoint 或 migration/rebuild 阶段。调用前，operator 必须停止 ad hoc CLI writer，并创建必要的事务一致 runtime-database checkpoint；service manager 无法 fence 独立运行的旧进程，lifecycle checkpoint 也不覆盖 runtime data。该命令要求 managed-service stop 步骤成功，但不会另行验证独占性。Platform service manager 启动新 binary 后，binary 会在首次同步打开 database 时执行当前 migration，包括需要的 graph-store v4 shadow rebuild、software-projection v5 stale invalidation、partitioned catalog publication columns 与增量式 marker-v6 publication-receipt 初始化；该次打开完成前 service 不可用，但 open 完成不等于 stale software projection 已恢复 fresh。Linux systemd unit 必须引用包含空格的路径，并把字面 `$` 转义为 `$$`。install 写入显式 `--install-dir` 前不得覆盖已有目标二进制或 service definition；Windows install 必须把 service 创建和 registry/environment 写入拆成可单独回滚的步骤。upgrade 必须 checkpoint 已有目标二进制和 service definition，checkpoint backup 必须使用 attempt-scoped 文件并通过原子 checkpoint 发布成为当前回滚依据；没有旧备份时失败回滚和显式 rollback 只能删除本次确实复制或写入的目标文件，definition-only upgrade 不得删除当前运行的 binary。Windows 和 macOS upgrade 必须在启动前刷新 platform service registration，使 SCM `BinaryPathName` 或 launchd loaded job 与更新后的 service definition 一致。uninstall 失败回滚和基于 uninstall checkpoint 的显式 rollback 如果需要恢复已删除的 service definition，必须从 uninstall 前 checkpoint 恢复原 definition，再重新注册 service manager。文件或 service manager 状态变化后任一阶段失败时，必须按 `rollback_steps` 尝试恢复已完成步骤；restore、definition rewrite、unregister 或 service-registration rollback step 失败后不得继续执行依赖的删除、reload/start 步骤；任何此类状态变化前失败时，不得停止、disable、恢复、重启或卸载既有 service。只有选中的 rollback steps 全部成功时，执行报告才能把 rollback 标为完成；外部 service manager 或 doctor 子进程必须有有界执行时间，并在等待退出和超时期间持续读取 stdout/stderr，进程退出或超时后的输出收集也必须有边界。`--execute` 出现失败 step 时，API/CLI 操作必须返回错误并带出失败 step id，不能把失败报告包装成成功响应。`service lifecycle rollback --execute` 使用 checkpoint 备份恢复二进制和 service definition，不恢复 runtime database；没有 lifecycle checkpoint 时必须把缺口暴露在 warnings 或执行错误中，不能静默宣称回滚成功。

`relay-knowledge version check` 是只读诊断入口，输出当前版本、最新稳定版本、来源、release URL 和诊断信息。实际升级仍必须由用户、installer 或包管理器显式执行，并继续遵守 preflight、checkpoint、service restart 和 post-upgrade doctor 流程。

## 6. 发版文档准备

推送 release tag 前，release owner 需要检查用户和运维最先阅读到的文档面：

- 根目录 `README.md` 与 `README.zh-CN.md` 说明当前版本的安装渠道、内置 CLI
  skill 产物和质量门禁。
- `docs/README.md`、`docs/en/README.md` 和 `docs/zh/README.md` 列出当前书籍结构、近期基准/验证记录，以及尚待翻译的中文-only 记录。
- 第 1 章安装说明和本章发布契约在运行时目录、service manager 托管、版本检测、回滚和卸载行为上保持一致。
- `06-verification` 下有带日期的记录，说明文档文件清单、本地链接检查、文件长度检查，以及在未刻意修改产品行为时本次改动是 documentation-only。

文档刷新不能把 release 命令写成会暗示不存在的产物、不支持的包管理器、未受管 service loop
或自动静默升级。

## 7. 验收标准

- Release artifact、checksum、版本号和文档能互相对应。
- Linux GNU release 二进制和 skill Linux x64 内置 asset 不得依赖高于 2.28 的 `GLIBC_*` 符号；x64 与 ARM64 产物必须都在经校验的 glibc 2.28 容器内完成启动 smoke test。
- GitHub Release 将 CLI skill archive 纳入 `checksums.txt`，archive 内含 skill `README.md`、`references/knowledge-map.schema.json`、`references/business-glossary.schema.json`、Linux x64 和 Windows x64 asset 二进制；启用 ClawHub 发布时使用同一个 crate 版本、agent 指令和 schema reference，并禁止包含达到或超过单文件 10 MB 限制的文件。
- CLI 能说明稳定新版本可用，JSON 输出保持机器可读且普通命令不会自动安装新版。
- 面向 release 的文档有带日期的 `06-verification` 审计，覆盖导航、清单、链接检查和 documentation-only 改动边界。
- Release workflow 必须运行 `python3 tools/docs/check_docs.py`，拦截文档结构、本地链接与 anchor、卷首导航、章节编号、代码块语言标签和英文版翻译卫生回归。
- service install 使用 systemd、launchd 或 Windows Service，而非 unmanaged loop。
- `service lifecycle <action> --dry-run` 输出 service 名称、definition 路径、安装目录、运行时路径、权限要求、rollback 计划和 package manifest 校验链路；其 preflight/copy/checkpoint 步骤使用 bootstrap 捕获的 executable path；`--execute` 只在显式请求时运行，并在失败时执行 rollback steps 且返回操作错误。
- uninstall 清理服务注册和服务定义，但保留或按用户确认处理 runtime data。
- 卸载 service 会停止 commit reconciliation；保留 runtime data 也会保留 active/recent scope、protected pin、有界 task history 与后续 full-reindex 能力。显式删除数据时必须覆盖每个 code shard，且没有备份时不能宣称可逆。
- 分片 SQLite 拓扑的 shard 目录参与 backup、migration、doctor 和 uninstall 确认。
- SQLite graph-store upgrade 能识别 schema marker v4，在旧 flat FTS 保持可读时通过可接管续跑的 phase/cursor checkpoint 与有界 document/source-byte/label/link batch，从权威 facts 重建 `graph_bm25_rebuild` 及 rowid/version/label-state sidecar，在 `building` 期间暂停 semantic/vector/fuzzy companion reads，原子激活 route/FTS/marker state，为 rebuild 预留时间/WAL/磁盘，并暴露 v3-to-v4 score-baseline 变化。旧 binary 不遵守应用 fence，因此 upgrade 必须独占访问；binary-only rollback 保留 flat path 但不提供数值 v3 equivalence，精确评分回滚需要恢复 pre-v4 database checkpoint。
- SQLite schema marker v6 会为从 v5 升级的数据库幂等创建 publication-receipt table 与 lookup index，不重建权威 code/software facts；receipt 随 task retention/removal 级联清理，并继续受 runtime-database backup 与独占 writer 升级合同保护。
- SQLite schema marker v7 会幂等增加 scoped ontology identity 与业务投影表，保留旧 label-only entity id 为 `untyped`，并要求 legacy scope 经 durable fenced re-index 获得 fresh business projection；精确回滚同时恢复 runtime database/shard 与 Git 管理的 glossary/map artifact。
- Software projection schema v5 会把所有旧 projection status 标为 stale、记录 refresh-required diagnostic、保留 declared 与权威 dependency/SBOM 证据、重建仓库级 locked component 坐标，并在正常 fenced refresh 完成前禁止宣称 fresh。
- Partitioned catalog migration 会在一个 control-database transaction 中幂等增加默认 active 的 route state 与 nullable staged-task owner；backup 与精确回滚必须把 control database 和全部 shard 作为整体。
- 控制服务和 split worker 的服务定义、运行时目录、日志、环境变量和权限边界在 plan/install/uninstall 中可诊断、可回滚。
- 安装后的 Web 服务必须通过显式的托管仓库别名与持久化仓库根目录解析 Knowledge Map 操作；服务行为不得依赖 service manager 设置的进程工作目录。
- Release workflow 或等价门禁必须运行 service lifecycle dry-run smoke，验证发布二进制生成的 service definition、rollback plan 和 package manifest 检查不会与 release tag 漂移。


### Maven reactor 派生数据升级

投影 checkpoint 改为 v3 token。旧 v1/v2 的非终态 token 在原有 publication fence 下从 reset 重放派生，包括升级停在 files/topics/relationships/ontology/publish 的情况，避免 schema 9 被标为 fresh 却缺少 reactor 完成证据。

从 schema 9 之前的数据库导入时，允许缺少新增的三个 reactor 表；包含 POM 却没有 reactor 完成标记的 scope 保持 incomplete，直到 durable repair/reindex 发布完整图。非 Maven 旧 scope 无需 reactor 事实。

Software projection schema 升至 9，新增 `maven_reactor_modules`、`maven_reactor_edges` 和 `maven_reactor_status` 三张 snapshot-scoped 派生表。旧投影标记 stale，由现有 durable repair/index task 重建，不在查询热路径解析 POM。三个 owner 同时纳入 immutable-scope import、显式 scope 清理和有界 retention GC；新表只在升级后开始填充，升级前已越过新增 GC phase 的旧任务没有这些数据需要回收。没有新增运行目录、环境变量或服务进程。

升级后为 Maven 仓库执行完整索引或等待既有投影修复任务完成，再查询 modules。旧二进制回滚前应 drain/cancel 当前任务并恢复一致的数据库备份；不要手工删除 reactor marker 或修改 checkpoint。新 workspace `maven` 使用 workspace-v1 mask 的第 4 位，旧三种格式的位值不变；禁用检测的 scope identity 保持兼容。

依赖分页在 schema 初始化时幂等增加 `(source_scope, component_id)` 与 `(source_scope, usage_id)` 读取索引，不改变事实载荷或 schema 9 版本。已有调用可以省略 `cursor`；需要完整 dependencies/modules 结果的客户端必须消费 `next_cursor`。回滚旧二进制会忽略新增索引，并失去扩展的 dependencies 返回内容和游标支持。

---

导航: 上一章: [18. 可观测性、诊断与 SLO](18-observability-diagnostics-and-slo.md) | 下一章: [20. 多仓库代码图谱薄覆盖层](20-multi-repository-code-graph-overlay.md)

配置事实增加 `config-registry-v31` 作用域组件。即使源码 HEAD 未变，普通 `repo index <alias> --ref HEAD` 也会重建旧二进制产生的 completed scope，无需 `--reset`。SQLite 为配置使用关系增加默认空对象的 `metadata_json` 列，热启动 schema 检查在复用当前库前验证该能力；启动时不扫描源码或回填事实。持久快照复制包含元数据。查询索引计划 ordinal 与 Python/C++ 事实版本不变。切换版本前先用兼容二进制完成或取消未完成任务；备份和回滚时同时保留数据库、WAL 与检查点。

从旧数据库导入时，若源表缺少 `metadata_json` 列，按空元数据对象复制使用关系，保留旧快照及其过期状态，再通过正常重新索引生成配置事实。
`xml-lossless-windows-v1` 代码事实身份使曾裁掉边界空白的旧 XML 源码窗口失效。升级后重新索引仓库以发布无损 POM 证据，无需删除数据库或修改配置。POM 证据不完整时，保留的 Maven 软件事实持续显示 degraded，直到修复并重新索引。

配置快照版本 v32 补齐 dotenv 文件发现（包括 `.env`）、Java 继承键字段优先于静态导入、排除已知非 String 的本地键字段，以及不适用 String 参数的引用类型重载处理。旧快照通过现有有界索引流程刷新。

配置快照 v33 识别 `.env.*` 模板及变体。已证明的 Java 数值转换按返回值归一化默认值，无效或不支持的数值回退保持未知。一致性检查比较每个 Properties、INI、dotenv 或 Shell 文件中最后一次定义，历史赋值仍保留供查看。注册范围和查询路径均按大小写精确过滤。

配置快照 v34 保留受无关静态通配导入影响的显式或本地 Java 接收者类型。Consul 读取器支持管道传入的字面量键及末尾回退参数。Shell 读取前的条件赋值会清除受影响定义的默认值并标记不确定性；后续无条件赋值恢复已知流程。

配置快照 v35 传播条件变量 unset 的不确定性，仅针对函数的 unset 不影响变量。函数、子 Shell 或条件分支内已由同一作用域赋值满足的读取不作为外部配置读取；没有已知局部赋值的单独 export 仍保留外部读取证据。

配置快照 v36 在收集 Java 字段时约束元数据大小。超限类型保留有界的不完整证据，快照仍可发布；依赖该类型的查询明确报告分析不完整。无方法体的零参数 getter 声明作为继承屏障，不作为配置提供者。

配置快照 v37 为继承的隐式 getter 调用保留有界层级解析引用；多行 SDK 调用从调用起始位置查找注释；非 Consul Go 模板继续保留结构化布尔配置事实；Shell 参数展开 `:-` 和 `-` 保留静态默认值，动态或超限默认值保持未知并标记流程不完整。

配置快照 v38 将 Java super 限定的键解析到父类提供者，支持有界的模板括号字面量参数，识别相邻多行 Go 模板注释中的配置标注，并保留前导注释动作之后的静态输出。

超大静态配置默认值保留定义事实，将值标记为未知并记录分析不完整，不再阻断快照发布。Shell 赋值式参数默认值（`:=`/`=`）保留静态回退值；格式清单扫描超限时使用统一的分析不完整错误。 Fact version: `config-registry-v39`.

Dotenv 使用独立赋值语法，支持等号两侧空格、带引号多行值与注释。超大 Shell/dotenv 默认值和 Java 父类型元数据保留有界不完整事实；依赖这些继承证据的查询报告分析不完整。条件式 allexport 变更保留可能定义及不确定性。Java `this.KEY` 可以解析继承字段，不与局部变量混淆。 Fact version: `config-registry-v40`.

模板回退值使用共享静态值预算。值中或末尾不产生输出的注释动作保留静态默认值，支持多行注释。无关键词时，组合元数据筛选仍在解析后的配置组上判断，允许条件证据分布在 Java 符号使用和具体配置定义之间。 Fact version: `config-registry-v41`.

括号包裹的字面量管道输入保留配置读取及回退值。Shell 短路列表仅将最左操作数视为必执行。可证明的 final 局部 Java String 键直接解析，字段键仍保留符号关联；限定外层 this 接收者关联到指定外层类型。 Fact version: `config-registry-v42`.

模板语法校验与提取共享识别引号和注释的动作边界，字面量分隔符不会使合法模板降级。Dotenv 保留未带引号值中的字面量井号，仅在空白分隔的注释边界截断，并支持 CR、LF 和 CRLF 换行。裸 export 从导出位置读取注释，同时保留赋值位置的默认值证据。 Fact version: `config-registry-v43`.

限定外层实例的配置键字段按显式外层类型解析。裸 export 前的条件式 unset 保留较早赋值证据，但默认值未知并标记分析不完整。一致性证据仍区分查询展示筛选与注册授权范围，详见工作流说明。 Fact version: `config-registry-v44`.

多行模板动作持续跟踪到闭合分隔符，避免动作续行被误报为输出定义。单文件事实预算同时约束注册表与旧有/SDK 提取结果。已确认的 Double 转换保留规范化 NaN 和带符号 Infinity 默认值，包括合法十进制输入溢出。 Fact version: `config-registry-v45`.

配置事实版本 `config-registry-v46` 支持直接通过 System 环境变量/属性集合读取（保留平台遮蔽检查）、dotenv export 后的空格或 Tab，以及 Java 文本块键和默认值的换行、缩进与转义处理。旧作用域通过正常持久化流程重新索引。

配置事实版本 `config-registry-v47` 记录零参数平台遮蔽方法，在同名不同参数重载存在时保留继承的零参数 getter，抽取 Integer.getInteger/Long.getLong 数字属性读取，并忽略 dotenv 文件开头的一个 BOM、保留源码偏移。共享配置查询在构造 SQL 前拒绝超过 64 个词、每个规范化词 256 字节或总计 10,000 字节的输入，不静默截断。旧事实作用域需要正常重新索引。

配置注册表验收契约：Java 平台读取、符号常量及 getter 关联守卫共享快照内绑定；properties/INI/Consul 模板/Shell/dotenv 定义保留各自语法和源码位置。条件 Shell 导出与模板控制块保留可能的定义，但默认值未知、值流不完整；函数及子 shell 导出不定义父环境。模板裁剪标记统一作用于注释和赋值，并覆盖相邻物理行。接口及外部类限定的 super 调用保留非虚调用归属，环境 Map.getOrDefault 保留默认值。不推断任意程序执行和生产开关状态。测试覆盖等价接收者形式、遮蔽、格式空白、条件/延迟执行、注册与展示范围、陈旧快照、默认值来源及资源限制。`config-registry-v48` 需要正常重新索引。隐式 getter 查找已归入现有 Java names 模块，配置 schema 能力检查归入现有 marker 模块，删除了两个冗余模块文件。

同时删除无逻辑的查询转发函数和 Shell 到 files 的中间路由；保留共享服务、完整索引写入及测试。

等价读取矩阵还覆盖直接属性读取和集合属性读取后的包装类型转换，确保相同数字/布尔默认值具有相同的规范化结果。


外部类 getter 回退需要已索引继承证据；延迟模板定义不发布根模板默认值。Shell 引号选项遵循引号移除规则，接口静态方法不参与继承。十六进制 Double 默认字符串仍明确不支持：保留原始证据，默认值未知，一致性不完整；本次不扩展为任意 Java 数值语法求值。 Fact version: `config-registry-v49`.

软件本体配置投影排除内部常量、类型/getter 标记及未解析符号行，同时保留其索引证据。Shell set 选项与 export 选项采用相同的静态引号移除规则，覆盖启用、禁用及选项终止符。 Fact version: `config-registry-v50`.

业务配置键映射采用相同的公开事实过滤；内部符号仍保留在索引中用于注册表解析。

显式但无法求值的 Java 默认值使一致性不完整；已知 String 常量表达式参与重载适用性判断。模板行内不输出值的控制动作保留静态/条件文本。聚合后仍支持边类型查询。无路径/语言投影的纯元数据查询先筛选匹配组，再执行有界符号扩展。集合 containsKey 存在性 API 和命名模板体执行不在限定抽取清单中；缺少定义诊断描述已观察的静态证据，不表示运行时渲染或取值。 Fact version: `config-registry-v51`.

Shell 内置命令名先静态解码，引号、拼接和转义形式使用相同导出分类，普通命令的赋值操作数保留默认值。for/select 循环变量在循环体中遮蔽继承环境值，循环输入展开仍保留读取证据，循环后的可能覆盖保持不确定。Java 属性读取显式 null 默认值经布尔转换得到 false；其他无法求值的默认值仍标记不完整。catch 参数在其语句体内绑定接收者并遮蔽外层字段；无法证明唯一静态类型的 multi-catch 接收者保持未解析。 Fact version: `config-registry-v52`.

配置自由文本查询同时匹配持久化元数据、配置键和使用位置，最终分组匹配与行评分遵守 SQL 元数据搜索契约。显式查询不含任何字母、数字或下划线时，在加载数据前报错；省略查询参数才表示不筛选注册表。Java try-with-resources 声明在 try 体和后续资源初始化中绑定接收者，不在 catch/finally 中生效。Shell 已识别导出内置命令前的赋值，仅在该命令导出同名变量时形成配置定义；普通命令的临时环境赋值不定义父环境配置。 Fact version: `config-registry-v53`.

已证明的 getter 转换同时规范化显式环境回退值与属性回退值，属性特有的可空默认处理保持独立。已知平台通配静态导入只贡献实际提供的受支持成员，final var 配置键须有已证明的 String 初始化值。具名 Java 局部类型使用词法身份，互不相关的方法或代码块不会共享 getter 提供者。异步 Shell 命令不能定义或修改父环境配置及导出状态。nameref 别名跟踪和 command/builtin 分派包装器不在有限 Shell 抽取清单内；直接内置命令名及引号等价形式的识别不执行包装器或间接变量写入。缺少定义诊断描述该清单内已观察的静态证据。 Fact version: `config-registry-v54`.

## 文件诊断与内容完整性（#393）

代码索引的版本新鲜度与内容完整性分别表达。`freshness.state=fresh` 表示请求版本已追上，不保证每个文件都完整解析。仓库状态、报告与查询 freshness 的 `content_integrity` 包含 `state`（`complete`、`partial`、`unknown`）、`degraded_file_count`（按路径去重）和 `source_scope`。旧响应缺少该字段时按 `unknown` 处理。`degraded_reason` 保留为兼容诊断，不能单独用于判断是否需要重新索引。

```powershell
relay-knowledge repo diagnostics demo --ref HEAD --limit 50 --format json
relay-knowledge repo diagnostics demo --ref HEAD --path src --limit 50 --cursor $nextCursor --format json
```

分页默认 50 条，最多 200 条；按路径、消息排序。重复使用同一 ref 与路径过滤条件，传入返回的 `next_cursor` 继续读取；HEAD 移动不会改变已开始分页的快照。快照被清理后明确报错。`repo report` 继续展示最多 20 条摘要，并通过 `degradation_summary_truncated` 和 `diagnostics_command` 提供完整诊断入口。内容不完整时，即使命中的文件正常，也不能推断查询覆盖完整；缺失事实可能影响未命中文件或跨文件关系。

HTTP 入口为 `GET /api/v1/code/repositories/{alias}/diagnostics`，参数包括 `ref`、JSON 数组字符串 `path_filters`、`limit` 和 `cursor`；CLI 支持 `--remote`。MCP 工具为 `relay_code_diagnostics`，接受 `repository`、`ref_selector`、`path_filters`、`limit`、`cursor`，并遵守授权及上下文预算。

原有内容完整性字段复用现有诊断表。路径 I/O 隔离进一步增加兼容的诊断/checkpoint 列及新的事实身份；升级后使用正常索引命令重建旧快照。agent 的完整性判断应读取 `content_integrity`；旧版本仍可能对部分内容返回整体 `degraded`。版本过期、任务未完成及 graph-only 的保守处理保持有效。外部依赖不在授权索引范围内时仍使用 unresolved edge 元数据，不计入文件解析降级。

跨语言配置与类型归属升级会变更代码事实身份，并新增可空的符号归属列。已有仓库作用域一次性标记 stale，由现有持久化索引任务重建事实，并在发布前创建 v4 类型归属查询索引。无需安装编译器、语言服务、新服务或非托管后台进程。升级、取消和重试继续保留任务租约、检查点和单写者发布屏障。切换二进制版本前备份运行时状态；回滚使用匹配备份或由所选版本重新构建索引，不能把新事实直接标记为旧版本兼容。

schema marker 9 同时增加类型归属检查点游标。打开旧数据库时迁移会校验所需列，启动阶段不会为已有大表立即构建归属查询索引。旧版已经完成的粗粒度检查点，不能作为新事实版本已经提取的证明。


v56 portable-evidence 升级持久化可选的调用字节范围；旧 JSON 和 ATTACH 导入的旧 SQLite 快照默认保持未知。查询索引计划 v5 保留 v4 的前 19 个单元，在序号 19–22 追加配置身份/键及 caller/callee 身份索引。配置绑定身份采用事务内倒排表：插入、替换、更新、增量复制和附加数据库导入从有界元数据生成绑定，删除同步移除绑定。查询按索引身份定位，避免逐条扫描全部元数据 JSON；2 秒及 2,000,000 SQLite 步数预算保持不变。

`call-sites-v3` 修复了将匿名闭包内的末尾名称当作外层调用目标的问题。从 `call-sites-v2` 升级时也需要按下述方式重建索引。定向查询保留一个高置信度目标的规则只影响读取。

`call-sites-v4` 区分 Rust 宏和普通调用。升级自 v3 的索引也要重建。核对同一提交时，带路径的宏可能新增调用边，旧版指向同名函数的宏可能变为未解析。用调用位置、带 `!` 的目标提示和定义种类核对变化。

`call-sites-v5` 统一 Python 方法调用的位置，修正计算结果的错误目标，并恢复赋值接收者中的调用。升级自 v4 时也需重建。核对同一源码时，方法名范围和接收者提示应同时保留，重复边数量应下降。

`call-sites-v6` 将长函数的检索片段范围限定在实际保留的源码内。符号仍覆盖完整声明。在每文件的预算内，索引还会为未覆盖的函数后段保留源码窗口，供定向调用查询定位。v5 的旧片段可能把缺失的函数后段算在正文范围里。升级后先用 `repo status <alias> --expect-commit <sha> --format json` 检查 `readiness`。遇到 `invalid_scope` 时，用 `repo index <alias> --ref <sha>` 在授权范围内完成一次持久化重建。检查原提交、必要路径和诊断，确认任务完成后再复用。片段和全文记录数可能增加，BM25 数值可能变化。本次调整不涉及数据库结构迁移。回滚时可使用与旧程序匹配的备份，或在独立目录用旧程序重建。

索引进度 JSON 新增可选的 `phase_timings_ms`。旧响应可以省略，回滚时读者应忽略未知字段。Rust 调用方用结构体字面量构造 `CodeIndexProgressSummary` 时需给 `phase_timings_ms` 赋值 `None` 或沿用默认值。计时本身无需数据库迁移或重建，下面的重建条件来自事实版本。

合并后的事实身份为 `config-registry-v56-portable-evidence-source-io-isolation-v1-rust-qualified-calls-v1-okf-v1-call-sites-v6`。此前所有事实版本的作用域均需重建，包括同时支持 portable evidence 和路径 I/O 隔离的索引。检查点同时保留类型归属游标和已处理路径计数。旧快照导入时缺失的调用字节范围与 I/O 诊断保持未知。启动检查直接调用共享 SQLite schema 检视函数确认 marker 表是否存在，保持 marker 模块既有的行数预算。

从更早的调用抽取版本升级时，调用数量也可能变化。升级后，Rust 实例方法的名称和完整接收者表达式使用同一处选择器，去除重复记录。PHP、Ruby、Swift 同时修正调用抽取。比较升级前后时应核对快照、文件完整性、选择器和目标，单看引用总数可能误判为丢失源码。

schema marker 10 和一次性 portable evidence 迁移将旧事实标记 stale，通过持久化任务重建。迁移后若绑定表、触发器或清理索引缺失或不兼容，启动明确报错，不会在已发布事实之上静默创建空投影，也不会修改 writer 的租约和检查点。应恢复匹配的运行时备份，或在新运行时目录重新索引获准仓库后切换服务配置。二进制回滚使用相应升级前备份，或由所选版本在干净目录重建索引。

## 反馈运行时状态（#417）

软件反馈在所选 runtime data directory 下新增独立 `feedback` 目录。版本化 JSON journal 保存本地 report/原始证据、发布策略、配额、发送意图、issue 关联和回归证据；同目录锁与 prepared 恢复文件共同构成持久边界，不修改图数据库 Schema。文件系统工作在有界 blocking worker 内执行。POSIX 目录/文件限制当前账号访问；Windows 继续保留所选运行时目录访问控制。journal 属于私有运行时状态，不是发布包、cache 或仓库文件。

升级与回滚时将此目录纳入运行时备份。不支持 feedback 的旧二进制会忽略它，也无法核对新版未决发布；恢复匹配 journal 后才能继续操作，不得删除发送意图绕过 `awaiting-reconciliation`。不要把同一 journal 分享或恢复成多个独立发布实例，本地锁不提供分布式协调。prepared 恢复、容量不足、损坏均有明确失败，不手工改写 journal。report/submit/retry/track 均为有界前台操作，不安装新后台服务或非托管循环。

发布默认关闭，需本地策略明确启用。通过进程或托管服务环境安全提供 `RELAY_KNOWLEDGE_FEEDBACK_GITHUB_TOKEN`，升级时保留凭据管理；Token 不写入 policy 或 issue。配置变更不得重定向已尝试发布。卸载二进制保留反馈运行时数据；显式清理 runtime data 会同时删除私人证据和未决恢复身份，应先核对或备份。诊断使用 `feedback status`、`feedback preview` 与策略范围内的 retry。

服务端限流期限复用现有 journal 的 `next_attempt_at_ms` 字段，重启后保留，不需要迁移 journal；期限前重试不发起远端 I/O。升级后的运行时在补齐关联 ID 后检查报告最终字节预算，超限在写入前作为无效输入拒绝。

Skill 打包检查纳入严格 feedback 输入 Schema 与 #416 公开摩擦示例。`tools/release/update_skill_metadata_version.py --check` 验证输入形状、未知字段拒绝、发布策略预算、UTF-8 字节边界和 runner 证据要求；`--self-test` 检查弱化隐私边界或遗漏字节约束的 Schema 漂移。Rust 测试使用生产 DTO 解析打包示例，契约变更必须同步 Schema 与示例。

## 本地研究工件兼容性

研究 catalog、人工 evidence bundle 和 requirements manifest 属于用户仓库文件；安装、升级、卸载不得
改写原始抓取字节或删除这些工件。Bundle 导入复用现有运行时图数据库与 proposed 事实生命周期，无新增
数据库 schema、服务、端口或自动索引任务。回滚前备份运行时图；旧二进制仍可将导入记录作为普通图事实
读取，但不能调用新的 bundle/audit/status 命令。地图批次收据沿用 v4 历史 summary 字符串，在既有历史
保留窗口内可经旧写入器往返保留。若需独立交付，删除运行时状态前先导出 bundle。CLI/Web 共用导入事实
与索引。具体版本绑定和审阅规则见[研究工作流](../01-user-guide/17-research-workflow.md)。

Web Research 面板与后端二进制同版发布，复用现有操作端点和网络策略。归档访问复用已配置的文件根与范围，
不要求为这些根注册仓库或索引。回滚时同步回滚 Web 静态资源和二进制，旧二进制无法识别新的研究操作请求。

## 固定 delta 预算失败恢复

单文件事实无法装入任务固定 byte/row quantum 时，返回
`resource_budget_exceeded`，并在该轮进入 dead letter。本次不增加 schema
migration、运行时目录或预算。既有 queued/retrying 任务在下一次 fenced attempt
中采用新分类；失败目标不会替换已发布事实。临时容量拒绝仍采用有界重试和退避。

保留任务与 checkpoint 历史，在新提交中修复或拆分源文件，再跟踪精确 head 的任务。
`repo index --reset` 只按原输入和预算重新排队未完成任务，不会取代旧目标或复活
dead letter。旧二进制可能把永久超限报告为 `qos_rejected`，消耗剩余重试次数；
已终结记录不会自动复活。升级或回滚不需要直接修改数据库，也不应并发运行新旧 worker。

队列准入必须通过规范化 incremental-clone checkpoint token 识别带 fence 的任务残留，即使终态任务审计已被有界清理。这类 token 只能在 durable publication fence 下写入，不能因为所属任务结束就变成直接 writer 的权限依据。准入最多扫描 64 个 scope 加一个溢出哨兵，保留 scope 容量与 retention 约束；真实 direct checkpoint 和畸形 token 仍须阻止抢占。恢复回归同时覆盖永久失败之前与之后提交后继任务。

代理兼容与 health 预算修复不改变数据目录或 schema。升级后 `host:port` 代理自动规范化，非法代理以 `invalid_proxy` warning 回退直连；要求强制代理的服务须修正 warning 后再恢复出站工作。服务管理器可注入 `RELAY_KNOWLEDGE_HEALTH_STORAGE_BUDGET_MS=5000`（1–30000ms，默认 500ms），修改后重启托管服务并核对 `status`/`health` 的生效值。回滚前将代理写为完整 HTTP(S) URL，旧版本仍使用固定 500ms 且不识别新 warning/建议字段。health 的维护建议为只读诊断；checkpoint 应安排在维护窗口，禁止删除 WAL 以规避健康超时。详见[高级配置](../01-user-guide/12-advanced-configuration.md)。

热刷新 HTTP timeout 不会放宽当前进程的健康响应上限，因为已有监听器仍可能保留旧值；需要更长健康预算时重启托管服务以同步监听器和 runtime。该预算包含快照后的 profile 读取。

健康诊断 profile worker 在文件系统挂起时保留唯一读取槽，后续探测提示 pending/stale。先恢复挂载或文件系统，再由服务管理器重启以恢复卡住的进程资源；升级/回滚不迁移 profile 文件或缓存。
