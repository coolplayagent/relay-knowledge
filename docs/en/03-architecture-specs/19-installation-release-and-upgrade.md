# Installation, Release, and Upgrade

[English](../../en/03-architecture-specs/19-installation-release-and-upgrade.md) | [中文](../../zh/03-architecture-specs/19-installation-release-and-upgrade.md)

> Document version: 3.19
> Date: 2026-12-16
> Scope: Book 3 architecture and algorithm whitepaper

## 1. Design Conclusion

Installation and release are part of product architecture. Stable releases are verifiable, rollbackable, uninstallable, and diagnosable. Binary install paths and runtime state are separate. Background services are managed by platform service managers.

## 2. Release Channels

- GitHub Releases publish cross-platform prebuilt archives, checksums, and release notes.
- crates.io keeps `cargo install relay-knowledge` working.
- Homebrew, Scoop, winget, or distro packages reference artifacts from the same release tag instead of rebuilding divergent snapshots.
- Release tags use `vX.Y.Z`, `X.Y.Z`, or matching prerelease forms such as `vX.Y.Z-rc.1`; the numeric version must match `Cargo.toml` and `Cargo.lock` before the tag is pushed. Manual dry-run dispatches validate the same version contract without publishing crates.io or GitHub release artifacts, and the workflow default dry-run tag must be updated with each release version bump.
- The v1.1.17 release pins `Cargo.toml`, `Cargo.lock`, CLI skill metadata, and the release workflow dry-run default to `1.1.17`; publishing remains tag-driven and starts only after pushing `v1.1.17` or `1.1.17` to GitHub. This version introduces the Repository Map v4 recent-only history contract. Keeping source development ahead of crates.io stable prevents unreleased behavior from sharing a version number with an incompatible published binary.
- The v1.1.17 release includes matching English and Chinese Pages release notes and homepage links. Push the reviewed release commit to `main` to trigger Pages, then push `v1.1.17` at that same commit to trigger Release. Verify both Actions runs, the six platform archives, CLI skill archive, checksums, crates.io version, and deployed release pages before declaring publication complete.
- The v1.1.18 release aligns the manifest, lockfile, CLI skill metadata, and workflow dry-run default at `1.1.18`, with matching English and Chinese Pages release notes. Push one reviewed commit to `main` and verify Pages, run the `v1.1.18` dry-run Actions, then push a tag at that same commit after validation. Verify Release, crates.io, CLI skill publication, six platform archives, checksums, release notes, and both deployed language pages. The [1.1.18 release notes](../../../pages/en/releases/1.1.18.html) cover schema 9 Maven projections, Windows account-SID data paths, and rollback backups.
- The v1.1.19 release aligns Cargo, CLI skill metadata, workflow inputs and bilingual Pages with the atomic map/research and software-feedback capabilities. Run the existing local gates and publish dry run, then publish the same reviewed commit on main and as tag v1.1.19; the tag workflow verifies quality, packages six platforms, publishes crates.io, and emits checksums and attestations before GitHub Release publication. Verify both deployed language pages and the downloaded skill bundle. Preserve the private feedback journal and repository-owned research artifacts during upgrades and rollback; see the [1.1.19 release notes](../../../pages/en/releases/1.1.19.html).
- The v1.1.20 patch aligns Cargo, CLI skill metadata, release workflow inputs and bilingual Pages for staged delta admission and queue recovery. Run local gates before pushing the same commit to main and tag v1.1.20; Release verification runs `cargo publish --dry-run --locked` before any publication, including when local registry access is unavailable. Verify Release, crates.io, all six platform archives, the CLI skill bundle, checksums, attestations and both deployed pages. No schema migration or runtime directory is added. Preserve durable tasks, leases, checkpoints and retry deadlines across upgrade; 1.1.19 rollback can reproduce the admission failure. See the [1.1.20 release notes](../../../pages/en/releases/1.1.20.html).
- The v1.1.21 patch synchronizes Cargo, CLI skill metadata, workflow inputs and bilingual Pages for permanent index-task failure recovery, bounded SQLite impact queries and intersected source-fallback path scopes. After local gates pass, push the same commit to main and tag v1.1.21. Release verification retains the package and locked publish dry-run gates before publication. Verify both Actions, crates.io, six platform archives, the CLI skill bundle, checksums, attestations and both live pages. No schema migration or runtime directory is added. Preserve terminal task/checkpoint history; repair oversized source artifacts in a new commit instead of resetting dead letters. See the [1.1.21 release notes](../../../pages/en/releases/1.1.21.html).
- The v1.1.22 patch synchronizes Cargo, CLI skill metadata, workflow inputs and bilingual Pages for proxy compatibility and bounded health diagnostics. After local gates pass, publish the reviewed commit to main, verify Pages, and push v1.1.22 at the same commit. Release verification retains package and locked publish dry-run gates before publishing. Verify both Actions, crates.io, six platform archives, the CLI skill bundle, checksums, attestations and both live pages. No schema migration or runtime directory is added. Preview both languages on desktop and mobile; long inline configuration identifiers wrap without widening the page. Preserve runtime state, restart managed services after changing their health budget, and restore complete HTTP(S) proxy URLs before rollback. See the [1.1.22 release notes](../../../pages/en/releases/1.1.22.html).
- The v1.1.23 release aligns Cargo, CLI skill metadata, workflow defaults and both release pages. Run local gates and a publication dry run, push to `main`, verify Pages and then push `v1.1.23` at the same commit. Verify six platform archives, the skill, checksums, attestations, crates.io and both live pages. Apple Silicon builds use `macos-15` and Intel builds use `macos-15-intel`. The lockfile updates the yanked `pin-project-lite` 0.2.17 to 0.2.19. `Cargo.lock` also updates `rustls` from 0.23.45 to 0.23.46. The browser test environment updates `certifi` from 2026.4.22 to 2026.11.20 in `uv.lock`. The [1.1.23 notes](../../../pages/en/releases/1.1.23.html) cover backup, the nullable `okf_projection_v1` column, `call-sites-v6`, reindexing and rollback.
- The [1.2.0 release](../../../pages/en/releases/1.2.0.html) adds a [paired CLI Skill evaluator](../05-benchmarks/16-cli-skill-swebench-ab-evaluation.md) in the source checkout. It is optional and runs separately from the CLI and system service. Upgrades from 1.1.23 preserve the schema, fact version, paths, service definitions and uninstall behavior. Back up the database and shards together. Restart the managed service and verify the expected repository commit. For rollback, stop writers and restore the previous executable and matching backup. Start new evaluator runs in a separate output directory.
- Release input validation checks the requested tag against the Cargo manifest and the unique local package in the lockfile, then checks documentation, Linux ABI policy and CLI Skill metadata. A manual dispatch reads the tag from an environment variable and cannot publish. The workflow default tracks the Cargo version. A stable release can proceed directly from a verified main commit after local locked publication validation and the Pages deployment. Push the matching tag at that same commit.
- After validation, Rust verification and six platform builds run in parallel. Verification keeps formatting, locked Clippy, all-target tests, locked packaging, a single `cargo publish --dry-run --locked` and a clean checkout check. Both Linux and Windows x64 archives feed the CLI Skill build. A stable crate publish waits for all verification, builds and the Skill bundle. GitHub publication requires successful crate publication for stable tags. Only prerelease tags skip the crate. ClawHub follows the GitHub release. The [verification record](../06-verification/20-release-gates-2026-12-15.md) describes the checks.
- The 1.2.0 Pages workflow uses a distinct artifact name for each run attempt. Upload and deployment share the name. A read-only query of the current run must find one unexpired artifact with that name and the upload step's ID. The visibility check allows five requests of at most ten seconds each and up to fifteen seconds of backoff in total. On failure, investigate and retry. Earlier attempts can retain their artifacts.
- The [1.2.2 release](../../../pages/en/releases/1.2.2.html) speeds up large field copies and reference group rebuilds. Check the Cargo, CLI Skill and workflow inputs in the [release verification record](../06-verification/22-index-upgrade-2026-12-16.md). Push the release commit to `main`, check both Pages editions and push `v1.2.2` for the same commit. Verify checksums and provenance for six platform archives and the Skill, installation from crates.io and the live release notes.
- Upgrades from 1.2.1 can use published indexes and resume existing logical cursors. The schema, services, runtime paths and uninstall procedure are unchanged.
- Before returning to 1.2.1, pause new work, finish any task that is copying feature flags, copying chunks or rebuilding reference groups with the current worker, and keep a consistent backup. Check `task.state=succeeded`, `checkpoint.state=completed` and `repo status` for the expected commit. The exit code alone can miss a failure.
- If 1.2.1 takes over a new cursor, the task enters `dead_letter` with `checkpoint_invariant`. The previous published scope remains in place and the repository may report stale data. Stop writes, preserve the failed copy and restore a consistent backup from before takeover into a separate directory. Finish the task with a worker that understands its cursor and verify the result. Retrying or switching to a full index can still encounter the old task and checkpoint.
- The [1.2.1 release](../../../pages/en/releases/1.2.1.html) speeds up historical copying and derived index rebuilds. It preserves published 1.2.0 indexes, the schema, runtime paths, service definitions and the uninstall procedure. Before downgrading, use the current worker to finish or cancel tasks using temporary cursors. Push the [verified release commit](../06-verification/21-incremental-index-release-2026-12-15.md) to `main`, check both Pages editions and push `v1.2.1` for that commit. Verify checksums and attestations for six platform archives and the Skill, the crates.io version and the GitHub release notes.
- Release verification still runs every test target and feature. Test compilation uses one Cargo job and omits test-binary debug information to bound peak compiler memory on hosted runners; it does not skip tests, change assertions, or alter the product release build.
- macOS x64 release jobs must use an active Intel runner label, such as `macos-15-intel`, rather than retired `macos-13` images. Artifact upload/download and attestation actions must stay on Node 24-compatible releases so the release workflow remains runnable after GitHub-hosted runner runtime migrations.
- The repository Pages site must be enabled once with `build_type=workflow` by an administrator. The Pages workflow uses Node 24-compatible `configure-pages`, `upload-pages-artifact`, and `deploy-pages` releases and must not ask its scoped `GITHUB_TOKEN` to create or enable the site on every push. Before uploading, it derives the package version from `Cargo.toml` and requires matching English and Chinese release pages, index links, GitHub Release links, and crates.io links; a stale or one-language-only release surface fails deployment instead of silently publishing an older version.
- Linux GNU release jobs must build `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu` artifacts natively on architecture-matched GitHub-hosted runners in digest-pinned manylinux 2.28 x64 and ARM64 containers. Each container must assert its actual glibc is 2.28 before building and start the new binary in-container; the release fails if the resulting ELF requires any `GLIBC_*` symbol newer than 2.28. The CLI skill Linux x64 bundled asset must pass the same ABI check after packaging.
- OpenTelemetry dependencies form one release compatibility family: `opentelemetry`, `opentelemetry_sdk`, and `opentelemetry-otlp` use the same minor release, and `tracing-opentelemetry` uses the corresponding integration release. Dependency automation must update and validate the family together; a release candidate must not contain duplicate OpenTelemetry core or SDK major/minor lines. The current security floor is `opentelemetry_sdk` 0.32.1, which rejects W3C Baggage values above 8,192 bytes and stops after 64 list members as required by GHSA-w9wp-h8wv-79jx / CVE-2026-48504.
- The XML parser security floor is `quick-xml` 0.41.0, which keeps duplicate-attribute checking linear and caps namespace declarations per element as required by RUSTSEC-2026-0194 and RUSTSEC-2026-0195. Informational unsoundness warnings with an available patch are upgraded in the lockfile rather than ignored.
- Release archive attestations use the generated `checksums.txt` as their subject manifest, so GitHub artifact attestations cover the same archive digests that users verify locally.
- CLI version discovery uses configurable dual sources: GitHub Releases and crates.io. Detection must go through the `env`, `paths`, and `net::http` boundaries, inherit proxy, TLS, timeout, and runtime-cache policy, and ordinary commands may only notify about newer stable versions rather than silently replacing binaries.
- GitHub Releases include a `relay-knowledge-cli-skill-<tag>.tar.gz` skill artifact built from `skills/relay-knowledge-cli`; its version follows `Cargo.toml` and is written into generated `SKILL.md` metadata as numeric semver. The GitHub Release artifact includes a root-level `README.md`, Linux x64 and Windows x64 binaries under `assets/`, and the skill instructs agents to prefer the matching bundled asset whenever `version --format json` succeeds. Agents use `PATH` only as a fallback, when the host Linux glibc is older than the bundled asset baseline, or when the user explicitly requests the system install. When `CLAWHUB_TOKEN` is configured, the workflow publishes the same versioned instructions and references to ClawHub without embedded binaries because ClawHub limits individual files to 10 MB; the missing-asset path deliberately resolves a verified GitHub Release or crates.io installation. This skill-over-CLI artifact is separate from MCP protocol packaging.
- The release workflow checks that the snapshot and graph guide `references/evidence-workflows.md` is nonempty in the skill source and present in the archive. The skill artifact also includes Draft 2020-12 `knowledge-map.schema.json`, `codespec-map.schema.json`, and `business-glossary.schema.json`. Metadata gates parse all three, protect Knowledge Map v4 map/shard/redirect branches and recent-history bounds, the CodeSpec typed directory root, Business Glossary v1 bounds, representative positive/negative examples, and the unknown-field compatibility policy. GitHub Release archives must explicitly contain all schemas. Directory-based ClawHub publication includes them automatically. Schema acceptance never replaces `map validate` and never authorizes direct edits to generated artifacts.

Knowledge Map schema rollout is release-gated. PR CI validates the repository map with the current source binary and the latest stable crates.io binary, publishing the complete result as an artifact. Stable releases before `1.1.17` are recorded as `staged_pending_reader_release` when they cannot read the visible v4 CodeSpec and Knowledge maps and the source version is newer; a same-version mismatch is an `incompatible_same_version` hard failure. Once stable reaches `1.1.17`, any incompatibility is a hard failure. A later writer schema may become the default only after the preceding stable reader accepts it. This gate is diagnostic and never rewrites the repository map or silently upgrades an installed binary.

Repository Map v4 uses visible `codespec/` and `knowledge/` roots and stores only an `omitted_through` checkpoint plus the latest 16 history entries in each root. The reader release must precede the writer migration release. Migration publishes `knowledge/knowledge-map.yaml` last, then writes a v4 redirect to `.knowledge/knowledge-map.yaml`; old readers fail explicitly. No repository map history directory or data-level rollback command remains. Older audit and recovery state comes from Git or a repository backup. Repository `docs/` content is not moved automatically, and uninstall never removes either repository-owned map directory.

Before forward migration copies any legacy artifact, it reads the live root without following links and validates the complete legacy graph under the legacy policy; a raw redirect, corrupt referenced artifact, symlinked tree directory or entry, unsafe destination, or conflicting immutable target fails closed before the visible root is published. Referenced archive chains are validated before v4 publication. The writer then republishes the same v4 root when necessary so both the current and `.previous` reader roots no longer reference archives. Only then may it retire history files. Cleanup is confined to the owned contract directory, accepts only regular files with exact generated archive/index names plus its owned reader-grace marker, and starts a 60-second grace period before removing any archive so readers that observed the preceding root can finish. Each later attempt removes at most 1,024 files. If more remain, the committed map mutation still returns success, emits an observable pending-cleanup warning, and lets the next `map init` continue; `map validate` remains invalid until cleanup finishes. Unknown entries, directories, links, or path escapes fail closed without being removed; when discovered after durable root publication, they are reported as post-commit maintenance state rather than retroactively failing the committed mutation. Legacy-namespace history is removed only when its live root is absent or a supported redirect; a live legacy manifest retains every archive it may still reference. A crash during grace or between batches leaves a valid v4 root and resumes idempotently. Topic-shard GC continues to retain refs from current and reader-fallback roots.

The v4 migration has no data-level rollback surface. Recovery of repository-owned map content uses Git or an operator backup, while binary rollback requires restoring a pre-migration map snapshot before starting an older writer. Redirect recovery remains crash-safe and resolves the glossary URI from the retained map route before replacing the legacy root. A legacy-root business route may use either its historic `.knowledge/business-glossary.yaml` URI or the canonical `knowledge/glossary/business-glossary.yaml` URI. Every current Knowledge Map mutation acquires the legacy lock before the current lock and holds it through the final legacy-state probe and publication, preventing a legacy writer from creating a second writable root. Directory mutations preflight the legacy snapshot and repair reserved repository routes in the migrated v4 snapshot.

Repository maps are repository-owned, versioned contracts rather than platform runtime state. Writers use ignored, marked OS advisory-lock inodes and unique prepared names; no-follow reopening rejects symbolic links, reparse points, and non-files. Crash-residue scanning is bounded, preserves active or unknown entries, and never steals an unmarked lock that an older writer may own. Stop old writers before upgrade and commit or back up the complete map contract first. V4 removes only verified generated history archive/index files during migration; it does not delete authored documents, topic shards still referenced by a reader root, or other repository content. Uninstalling the binary or service never deletes repository-owned map content.

Legacy v2/v3 roots with archive chains remain readable long enough for validation and forward migration. `map validate` is read-only and reports corrupt chains or missing legacy indexes without changing disk state. `map init` or `map migrate --type knowledge --to-v4`, under the repository writer lock, validates the referenced legacy chain, publishes v4, and performs the bounded cleanup described above. V4 never creates new archive or index nodes. `map history` without `--from` begins at the earliest retained entry; an explicit version at or before `omitted_through` returns an unavailable-history error. Long-term audit retention is an explicit Git/backup responsibility rather than unbounded product storage.

After upgrade, run `map init` to resume obsolete topic-shard cleanup without manufacturing a content update or history entry. Recovery-root references remain protected; retirement has a 60-second grace and each attempt processes at most 1,024 unreferenced regular shards, with later init calls continuing the work. Equal-field source updates no longer consume source/map versions or write new shards; required legacy migration still runs. This optimization changes neither the schema nor the SQLite layout and requires no database rebuild. Git/backup boundaries for uninstall and rollback remain unchanged.

## 3. Installation Experience

Installers or install scripts support version selection, install directory selection, dry run, checksum verification, service-definition generation, failure rollback, and uninstall plans. Runtime data is not written to release extraction directories by default.

The service deployment installation experience must state the selected topology explicitly: `embedded_cli` installs no resident service, `resident_single_process` installs one platform service, and `resident_partitioned_sqlite` also includes the shard directory in backup/migration/uninstall confirmation. `service plan install|upgrade|rollback|uninstall --format json` must list the primary database, config/state/log/cache paths, service definition path, service name, permission requirements, failure rollback plan, and partitioned shard-directory coverage requirements in `runtime_state_paths`, `lifecycle_steps`, `rollback_steps`, `permission_requirements`, and `warnings`. `service lifecycle <action> --dry-run` is the default auditable output; only explicit `--execute` may write service definitions, checkpoints, or install directories and invoke systemd, launchd, or Windows Service commands. Future `split_worker_preview` generates separate control-service and worker-service definitions with each process's permissions, environment variables, logs, and shutdown behavior.

Installed resident services must also make the commit-loop policy explicit. `RELAY_KNOWLEDGE_WATCHER_ENABLED` controls both source watching and Git HEAD reconciliation; `RELAY_KNOWLEDGE_WATCHER_COMMIT_RECONCILE_INTERVAL_MS` defaults to `5000`. The service definition, lifecycle plan, and doctor output must preserve or explain these values so a shell-only export is not mistaken for installed configuration. The reconciler uses bounded periodic checks and durable code-index tasks under the platform service manager; installers must not add repository-specific Git hooks or unmanaged polling processes.

Web Knowledge Map requests name a registered repository explicitly. The installed service resolves that identity from managed repository state and never uses its process working directory as an implicit repository. Upgrading from the earlier cwd-bound behavior requires registering each repository that the Web workspace will query; no repository files are moved, and rollback only restores the earlier selection behavior.

Release packages that carry Web assets publish the Software page together with the schema-version-6 binary from the same tag; a new frontend must not be mixed with an older software API. The page lists only managed repositories with completed scopes and introduces no runtime directory, credential, or background process. Until projection rebuild completes after upgrade, it exposes stale/degraded state as-is. A binary-only rollback can restore the earlier frontend but does not reverse a completed projection migration.

The implementation keeps this contract auditable through explicit ownership: lifecycle step policy remains in `application::service::lifecycle_plan`, while service-definition rendering, platform permissions, and systemd/launchd/Windows Service commands live in `lifecycle_plan::platform_service`. CLI and resident-service bootstrap capture the running executable path once and inject it through typed `ProcessRuntimeConfig`; preflight, copy, upgrade, rollback, and checkpoint recovery must reuse that value instead of looking up process state again. Changes to either boundary must preserve the same dry-run plan and execution contract across all supported platforms.

Exact code-source fallback is implemented inside the product and must not require `rg` at runtime. Agent-facing setup notes may mention bounded `rg` or `grep -RIn` as manual inspection tools, but installers must not make recursive grep a service dependency or a replacement for indexed query behavior.

## 4. Runtime State

New Windows installations default to `D:\relay-knowledge\users\<user-sid>\data`,
containing `relay-knowledge.sqlite` and shards under `stores/repositories/`.
The user SID comes directly from the current Windows process token through
`OpenProcessToken` / `GetTokenInformation` and the safe WinSafe advapi wrapper,
so account identity survives profile and LocalAppData relocation without a script engine.
The paths boundary locates PowerShell through the OS `GetSystemDirectoryW` API
(using the MSRV-compatible WinSafe kernel wrapper), never through SystemRoot or
PATH. Its child receives only OS-derived SystemRoot/WINDIR and the system module
directory, excluding inherited module/profiler injection settings. Noninteractive
commands use a 10-second deadline per process, a 4096-byte output cap, and child
termination on timeout or cancellation. No process environment values or account
names serve as SID fallbacks. Other Windows runtime directories retain AppData/TEMP defaults; Linux and macOS defaults are
unchanged. Data-directory precedence is `RELAY_KNOWLEDGE_DATA_DIR` >
`RELAY_KNOWLEDGE_HOME/data` > existing Windows LocalAppData data directory > new
platform default. Environment overrides must be nonempty absolute directories
without `..`. New installations require a writable D: directory or an explicit
override. `RuntimePaths::resolve` requires an explicit Windows data/home override;
application startup uses `resolve_for_runtime` to obtain the SID and preserve
existing storage through at most
two asynchronous metadata probes, each in a terminable native child of the running
binary with a five-second deadline. The internal `--internal-windows-storage-probe`
mode calls `GetFileAttributesW` and exits before CLI configuration or storage startup.
The helper inherits no environment, accepts one bounded path, and returns bounded output.
CLI bootstrap registers its own absolute executable once; embedded library hosts
must call `paths::initialize_windows_probe_executable` with the installed CLI before
Windows path discovery, preventing accidental recursion into an arbitrary host.
Legacy discovery and lifecycle existence probes therefore do not require PowerShell. Filesystem I/O stays in that child, so a hung redirected
LocalAppData path cannot leave a detached Tokio blocking task delaying shutdown.
Explicit data/home overrides bypass discovery. Missing legacy directories select
the new default; existing legacy directories and symlinks remain selected.
Non-directory paths, inspection errors, or timeouts fail visibly. Two existing
old/new directories require an explicit data override instead of guessing which
store is authoritative. No database is opened or moved during path resolution.

Path resolution retains the selected SID policy without creating directories.
The factory serializes initial ACL verification with an async mutex. Read-only
diagnostics never authorize a later SQLite open: every factory open revalidates.
After a successful open, the factory retains an actual read-only control connection
for topology snapshots; it never treats a cached permission result as authorization
for another pathname open. Cold topology reads validate their control database,
recovery files, and ancestors before each fresh connection. Missing managed control
files fail visibly on those path opens. This targeted check avoids unrelated shards.
The synchronous partitioned entry point validates its control pathname with
open-or-create policy before creating directories, opening SQLite, or running any
schema migration. Immediately before SQLite opens, its factory creates the SID directory and `data`
child with a protected DACL owned by the creating account, LocalSystem, or the
Administrators group for delegated provisioning. It grants inheritable full
control only to the account, SYSTEM, and Administrators. ACLs apply atomically at directory
creation. Existing private directories and payload files must explicitly grant full control
to all three principals, with both inheritance flags on directories. Deny ACEs
(including group denies) and applicable ancestor deny ACEs are conservatively rejected
rather than guessing effective group membership. Existing directories must already satisfy that policy; the storage boundary never
silently rewrites permissions or adopts a permissive directory. Ancestors are
checked from the volume root downward (at most 32): reparse points, untrusted
owners, and grants allowing other accounts to delete, change attributes, change
permissions, or take ownership are rejected. Volume ancestors may allow child
creation; the two application-owned shared ancestors permit ordinary accounts
only read/traverse rights, preventing SID-directory squatting. Existing payloads are also validated, including
SQLite databases, WAL/SHM/journal files, repository directories, and shards.
Files with untrusted owners or foreign allow ACEs and all descendant reparse
points are rejected; directory inheritance alone is insufficient for moved files.
The initial walk enumerates lazily with limits of 65,536 entries and 32 levels,
within the ten-second process deadline. Hitting a limit fails explicitly. Each
first shard open additionally validates its own path components and sidecars in
the existing blocking worker, owned by `catalog::store_access` and using the bounded async child process; cached
shard handles skip that extra launch. The shared cache lock is released during
security checks so unrelated cached repositories are not held behind them. Fresh shard diagnostic connections perform
one request-scoped tree validation for full graph inspection. The active-shard
list comes from the retained control handle with a 1,024-shard cap, checked before
filesystem work; exceeding it fails explicitly. Once its worker is admitted, the
request validates the tree exactly once and consumes its read-only shard opens
there, without another PowerShell process per shard. Managed trees retain full
ACL checks; LocalSystem legacy/custom trees receive bounded reparse checks.
The result never authorizes another request or writable open. Missing shards
remain labeled errors and are never created. Cancellation terminates an active
security child or stops before the next shard; only one SQLite reader is open
at a time. The bounded health path (500ms by default, configurable through
`RELAY_KNOWLEDGE_HEALTH_STORAGE_BUDGET_MS`) instead
reads the retained control pool and cached shard handles, preserving aggregate WAL,
maintenance diagnostics and repository totals for warm shards. If any active shard
has no cached handle, health returns stale, unhealthy `storage_cold` diagnostics
without launching ACL checks, writable opens, or a full-inspection fallback.
Business requests validate and open cold shards; repeated health probes do not
warm them. Use status/doctor for the read-only missing-shard inventory. Health
never repeats a full payload scan. Each first publication-fence `ATTACH` separately
revalidates the control database, sidecars, and ancestors immediately before SQLite
attaches it; subsequent fenced mutations reuse the attached handle.
Every fresh catalog read/write connection also recovers the reserved SID policy
from its pathname and rechecks the database, sidecars, and ancestors immediately
before opening. The same worker boundary guards repository-import attachments;
full inspection uses the request-scoped batch above. Cold factory topology reads keep their
cancellable async validation immediately before the read-only worker open; they
do not launch a second security process inside that worker. Path decoding is capped at 4096
bytes; security checks remain bounded child processes. Retained connections do
not authorize later pathname opens, and health continues to use cached handles.
Synchronous entry points do not require an ambient Tokio runtime: a scoped
security thread owns its current-thread runtime and joins before return. Only
one such worker/child is admitted. Up to 16 waiters use a condition variable
with an 11-second admission deadline; ordinary overlap waits for the active
check. Queue overflow or admission timeout returns observable `Busy`. These APIs remain blocking; async applications
use the factory/SQLite worker boundaries. Cold topology diagnostics retain
cancellable async admission; health never uses this synchronous worker to warm shards.
Read-only checks never provision directories or repair existing ACLs.
A missing or insecure D: volume fails visibly when storage is opened;
an administrator must initially provision missing shared `relay-knowledge` and
`users` ancestors. Creation atomically assigns an Administrators owner and a
protected DACL: SYSTEM/Administrators have full control; Authenticated Users have
read/traverse rights on that shared directory only. Existing shared roots owned
by an ordinary user, inheriting ACLs, or granting ordinary accounts creation/write
rights are rejected without repair. Each SID directory requires initial elevated
administrator or LocalSystem provisioning; ordinary users subsequently use their
private directories and cannot create siblings. Elevated administrators can
validate or provision a different installer's SID path, using the Administrators
group as owner for newly created directories while preserving the original
account's full-control grants. Other ordinary accounts remain unauthorized.
The volume and other ancestors must also meet the shared trust policy. Users may
instead explicitly choose a private location. HOME/DATA overrides outside the reserved SID layout and retained legacy
storage keep their operator-managed ACL policy. Windows service preflight also
checks those paths, all ancestors, and SQLite recovery files for reparse points
without rewriting their ACLs. LocalSystem repeats this check at startup and
before fresh catalog/import/diagnostic opens, so replacing a legacy directory
with a junction after installation cannot bypass service admission. User-mode
legacy discovery still accepts retained directory links. Service checks require
Windows PowerShell 5.1 and use the same bounded process deadline.
Win32 trailing-period/space, parent traversal, device, and short aliases of the
reserved D: root are rejected before SID policy recovery. UNC and volume-GUID
roots are unsupported, including administrative shares and extended UNC paths;
Windows storage requires an absolute local drive-letter path. The reserved
`D:\relay-knowledge\users\<user-sid>\data` layout always restores the original SID
policy, including explicit overrides pinned in service definitions. Each new
service process therefore checks existing ACLs and reparse points again before
opening SQLite; lifecycle preflight cannot replace this startup check. Only the
original account, LocalSystem, or an elevated administrator can access this managed layout through the
storage boundary. LocalSystem creates missing private directories with itself
as owner while retaining grants for the original account, SYSTEM, and Administrators. Before executing install, upgrade, or rollback, the lifecycle boundary also
provisions or validates managed SID storage, before any service-manager step can
pin the directory as an explicit override and start LocalSystem. The plan warns
about this preflight; failure prevents service changes. This creates no SQLite
database. Dry-runs and uninstall skip this provisioning.
Before Windows upgrade or explicit rollback stops the live service, it also reads
the old installed definition or checkpointed definition (at most 64 KiB, XML depth
32, a single service root, no additional roots or non-whitespace text outside it,
no DTD or duplicate storage settings), resolves its pinned DATA_DIR/HOME with
DATA_DIR precedence, and validates that storage read-only. Missing old databases
and unsafe SID ACLs or junctions fail before service changes, even when the
current runtime selects another directory. The old definition must pin storage;
preflight never provisions a missing rollback database. The database pathname must
identify a regular file; directories and reparse/symlink entries fail preflight. Startup repeats validation.
Executed install/upgrade/rollback also reject a file at the data directory or any
ancestor on Linux/macOS before mutating lifecycle steps. Dry-run plans and
uninstall remain storage-free; a missing directory can still be provisioned later.
The native Windows CI gate also runs restored-definition parsing and old/checkpointed
storage preflight regressions, including Windows drive paths, SID recovery, shared-owner
stability across principals, alias rejection, synchronous runtime independence,
replacement of a retained legacy directory by a link, validation before the first
control open, bounded concurrent admission, and read-only inspection capacity
and cancellation. Inspection also tests retained catalog reads without path
reopening and preserves shard-specific missing-database errors.
Native ACL regressions restore disposable fixtures from saved SDDL and verify
the persisted permissions and protection before later cases, independent of
Windows SDDL control-flag normalization, so injected permissions cannot leak.
The public `KnowledgeStoreFactory::validate_lifecycle_storage` hook defaults to a
no-op for catalog-free factories, retaining source compatibility; SQLite overrides
it to enforce its catalog and permission checks.
Lifecycle plans and execution inspect an existing control catalog read-only
without initializing graph storage or schemas. An active partitioned catalog with
`single_sqlite` selected fails before rendering or running manager steps; specify
`RELAY_KNOWLEDGE_STORAGE_TOPOLOGY=partitioned_sqlite`. Missing database paths
permit plans and uninstall without provisioning; inaccessible existing catalogs
fail visibly. Plans report graph version zero until storage is already open.
Generated systemd, launchd, and Windows service definitions pin both the selected
data directory and topology, so a fresh service does not lose that setting.
No ACL migration runs on uninstall or rollback. These rules use Microsoft's
[SID identity contract](https://learn.microsoft.com/en-us/windows-server/identity/ad-ds/manage/understand-security-identifiers)
[system-directory lookup](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/nf-sysinfoapi-getsystemdirectoryw),
[directory creation with security](https://learn.microsoft.com/en-us/dotnet/api/system.io.directoryinfo.create?view=netframework-4.8.1),
[file ACL inspection](https://learn.microsoft.com/en-us/dotnet/api/system.io.fileinfo.getaccesscontrol?view=netframework-4.8.1),
and [link attribute behavior](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getfileattributesa).

This default change does not alter SQLite schemas or automatically move old
`%LOCALAPPDATA%\relay-knowledge\data` databases. Upgrades automatically retain
that directory when present, keeping CLI/Web aligned with services that pinned
the original location. To relocate, stop the service and all writers,
back up and copy the main database, WAL/SHM files, and all repository shards
together, retaining the old copy. Service definitions must preserve the resolved
data directory; changing the installation shell environment alone cannot move
an existing service, so regenerate and apply its lifecycle plan. Rollback must
explicitly select the old directory and obey database backup requirements.
Uninstall still retains data by default. Path unit tests cover the Windows main
database/shard isolation, stable account identities, environment precedence,
legacy selection, conflicting directories, and probe errors. Integration tests
verify overridden persistence across CLI processes and reopen a populated legacy
graph through upgraded CLI/Web configuration for both storage topologies.
Native ACL fixtures restore saved access descriptors through a fresh FileSecurity
object, marking the access section modified before writing it. This follows
[.NET Framework ACL persistence](https://github.com/microsoft/referencesource/blob/main/mscorlib/system/security/accesscontrol/filesecurity.cs);
a descriptor that was only read does not persist a reset.
Native regressions remove each required principal and add account, service,
administrator, and Everyone deny rules to directories and files, asserting rejection
without ACL repair. Grant-removal fixtures rebuild explicit test ACEs because
[`PurgeAccessRules` preserves inherited ACEs](https://github.com/microsoft/referencesource/blob/main/mscorlib/system/security/accesscontrol/acl.cs#L2674); they read the persisted DACL back and
verify the intended revocation or denial before testing the validator.
Warm-health tests fail if a full payload scan returns, and topology
tests redirect future paths while verifying that the retained handle still reads its catalog.
The `windows-storage` PR job runs native PowerShell ACL checks, Windows Rust unit
tests, and legacy SQLite upgrade integration tests. It covers protected child/file
inheritance, persisted ACL preservation across validation, unsafe existing and ancestor ACLs, junction rejection, stable SIDs,
populated legacy stores, counterfeit SystemRoot/module/profiler settings, and
read-only validation without directory creation. Storage-factory and service tests
prove that policy failures precede SQLite open and lifecycle plans work with an
unavailable data path. A lifecycle preflight test covers install/upgrade/rollback
rejection before execution and dry-run/uninstall bypass, with external steps
removed so regression testing cannot change an installed service. Linux unit tests cover subprocess failures, output
limits, timeout, and cancellation; they do not impersonate a Windows token.

Configuration, databases, indexes, logs, caches, temporary files, and dead-letter data live in platform directories owned by `paths`. Upgrades preserve runtime state and explicitly run schema/index migrations. Early databases may have a `code_repository_schema_migrations` table containing only the `name` column; schema initialization must idempotently add `applied_at_ms INTEGER NOT NULL DEFAULT 0` before running retention, search-owner, or any other migration that writes a capability marker, without requiring operators to rebuild the database or add the column manually.
The code-search ownership v2 upgrade does not rewrite legacy FTS data during synchronous database open. Startup installs the non-replacing writer and exact metadata serving gate, marks existing scopes and their active repositories stale once under `search-owner-v2-writer-and-serving-gate`, and advances source-scope identity with the `search-owner-v2` fact component. The marker proves only that the writer and serving boundary are installed; it does not certify old or imported FTS rows. Every FTS `MATCH` read requires exact rowid/scope/kind/record/path metadata ownership, while an ordinary durable full-index task with its existing lease, checkpoint, and publication fence replaces the stale scope. Database import preserves search freshness only when the attached source has this marker, the complete search/metadata schema shape, every indexed metadata row joins one FTS row by rowid and full identity, and—when the scope is a fact-versioned Git snapshot—an identity matching the imported repository, tree, filters, and current fact version. Import and incremental clone enumerate the indexed metadata owner table and copy only those joined rows; they never reverse-count FTS through its `UNINDEXED` scope/kind columns. A raw FTS row without metadata is not copied or served and remains isolated for bounded `search_orphans` GC. A metadata-side orphan, duplicate owner identity, or affected-count mismatch rolls back repository metadata, facts, copied search rows, and scope publication together. A legacy import without that capability may retain base facts for recovery, but copies no search rows and is persisted stale with a full-reindex reason; an otherwise exact import with an old fact-version identity is likewise explicitly stale. Manual/custom non-fact scopes retain their compatibility contract. Upgrade and doctor output must not report search ownership fresh merely because database open, marker creation, or base-fact import completed.

Framework graph support is an additive derived-state migration. Schema initialization idempotently creates the framework-node and framework-edge tables and their bounded lookup indexes, then records `framework-graph-reindex-v1` while marking pre-capability code scopes and their active repositories stale. It does not synthesize Angular or Vue facts from legacy chunks during database open. Operators must run the normal durable full `repo index` workflow before requiring fresh `repo framework`, Web framework-graph, or `relay_code_framework` results; the existing lease, checkpoint, retry, and publication fence remain authoritative. Import preserves framework freshness only when the source schema contains these tables and indexes and the source carries the migration capability; otherwise imported base facts may remain available but the scope is explicitly stale. Binary-only rollback may leave the additive tables in place, while exact rollback restores the transaction-consistent database and shard set from before upgrade.
Partitioned incremental-base handoff revalidates the attached control scope inside the copy transaction. A stale or retiring scope, a durable GC job, or a legacy schema that cannot prove retirement state rejects the handoff before target metadata changes; operators must use a full index instead of cloning partial retirement state.
The commit-loop retention contract is runtime state. Each publication keeps the union of active and a rolling window of the two latest successes (normally including active), the latest successful incremental predecessor, the clean base of any active worktree overlay, plus unfinished task target/base scopes and repository-set pins. SQLite adds `retiring` scope state and durable GC jobs idempotently: logical retirement is atomic, while later maintenance transactions advance one scope-GC phase whose physical deletion is capped at 512 rows in aggregate across affected application tables of older facts, code FTS/search rows, software projections, checkpoints, workspace state, or scope metadata. Separate task-audit and commit-alias quotas cap primary cleanup at 2,048 physical rows per pass, plus at most one terminal GC-job bookkeeping row. Same-tree commits share content through a bounded 256-row commit-alias window. Finished task history is bounded to 128 succeeded and 64 failed/dead-letter/cancelled rows per repository, preserving the latest success for each retained scope. Upgrades resume persisted GC jobs; older binaries do not understand the retirement state and must not share the database or attempt to reconstruct pruned scopes from task rows. GC bounds live generations and makes freed SQLite pages reusable, but does not promise immediate OS-visible file shrink; physical high-water-mark recovery is a separate explicit, bounded compaction operation.

The GC-job schema additively gains a nullable `search_rowid_cursor` and the independent `scope-gc-search-orphans-phase-v1` capability marker. Marker-v6 fast-path validation requires the cursor column, the exact search-owner marker, and this phase marker, so a partially failed initialization retries even when the additive column and old global marker were already persisted; this does not rebuild unrelated BM25/code facts. The one-time phase migration preserves jobs at or before `search_documents`, but rewinds legacy jobs already beyond the newly inserted phase to `search_orphans` with a null cursor while retaining their deleted-row count, timestamps, and error; later phases are idempotent. The phase update and capability marker commit atomically, and once marked, current jobs that have completed orphan cleanup are never rewound. Upgrade, backup, and rollback must preserve both markers and the cursor with the database and WAL/SHM files. An older binary must not concurrently advance the same job because it cannot checkpoint this phase.
The repository-set migration adds the durable refresh-task queue plus its claim/capacity/audit indexes, and the overlay selector migration adds an idempotent virtual origin-path column with composite origin/target indexes during SQLite schema initialization. The managed service resumes eligible refresh tasks after upgrade. Manual refresh shares a 4,096-chunk, 16-MiB, 32,768-derived-item manifest budget across all members. Upgrade planning must budget for the one-time index build; rollback preserves the additive queue table, column, and indexes rather than deleting or rebuilding overlay facts. A legacy manual overlay above 8,192 edges is rejected unchanged before an unbounded delete, and whole-repository removal likewise rejects more than 64 affected sets or any affected over-cap overlay atomically. This release has no bounded repair command, so operators need a later upgrade-provided repair tool rather than assuming migration closes that cleanup path. These manual-set ceilings do not apply to the opt-in automatic-workspace cross-edge builder; scope GC bounds obsolete-state deletion but does not yet bound one such build.

SQLite graph-store schema marker v4 is an explicit forward migration of derived retrieval state. It recreates the global `graph_bm25` FTS5 table with an indexed, zero-weight `routing_key` containing a scope64 partition token plus a scope-qualified group token, and adds route state/document/group/term tables plus persisted global route-term document frequencies. Route documents contain document identity/kind/scope/path, `created_graph_version`, observable `label_gram_state`, group token, bounded term-count JSON, and an `fts_rowid NOT NULL UNIQUE` sidecar. Authoritative evidence, graph facts, code symbols, and code chunks do not change, so every v4 retrieval structure can be reconstructed from those sources.

The current document-write transaction updates `routing_key`, route sidecars, route-state document count, per-group collection frequencies, and persisted global document frequencies together. Fresh-open reconciliation checks schema, the `simhash10-topical4-indexed-scope64-partition-ascii-subset128b-256t-a1-docidlen1-v4` route fingerprint, freshness/version state, persisted semantic/vector generation markers, and authoritative/active-global/route-document/group/semantic/vector/state population counts. It intentionally does not perform an unbounded identity, per-row tokenizer, or aggregate deep scan on every open. Canonical identity and tokenizer consistency are checked during a reconstruction already triggered by another stale/schema/count condition; equal-count per-row drift alone does not trigger rebuild on open.

A reconstruction acquires a durable owner/expiry lease and publishes `building` together with a phase/cursor checkpoint and fixed semantic/vector rebuild plan, creates `graph_bm25_rebuild`, and resumes from the persisted checkpoint after an expired-attempt takeover. Transactions admit at most 128 documents, 4 MiB of estimated authoritative source bytes, 8,192 labels, and 8,192 links. A single document that exceeds one or more work budgets is isolated in its own transaction and emits a bounded-identity warning; this guarantees progress and is not an absolute per-document byte bound. The previous flat `graph_bm25` remains readable, while semantic, vector, and fuzzy lexical fallback pause during `building`. Bounded rowid-keyset cleanup removes stale label/semantic/vector rows afterward. Current evidence/code writers use an `IMMEDIATE` transaction and reject a write while the rebuild is active. After completeness verification, one short transaction renames active `graph_bm25` to `graph_bm25_retired`, promotes the shadow, publishes route state `fresh`, and records schema marker v4. The retired table is dropped only after commit, so a crash or rollback cannot publish a partial FTS generation. Upgrade planning must reserve time, WAL capacity, and temporary disk headroom for simultaneous active and shadow FTS generations, sidecars, and short-lived retired cleanup.

Schema marker v6 is an additive code-index publication migration. On first open, initialization idempotently creates `code_repository_publication_receipts` and its repository/scope lookup index even when the database was already current at marker v5. A receipt records the durable task, repository, target scope, publishing fence generation, and publication time; it is deleted with its task through `ON DELETE CASCADE`. Receipts are convergence and audit proofs, not authoritative code or software facts. Upgrade therefore requires the same exclusive-writer precondition but no source re-index. An older binary may ignore the additive table, but binary rollback does not retract a scope already published by the newer binary; exact runtime rollback still requires the pre-upgrade database checkpoint.

Schema marker v7 adds scoped ontology-identity columns to `entities` and idempotently creates `business_domains`, `business_terms`, `business_term_aliases`, `business_mappings`, and `business_knowledge_status`. These tables are projections derived from the version-controlled glossary; upgrade does not rewrite legacy label-only entity ids, which remain `untyped`. A legacy scope has no provably fresh business projection and must pass through normal durable `repo index`/`repo update` work under the same lease and publication fence before it can publish or be reused by same-tree adoption. Backup must include the main database, WAL/SHM files, and every repository shard. Binary-only rollback may ignore the additive tables but cannot restore projections superseded or pruned by the newer binary; exact rollback requires the transaction-consistent pre-upgrade runtime-state set. The repository-owned `knowledge/glossary/business-glossary.yaml` and map topic shard are outside that runtime backup and must be restored through Git or a separate repository backup.

Software projection schema version 6 was a separate derived-state compatibility migration, not the graph-store v4 marker. It retained version 5 coalescing semantics for repeated lockfile-derived components and idempotently added `ontology_version`, `source_coverage_json`, provenance completeness, freshness, conflict/entity/statement/diagnostic counts, and the `software_entities`, `software_statements`, and `software_ontology_diagnostics` tables. A legacy v1 `publish` checkpoint maps to the added ontology phase and cannot return success early.

Projection schema version 7 retains those tables and advances derived classification so conventional JSON/YAML OpenAPI and Swagger files materialize as `api_schema` file and API entities. Schema initialization marks every status below version 7 stale, advances the recorded version to 7, and records `software global projection schema changed; refresh required` when no earlier error exists. It neither rewrites authoritative code facts nor claims projection refresh completion. An affected scope becomes fresh only after fenced software-projection v2 completes reset, dependencies, SDK usages, lifecycle, files, topics, relationships, ontology, and publish. Upgrade and doctor output must distinguish “schema migration complete,” “API-schema projection rebuilt,” and “software projection fresh.” Rollback to a binary that understands only version 6 must treat the newer derived rows as incompatible and rebuild its own projection rather than editing authoritative code facts.

Projection schema version 8 removes duplicate compatibility-edge writes. Opening an older database marks its software projection stale; the existing fenced nine-phase repair rebuilds the projection and clears that scope’s legacy `software_relationships` rows. The empty legacy table and its index remain to support old import/retention cursors; ordinary bounded scope retention also reclaims old payloads. Opening a database does not bulk-delete rows or run VACUUM, and SQLite reuses freed pages without promising immediate file shrink. Counts and freshness are published through the same lease/checkpoint barrier. Stop the service before rollback to a version-7 reader: restore the transaction-consistent pre-upgrade database and all shards, or use a separate runtime home and reindex with the old binary. An old reader cannot consume the new empty compatibility table as a complete projection. Repository Map YAML stays at schema v4; no authored source or map history format changes.

SQLite graph-store schema marker v8 proves that the software ontology schema and scope-GC phase contract are installed. Upgrade idempotently creates occurrence, statement, and diagnostic tables and indexes and records `scope-gc-software-ontology-phase-v1`. A legacy GC job that had advanced beyond the inserted ontology cleanup stages is atomically rewound to `software_entities` while retaining its deleted-row count, timestamps, and error, then resumes under the existing 512-row aggregate transaction budget. Binary rollback may ignore the additive tables, but an older writer must not share the database concurrently with a v8 writer or an active v2 software checkpoint or GC job. Exact rollback restores the transaction-consistent pre-upgrade main database, WAL/SHM files, and every shard. SPDX, CycloneDX, and PROV-O exports are read-only derived interfaces; they create no separate runtime state and require no additional uninstall step.

The partitioned control catalog also performs an idempotent additive migration inside an `IMMEDIATE` transaction. It adds `state TEXT NOT NULL DEFAULT 'active'` and nullable `staged_task_id` to `storage_repository_shard_scopes`; legacy routes therefore remain active with no staged owner, while new publication attempts can remain invisible as task-owned staged routes until the control transaction activates them. No shard facts are rewritten. Binary-only rollback retains these columns, but an older writer that does not enforce active-only routing must not run while staged routes exist; exact rollback restores the pre-upgrade control database and its shard set together.

The query hot path reads persisted version/count/DF values rather than running full-table `COUNT` or `SUM`. For every actual query term it compares the persisted global DF with a business-column-only `MATCH` probe bounded to `df + 1`; every term must be at or below 20% of the corpus, and all probes together reserve at most 65,536 postings. Scoped FTS also intersects the scope64 routing token, while the ordinary SQL scope predicate remains the hard authorization check. Its single-FTS reader orders a bounded identity window by the hidden rank column and hydrates through the `fts_rowid` sidecar; exact ties across that window's cutoff do not promise deterministic membership. Historical unscoped fallback uses version-leading global indexes for authorized-corpus, label-state, and `label_lower` probes, while scoped indexes remain available. One deferred read transaction spans the complete graph search, so concurrent FTS activation does not split its SQLite snapshot. Tables existing is never enough to report routing as fresh.

Although `routing_key` has zero weight in the v4 scorer, FTS5 still includes it in document length and corpus average document length. The v4 numerical BM25 baseline may therefore differ from v3. The supported parity invariant is only that a document common to routed and flat execution over the same v4 table has a bitwise-identical score.

Existing v1.1.13-era code indexes may contain Markdown source windows whose leading or trailing whitespace was trimmed. The one-time code-index migration atomically marks scopes containing Markdown stale and records its migration marker, but a database schema migration cannot recover bytes that were not persisted. Repository-graph materialization therefore also verifies contiguous chunk byte ranges against the indexed file length and reports an explicit lossless/re-index error for an affected scope. Before using `repo graph` on that scope, the operator must explicitly run full `repo index`; incremental `repo update` rejects a stale base and does not perform this recovery. The normal durable task, single-writer lease, checkpoint, bounded retry, and freshness publication workflow rebuilds the Markdown windows. Installation or binary replacement must not report that this data refresh completed merely because schema initialization succeeded.

Local file-location indexes store SQLite/FTS5 state in the same runtime data
area. Installers and service templates must not default to scanning a whole
disk, Linux `/opt`, mounted volumes, or non-system Windows drives; those roots
are indexed only when the user configures them or passes them to the CLI.

When `RELAY_KNOWLEDGE_STORAGE_TOPOLOGY=partitioned_sqlite` is enabled, the main
database still stores control state and each code repository shard database
lives under `stores/repositories/` in the runtime data directory. Backup,
migration, doctor, uninstall confirmation, and rollback plans treat the main
database and shard directory as one runtime state set; they cannot move or
verify only the main database and then report upgrade success.
Shard catalog routes are relocatable and are resolved against the current
runtime data directory during restore, but this only works when the shard
directory is moved with the main database.

Partitioned code-index mutation also requires the managed durable-task path
after install or upgrade. Snapshot, checkpoint begin/resume, batch publication,
finalization, and workspace cleanup reject unfenced calls before creating or
changing a shard and direct callers to queue, claim, and use the current
publication fence. This is a runtime contract rather than a schema rewrite:
existing terminal task history and fence audit rows remain valid, while service
and CLI integrations that previously invoked partitioned storage directly must
migrate to the leased worker workflow used by production. `single_sqlite`
retains compatibility for a fresh, budget-admitted direct full snapshot and for
explicit unfenced compatibility calls. Every fenced clean incremental task,
small or large, uses the same durable clone and finalization protocol; a
worktree snapshot that cannot enter that protocol fails visibly without target
writes. Admission uses scope-leading owner indexes, exact FTS lookups and bounded
rowid intervals proven through those indexes. It never reverse-scans raw FTS. A base without the new nonzero fact proof returns typed
`DurableStagingRequired` before schema/fact/search mutation, and the application
falls back to a full staged task. Partitioned
control imports are metadata-only (one repository row and its canonical alias),
and a staged shard route is persisted before the first clone/checkpoint mutation
so a backup/reopen can locate and resume it. Raw unowned FTS rows remain isolated and
are handled by retention GC; repository-removal compatibility keeps its legacy
raw fallback until an independent global orphan lifecycle replaces it.

Future external graph/vector/storage backends or replicated SQLite backends are
also runtime state. Installers, doctor, and upgrade plans must record backend
kind, endpoint or local directory, authentication configuration source,
schema/index migration state, and rollback notes; replacing only the binary is
not enough to report data-plane upgrade success.

The query-index finalization plan is version 3 with 17 stable slots and stores its ordinal or repair cursor in the existing checkpoint `state`; it adds no schema column or marker. Version 2 had appended unit 16 to the frozen v1 plan. Version 3 preserves every name/owner/column ordinal but retires creation of unit 1, `code_repository_symbols_lookup`; it never creates or drops that index. If the name exists, every open and publication path still validates its exact legacy shape. If absent, only a v3 cursor or current coarse scan treats it as complete. Canonical v1/v2 subphase tokens and v2 regular/reference-search repair tokens remain readable with their original version preserved across writer quanta; a legacy token cannot advance through unit 1 without the physical legacy index. Current formatters emit v3 tokens. Every retained nonterminal coarse token is revalidated against the current plan, and a missing required descriptor is repaired at most one per transaction; the explicit stable resume code preserves the exact original phase across reopen. Software- and partitioned-publication repairs stay in finalization and skip parsing, and partitioned public projection cannot report them as completed. Historical terminal `completed` checkpoints remain unchanged; automatic terminal repair requires a separate durable leased migration.

Every database open performs only a read-only exact-shape preflight over indexes that already exist. Every fresh `Restart`, regardless of path count or later byte/row batch partitioning, may prepare only units 13 and 14 while the complete chunks owner is empty; if it is populated, both remain deferred. Every resumed session and every other descriptor stays with one-unit durable finalization. Direct snapshot/import writers prepare required empty-owner indexes before fact mutation and then require all required slots; a populated missing owner fails closed without changing the old active scope. Upgrade, rollback, backup, and doctor flows must preserve v1/v2/v3 checkpoint text verbatim, retain an existing retired unit 1 rather than dropping it, and never treat successful database open as proof that every required query index is complete.

The current schema adds exact-shape `code_repository_reference_search_progress`, grouped-owner, and grouped-manifest tables. Upgrade/open performs structural work only: an empty malformed derived owner is recreated transactionally, while nonempty incompatible data fails closed; it never scans runtime facts or raw FTS to infer completion. Canonical grouped-v2 cleanup/discover/build tokens require the matching progress row and exact frozen totals. Retained v1 cleanup/build state is migrated as projection version 1 and, only under the exact live lease/fence, atomically reset with its checkpoint to v2 cleanup page zero after re-deriving the stricter row/byte limits from the durable task budget. Installers and rollback procedures must preserve the database, WAL/SHM recovery files, checkpoint, progress, groups, and manifest as one unit while a task is unfinished. Rolling back to a binary that does not recognize grouped v2 requires first draining or explicitly cancelling/restarting the leased task with the current binary; operators must not delete owner rows or rewrite tokens manually. Publication and reconcile paths require the manifest to match the scope reference count, so retained coarse/post-publication state without a v2 manifest fails closed and is recovered by a new fact-versioned full task rather than being relabeled fresh.

Durable incremental cloning adds exact-shape clone progress and affected-path owners plus two checkpoint columns: `committed_fact_row_count INTEGER NOT NULL DEFAULT 0` and nullable `incremental_summary_json TEXT`. Initialization must ensure both checkpoint columns before it validates or repairs an active clone owner, so an upgrade interrupted between additive DDL and marker validation retries safely. New full batches maintain the actual cumulative fact proof in the same checkpoint transaction, including exact Maven effective-dependency delete/insert adjustment. A legacy or attached checkpoint imports the proof as zero and the receipt as null; zero remains sticky for a partially upgraded session and forces a later incremental request to full staging before target writes. A null receipt means generic summary recovery, not missing facts. A nonnull canonical receipt is bounded by the checkpoint budget and belongs to one task; it must be preserved with checkpoint/progress/WAL state until that task finishes, while a later same-content task clears it only in its fenced terminal adoption. Binary rollback must first drain or cancel any active clone/finalizer with the current binary and restore the transactionally consistent runtime database when exact behavioral rollback is required. Operators must not synthesize a proof, copy a receipt between tasks, delete clone progress, or rewrite `indexing`/`finalizing:*` tokens.

Storage-order cloning and grouped discovery reuse existing progress columns. They add no schema migration and leave published facts, FTS documents and v2 manifests compatible. The new worker resumes logical-key pages in their original order. During a proof or interval, preserve the exact clone cursor pair and the grouped cleanup cursor fields along with the task, checkpoint, database and recovery files. A worker from before this change rejects the temporary cursor shapes. Allowing it to claim a task with one of these cursors can send the task to the dead-letter queue with `checkpoint_invariant`. Before downgrading, let this version drain the task or explicitly cancel and restart it through the leased workflow. Never clear or rewrite an in-flight cursor by hand.

During partitioned upgrade recovery, receipt presence alone is not proof of eligibility. An inactive staged legacy raw `completed` checkpoint with a missing current descriptor is reopened to raw partitioned publication only by its exact leased task under a raw-token CAS, live fence, and catalog staged-owner check; an active historical `completed` checkpoint is never reopened by this path.

A rollback target that does not recognize query-plan v3 must first let the current binary drain the checkpoint to a recognized coarse or terminal state, or explicitly cancel and restart the leased task. Operators must never relabel a v3 token as v2 or delete the checkpoint to force rollback.

## 5. Upgrade and Rollback

For `--remote`, upgrade the service first when possible. Earlier clients could send `lang:`, `kind:`, `path:` and `name:` filters as separate fields. Earlier servers could drop those fields when parsing the remaining text. The updated service accepts both forms and the new CLI keeps the original query too. On the same commit compare the local and remote filters, symbol IDs and byte ranges. The transport change alone requires no index rebuild. Check call fact compatibility separately below.

The SQLite opener checks for `code_repository_files.okf_projection_v1` and adds this nullable text column idempotently on upgraded databases, including code shards. Use the normal service upgrade procedure with a backup. Existing rows stay SQL NULL. Opening a database performs no Markdown reparse or background scan. New parser batches populate the field and incremental clones copy it. JSON `null` records an examined non-concept. SQL NULL selects the bounded legacy source reader for the bundle, including mixed snapshots. The [graph input budgets](../02-capabilities/08-code-repository-basics.md) apply independently of the response size.

Keep the previous binary and a consistent backup before upgrading. An older publication may show `fresh` at the intended Git commit. Check `repo status <alias> --expect-commit <full-sha> --require-path <file> --format json`. Rust call facts now retain the qualifier and OKF projections use the complete bounded Markdown input. A prior fact version yields `invalid_scope` and `readiness.ready=false`. Verify the registration and revision, wait for existing work and rebuild the authorized scope with `repo index <alias> --ref <full-sha>`. Wait for the durable task to finish, repeat the readiness check and inspect `projection_source` on `repo graph`. Only completed scopes using the current fact version are eligible for reuse.

To populate the new data for a large historical bundle, build a fresh full index of the authorized sources in a separate configured data home, verify results and switch using normal service controls. Keep the old home for rollback. Do not edit checkpoint rows or issue concurrent rebuilds. Roll back with the previous binary and pre-upgrade state if needed. No installer, service path, default network access or uninstall behavior changes.

The CLI and service must both support requested readiness checks. Plain status and legacy JSON remain readable. Rust callers using struct literals should initialize the new optional file projection and status readiness fields and the graph input diagnostics. Initialize `CodeGraphImpactHint.call_site_line_range` to `None` when no reference was folded. Old JSON without this optional field deserializes as `None`. Upgrading does not repair earlier dead-letter tasks automatically. Inspect the failure and use a new authorized index request after fixing the cause.

The source I/O isolation update adds nullable `io_json` to persisted file diagnostics, `processed_path_count` (default zero) to checkpoints, and nullable `source_replan_task_id` ownership to scope GC jobs. Existing diagnostic rows remain readable; legacy checkpoints retain their file-count interpretation. Interrupted cleanup of an unpublished filesystem session resumes under the owning task's current lease before its snapshot identity changes. Backups must keep this cleanup state with the task, checkpoint and, in partitioned mode, catalog and shard databases. The `source-io-isolation-v1` fact identity prevents incompatible old scopes/checkpoints from being reused as current indexes; rebuild with the normal index command. Preserve the pre-upgrade runtime backup for binary/database rollback. This change does not reset dead letters or change installation directories.

The database fast-open check verifies all three new columns even when the existing schema marker is current. A missing column runs the additive initializer before serving queries or indexing; reopening an upgraded database preserves existing diagnostic, checkpoint and GC rows with their compatible defaults.


Upgrade flow:

```text
preflight doctor
  -> operator stops every ad hoc CLI writer
  -> operator creates a transactionally consistent runtime-database backup
  -> lifecycle executor records its binary/service-definition rollback checkpoint
  -> lifecycle executor stops the managed service
     -> successful stop plus the absence of ad hoc writers establishes exclusive access
  -> copy/install the new binary and refresh the service definition
  -> start the new binary through the platform manager
     -> first synchronous database open runs schema/index migration and shadow rebuild
     -> service becomes available only after that open completes
  -> post-upgrade doctor
```

Plan rendering and execution use the exact source executable captured at bootstrap. Preflight, binary copy, upgrade, rollback, and checkpoint recovery must reuse that typed process input; they must not perform a later `current_exe` lookup that could select a different binary.

Stopping ad hoc CLI writers and creating a transactionally consistent runtime-database backup are operator preconditions. A successful lifecycle stop of the managed service, combined with the absence of ad hoc writers, establishes the exclusive database access required by migration. The lifecycle executor does not independently probe for exclusive access and does not create a runtime-database checkpoint; its rollback checkpoint covers only the binary and service definition. Operators that require an independent exclusive-access check must execute the documented stages through an external maintenance procedure rather than treating one-shot `--execute` as that verification.

On failure, the lifecycle executor rolls back the binary and service definition. Database rollback uses the operator-created runtime checkpoint; without that checkpoint, the v4 derived-index migration is forward-only as documented below.

For an upgrade that first enables commit reconciliation, stop the old service, back up the complete runtime state set, install the new service definition with the intended watcher switch and interval, and let startup recover leases before it reconciles HEAD. Post-upgrade verification must inspect `service status --format json` for watcher state, `total_commit_reconciliations`, `total_commit_tasks_queued`, `total_commit_reconcile_failures`, code-index queue/lease state, and retention. Rollback restores the previous binary/service configuration; it does not restore scopes already pruned after successful publication. Exact recovery of pruned historical scopes requires the runtime database backup or a new full index from the source repository.

Rolling back only the binary to a pre-v4 release does not undo the forward derived-index migration. The old binary can ignore routing sidecars and use its established flat query path, but the retained v4 `graph_bm25` table is not numerically equivalent to a v3 index. If the old binary writes derived documents, it does not maintain `routing_key` and v4 sidecars consistently; all hierarchical metadata must then be considered stale. The old writer also records its older schema marker, so a later v4 startup explicitly invalidates superficially compatible route state and rebuilds `routing_key` plus sidecars from authoritative documents before routing becomes eligible. Exact restoration of the old scoring baseline requires the pre-v4 runtime-database checkpoint, not just the old executable. The v4 `IMMEDIATE` application fence is not a cross-version lock protocol: an already running old binary does not check `building` and can write through it. Authoritative facts remain the recovery boundary; never treat route metadata as the only copy of user data, and require exclusive database access for upgrade, rebuild, and rollback instead of running old and new writers concurrently.

`service lifecycle upgrade --execute` follows the implemented dry-run stages: record a binary/service-definition rollback checkpoint, stop the managed service, copy the binary when requested, write the service definition, refresh the platform service manager, start the service, and retain execution reports around post-upgrade doctor. It has no separate exclusive-access verification, runtime-database checkpoint, or migration/rebuild stage. Before invoking it, the operator must stop ad hoc CLI writers and create the required transactionally consistent runtime-database checkpoint; the service manager cannot fence an older standalone process, and the lifecycle checkpoint does not cover runtime data. The command requires its managed-service stop step to succeed but does not otherwise verify exclusivity. When the platform manager starts the new binary, its first synchronous database open performs current migrations, including any required graph-store v4 shadow rebuild, software-projection v5 stale invalidation, partitioned catalog publication columns, and additive marker-v6 publication-receipt initialization; the service does not become available until the open completes, and a completed open does not by itself make stale software projections fresh. Installs that write an explicit `--install-dir` must not overwrite an existing target binary; upgrades must checkpoint an existing target binary and remove the copied target binary during rollback when no prior binary backup existed. If any stage fails after mutating work starts, the implementation must attempt the declared `rollback_steps` for completed work; failures before any mutating step must not stop, disable, or uninstall an existing service. A lifecycle report may mark rollback complete only when every selected rollback step succeeds, and external service-manager or doctor child processes must have bounded execution time. When an `--execute` run records a failed step, the API/CLI operation must return an error with the failed step id instead of wrapping the failed report in a successful response. `service lifecycle rollback --execute` restores checkpointed binary and service-definition backups, not the runtime database; when no lifecycle checkpoint exists, the gap must be reported through warnings or execution errors rather than silently reporting success.

`relay-knowledge version check` is a read-only diagnostic entry point that reports
the current version, newest stable version, source, release URL, and diagnostics.
Actual upgrades must still be performed explicitly by the user, installer, or
package manager and continue to follow the preflight, checkpoint, service
restart, and post-upgrade doctor flow.

## 6. Release Documentation Readiness

Before a release tag is pushed, the release owner checks the documentation
surface that users and operators will read first:

- Root `README.md` and `README.zh-CN.md` describe the current version's
  installation channels, bundled CLI skill artifact, and quality gates.
- `docs/README.md`, `docs/en/README.md`, and `docs/zh/README.md` list the
  current book structure, recent benchmark/verification records, and any
  Chinese-only records pending translation.
- Chapter 1 installation guidance and this Chapter 19 release contract agree on
  runtime directories, service-manager operation, version checks, rollback, and
  uninstall behavior.
- A dated record in `06-verification` captures the document inventory, local
  link check, file-length check, and the fact that the change is
  documentation-only when no product behavior is intentionally modified.
- `python3 tools/docs/check_docs.py` passes before release; the release workflow
  treats document structure, local links and anchors, index coverage, fenced-code
  language labels, and English translation hygiene as blocking checks.

Documentation refreshes must not update release commands in a way that implies
unavailable artifacts, unsupported package managers, unmanaged service loops, or
automatic silent upgrades.

## 7. Acceptance Criteria

- Release artifacts, checksums, versions, and documentation match each other.
- Linux GNU release binaries and the skill Linux x64 bundled asset require no `GLIBC_*` symbol newer than 2.28; both x64 and ARM64 artifacts complete a startup smoke test in a verified glibc 2.28 container.
- The GitHub Release includes the CLI skill archive in `checksums.txt`, and the archive contains the skill `README.md`, `references/knowledge-map.schema.json`, `references/business-glossary.schema.json`, plus Linux x64 and Windows x64 asset binaries. ClawHub publication uses the same crate version, agent instructions, and schema references without files at or above its 10 MB per-file limit.
- The CLI can explain when a newer stable version is available, JSON output remains machine-readable, and ordinary commands never auto-install an update.
- Release-facing documentation has a dated `06-verification` audit covering
  navigation, inventory, link checks, and documentation-only change boundaries.
- Service installation uses systemd, launchd, or Windows Service instead of unmanaged loops.
- `service lifecycle <action> --dry-run` reports the service name, definition path, install directory, runtime paths, permission requirements, rollback plan, and package-manifest verification chain; its preflight/copy/checkpoint steps use the executable path captured by bootstrap; `--execute` runs only when explicitly requested, executes rollback steps on failure, and returns an operation error for failed executions.
- Uninstall removes service registration and service definitions while preserving runtime data unless the user explicitly confirms removal.
- Uninstalling the service stops commit reconciliation; preserving runtime data also preserves active/recent scopes, protected pins, bounded task history, and future full-reindex capability. Explicit data removal must include every code shard and cannot be described as reversible without a backup.
- Partitioned SQLite shard directories participate in backup, migration, doctor, and uninstall confirmation.
- SQLite graph-store upgrades recognize schema marker v4, rebuild `graph_bm25_rebuild` and rowid/version/label-state sidecars from authoritative facts through takeover-safe phase/cursor checkpoints and bounded document/source-byte/label/link batches while the old flat FTS remains readable, pause semantic/vector/fuzzy companion reads during `building`, atomically activate route/FTS/marker state, budget rebuild time/WAL/disk, and expose the v3-to-v4 score-baseline change. They require exclusive access because old binaries do not honor the application fence; binary-only rollback retains a flat path but not numerical v3 equivalence, while exact score rollback restores the pre-v4 database checkpoint.
- SQLite schema marker v6 idempotently creates the publication-receipt table and lookup index for databases upgraded from v5, preserves authoritative code/software facts without re-indexing, cascades receipts with task retention/removal, and remains covered by the runtime-database backup and exclusive-writer upgrade contract.
- SQLite schema marker v7 idempotently adds scoped ontology identity and business-projection tables, preserves label-only entity ids as `untyped`, and requires legacy scopes to gain a fresh business projection through durable fenced re-indexing; exact rollback restores both the runtime database/shards and the Git-managed glossary/map artifacts.
- Software projection schema v5 marks every older projection status stale, records the refresh-required diagnostic, preserves declared and authoritative dependency/SBOM evidence, rebuilds repository-level locked component coordinates, and cannot report fresh until the normal fenced refresh completes.
- Partitioned catalog migration idempotently adds active-by-default route state and nullable staged-task ownership in one control-database transaction; backup and exact rollback keep the control database and all shard databases together.
- Control-service and split-worker service definitions, runtime directories, logs, environment variables, and permission boundaries are diagnosable and rollbackable in plan/install/uninstall flows.
- Installed Web services resolve Knowledge Map operations through explicit managed repository aliases and persisted repository roots; service behavior must not depend on the service manager's process working directory.
- The release workflow or an equivalent gate must run a service lifecycle dry-run smoke so release binaries prove their service definition, rollback plan, and package-manifest checks do not drift from the release tag.


### Maven reactor derived-data upgrade

Software projection schema 9 adds snapshot-scoped `maven_reactor_modules`, `maven_reactor_edges` and `maven_reactor_status`. Existing projections become stale and rebuild through durable repair/index tasks; query hot paths never parse POMs. Immutable-scope imports, explicit cleanup and bounded retention GC include all three tables. Imports from pre-schema-9 databases may omit these additive tables; a Maven scope without a reactor completion marker remains incomplete until durable repair/reindex publishes the graph. Non-Maven legacy scopes need no reactor facts. Legacy GC tasks already past the added phases contain no new reactor data because these tables are only populated after upgrade. No runtime directories, environment settings or service processes are added.

Projection checkpoints now write v3 tokens. Legacy v1/v2 nonterminal tokens restart derived projection at reset under the existing publication fence, including when upgrade interrupted at files/topics/relationships/ontology/publish. This prevents schema 9 from becoming fresh without reactor completion. Reindex Maven repositories or allow durable projection repair to finish before querying modules. Before binary rollback, drain/cancel active tasks and restore a consistent database backup; never manually edit reactor markers or checkpoints. Maven workspace detection uses the fourth bit (mask 8) of workspace-v1 while preserving the original three bits and disabled-scope identities.

Dependency pagination adds idempotent `(source_scope, component_id)` and `(source_scope, usage_id)` read indexes during schema initialization; stored fact payloads and schema version 9 are unchanged. Existing clients may omit `cursor`; clients requiring complete dependencies/modules results must consume `next_cursor`. Rollback to an older binary ignores the extra indexes and loses the expanded dependencies response and cursor support.

---

Navigation: Previous: [18. Observability, Diagnostics, and SLO](18-observability-diagnostics-and-slo.md) | Next: [20. Multi-Repository Code Graph Overlay](20-multi-repository-code-graph-overlay.md)

Configuration facts add the `config-registry-v31` scope component. Normal `repo index <alias> --ref HEAD` rebuilds a completed scope created by an older binary even when source HEAD is unchanged; `--reset` is not needed. SQLite adds `metadata_json` to configuration usage rows with an empty-object default, and the warm schema check verifies that capability before opening a current store. No startup source scan or fact backfill is performed. Durable snapshot copying includes metadata. Query-index plan ordinals and Python/C++ fact versions are unchanged. Complete or cancel unfinished tasks using their compatible binary before switching versions; keep database, WAL and checkpoints together when backing up or rolling back.

Legacy database imports supply an empty metadata object when the source has no `metadata_json` column; preserve the old snapshot and its stale state so normal reindexing can regenerate configuration facts.
The `xml-lossless-windows-v1` code fact identity invalidates older XML source windows that trimmed boundary whitespace. Reindex repositories after upgrade to publish lossless POM evidence; no database deletion or configuration change is required. Incomplete POM evidence keeps retained Maven software facts visibly degraded until repaired and reindexed.

Configuration snapshot version v32 includes dotenv file discovery (including `.env`), inherited Java key fields taking precedence over static imports, rejection of known non-String local key fields, and String-incompatible reference overload handling. Existing snapshots are refreshed through the normal bounded indexing workflow.

Configuration snapshot v33 recognizes `.env.*` templates and variants. Proven Java numeric conversions compare canonical returned defaults; invalid or unsupported numeric fallbacks remain unknown. Consistency compares the last ordered definition in each Properties, INI, dotenv or Shell file while retaining superseded usages for inspection. Repository and query path filters remain case-sensitive.

Configuration snapshot v34 preserves explicit/local Java receiver types in the presence of unrelated static wildcard imports. Consul reader pipelines accept literal incoming keys and final fallback arguments. Conditional Shell reassignments before reads clear affected definition defaults and mark uncertainty; a later unconditional assignment restores known flow.

Configuration snapshot v35 propagates uncertainty from conditional variable unsets while ignoring function-only unsets. Reads satisfied by assignments within the same function, subshell or conditional body are not external configuration reads; bare exports without a known local assignment retain external-read evidence.

Configuration snapshot v36 budgets Java field metadata before insertion. Oversized types retain bounded incomplete evidence and permit snapshot publication; queries requiring that type report an explicit incomplete-analysis error. Bodyless zero-argument getter declarations are inheritance barriers, never configuration providers.

Configuration snapshot v37 emits inherited implicit getter references for bounded hierarchy resolution, retains annotation lookup at multiline SDK call openers, preserves structured Boolean facts from non-Consul Go templates, and records static Shell parameter-expansion fallbacks (`:-` and `-`). Dynamic or oversized fallbacks remain unknown with incomplete flow.

Configuration snapshot v38 resolves super-qualified Java keys against superclass providers, accepts bounded parenthesized template literals, reads adjacent multiline Go-template comment annotations, and retains static output after leading comment actions.

Oversized static configuration defaults retain their definition with unknown value and incomplete-flow metadata instead of blocking snapshot publication. Shell assignment-style parameter defaults (`:=`/`=`) preserve statically known fallback values. Format-inventory interruptions use the same actionable incomplete-analysis error as other bounded query stages. Fact version: `config-registry-v39`.

Dotenv uses its own assignment grammar, including whitespace around `=`, quoted multiline values and comments. Oversized Shell/dotenv defaults and Java parent metadata publish bounded incomplete evidence; dependent hierarchy queries report incomplete analysis. Conditional allexport changes preserve possible definitions as uncertain. Java `this.KEY` resolves inherited fields without confusing local variables. Fact version: `config-registry-v40`.

Template fallbacks use the shared static-value budget. Embedded/trailing no-output comment actions preserve static output defaults, including multiline comments. Combined metadata filters are evaluated on resolved groups even without query text, allowing metadata evidence to span symbolic Java usages and concrete definitions. Fact version: `config-registry-v41`.

Grouped literal pipeline inputs retain configuration reads and fallback values. Shell short-circuit lists treat only their leftmost operand as always executed. Proven final local Java String keys resolve directly, while field keys remain symbolic; qualified enclosing-this receivers bind to the named outer owner. Fact version: `config-registry-v42`.

Template syntax validation and extraction share quote/comment-aware action boundaries so literal delimiters do not degrade valid templates. Dotenv preserves unquoted literal hashes except at whitespace-delimited comment boundaries and recognizes CR, LF and CRLF lines. Bare exports obtain annotations at the export site while retaining assignment value evidence. Fact version: `config-registry-v43`.

Qualified enclosing-instance key fields resolve through the explicit outer owner. Conditional unsets before bare exports retain earlier assignment evidence with an unknown default and incomplete flow. Query projection and registered authorization remain distinct for consistency evidence, as clarified in the workflow guide. Fact version: `config-registry-v44`.

Multiline template actions are tracked through their closing delimiters, preventing action continuations from becoming output definitions. The per-file fact limit covers registry and legacy/SDK extraction together. Proven Double conversions retain canonical NaN and signed Infinity defaults, including overflow from valid decimal input. Fact version: `config-registry-v45`.

Configuration fact version `config-registry-v46` recognizes direct System environment/property collection reads with platform shadow checks, dotenv export followed by spaces or tabs, and Java text-block keys/defaults with newline, indentation and escape processing. Reindex older scopes through the normal durable workflow.

Configuration fact version `config-registry-v47` records zero-argument platform-shadow methods, retains inherited zero-argument getters despite different-arity overloads, extracts Integer.getInteger/Long.getLong numeric property reads, and accepts one leading dotenv BOM without changing source offsets. Shared configuration queries reject more than 64 terms, 256 bytes per normalized term, or 10,000 query bytes before SQL expansion; they never silently truncate. Older fact scopes require normal reindexing.

Configuration registry acceptance contract: Java platform reads, symbolic constants and getter-linked guards share snapshot-local binding; properties/INI/Consul-template/Shell/dotenv definitions preserve format-specific syntax and source locations. Conditional Shell exports and template control-block output retain possible definitions with unknown defaults and incomplete flow; function/subshell exports do not define the parent environment. Template trim markers apply to comments and assignments, including adjacent physical lines. Qualified interface/enclosing-class super calls retain nonvirtual ownership; environment Map.getOrDefault retains its fallback. Arbitrary program evaluation and production switch values are not inferred. Tests cover equivalent receiver forms, shadowing, format whitespace, conditional/deferred execution, registration vs display scope, stale snapshots, default provenance and resource limits. Version `config-registry-v48` requires normal reindexing. Implicit getter lookup now resides in the existing Java names module, and configuration schema capability validation resides in the existing schema marker module; the two redundant module files were removed.

The redundant query forwarding function and the intermediate Shell-to-files routing were also removed; shared services, indexing writes and tests remain intact.

The equivalent-reader matrix also covers wrapper conversion of defaults through direct and collection property access, so the same numeric/Boolean fallback has the same canonical value.


Enclosing getter fallback requires indexed inheritance evidence; deferred template definitions do not publish root defaults. Quoted Shell options obey quote removal, and static interface methods are not inherited. Hexadecimal Double fallback strings remain explicitly unsupported: raw evidence is retained, the default is unknown and consistency is incomplete; this change does not evaluate arbitrary Java numeric syntax. Fact version: `config-registry-v49`.

Software ontology configuration projection excludes internal constants, type/getter markers and unresolved symbolic rows while retaining their indexed evidence. Shell set options use the same static quote removal as export options, including enable/disable and the option terminator. Fact version: `config-registry-v50`.

Business configuration-key mappings apply the same public-fact filter; internal symbols remain stored for registry resolution.

Explicit unevaluated Java fallbacks make consistency incomplete; known String constant expressions participate in overload applicability. Inline non-output template control actions preserve static/conditional text. Edge-kind query terms remain searchable after grouping. Metadata-only queries without path/language projections seed matching groups before bounded symbol expansion. Collection containsKey presence APIs and executing named template bodies are outside the finite extraction inventory; missing-definition diagnostics describe observed static evidence, not runtime rendering or values. Fact version: `config-registry-v51`.

Statically decoded Shell builtin names use the same export classification for quoted, concatenated and escaped forms; generic assignment operands retain defaults. A for/select loop variable shadows inherited environment values in its body, while loop input expansions remain reads and possible later overrides remain uncertain. Java Boolean conversion of an explicit null property fallback yields false; other unevaluated fallbacks remain incomplete. Catch parameters bind receivers within their body and shadow outer fields; multi-catch receivers remain unresolved when no unique static type is proven. Fact version: `config-registry-v52`.

Free-text configuration queries match persisted metadata as well as keys and located usages; final group matching and row scoring preserve the SQL metadata search contract. An explicitly supplied query containing no alphanumeric character or underscore is rejected before loading rows; omit the query for an unfiltered registry. Java try-with-resources declarations bind receivers in the try body and later resource initializers, not catch/finally blocks. Shell assignments preceding a recognized export builtin define configuration when that builtin exports the same variable; unrelated ordinary-command prefixes do not define the parent environment. Fact version: `config-registry-v53`.

Proven getter conversions canonicalize explicit environment fallbacks as well as property fallbacks; property-specific nullable handling remains separate. Known platform wildcard imports contribute only supported members they actually expose, and final var keys require a proven String initializer. Named local Java types have lexical identities so unrelated methods or blocks cannot share getter providers. Asynchronous Shell commands cannot define or mutate the parent configuration/export state. Nameref alias tracking and command/builtin dispatch wrappers are outside the finite Shell extraction inventory; recognizing direct builtin names and quoted equivalents does not execute wrappers or indirect variable writes. Absence diagnostics describe observed static evidence within this inventory. Fact version: `config-registry-v54`.

## File diagnostics and content integrity (#393)

Indexed-version freshness and content coverage are independent. `freshness.state=fresh` means the requested version is indexed, not that every file parsed completely. Repository status, reports and query freshness include `content_integrity`: `state` (`complete`, `partial`, `unknown`), `degraded_file_count` (distinct paths) and `source_scope`. Missing fields in older responses mean `unknown`. The legacy `degraded_reason` remains diagnostic text and must not alone trigger reindexing.

```powershell
relay-knowledge repo diagnostics demo --ref HEAD --limit 50 --format json
relay-knowledge repo diagnostics demo --ref HEAD --path src --limit 50 --cursor $nextCursor --format json
```

Pages default to 50 diagnostics, capped at 200, ordered by path and message. Reuse the same ref and path filters with `next_cursor`; moving HEAD does not change the pinned snapshot. A removed snapshot produces an error. `repo report` retains its 20-entry summary and exposes `degradation_summary_truncated` and `diagnostics_command`. Healthy hits do not prove full coverage: missing facts can affect omitted files and cross-file relationships.

HTTP: `GET /api/v1/code/repositories/{alias}/diagnostics`, with `ref`, JSON-array-string `path_filters`, `limit` and `cursor`. CLI supports `--remote`. MCP: `relay_code_diagnostics`, with `repository`, `ref_selector`, `path_filters`, `limit`, `cursor`, subject to authorization and context budgets.

The original content-integrity fields reuse existing diagnostic tables. Source I/O isolation additionally adds compatible diagnostic/checkpoint columns and a new fact identity; rebuild older scopes with the normal index command after upgrading. Update agents to inspect `content_integrity`; older versions can still report overall `degraded` for partial content. Stale versions, unfinished tasks and graph-only responses retain conservative handling. Out-of-scope external dependencies remain unresolved edge metadata rather than file parse degradation.

The portable configuration/type-ownership upgrade changes the code-fact identity and adds nullable symbol ownership columns. Existing repository scopes become stale once, and the existing durable repository index task rebuilds facts and creates the v4 ownership lookup before publication. No compiler, language server, new service or unmanaged background process is required. Upgrading, cancelling and retrying retain task leases, checkpoints and the single-writer publication fence. Back up runtime state before switching binary versions; rollback must use the matching backup or rebuild indexes with the selected binary rather than relabel newer facts as compatible.

Schema marker 9 also adds the checkpoint ownership cursor. The migration validates its columns when opening an older database; it does not build populated ownership indexes during startup. A previously completed coarse checkpoint is never evidence that the newer fact version was extracted.


The v56 portable-evidence update persists optional call byte ranges (legacy JSON and attached SQLite snapshots default to unknown). Query-index plan v5 preserves v4's first 19 units and appends configuration identity/key and caller/callee identity indexes at ordinals 19–22. Configuration binding identities use a transactional inverted table: insert, replacement, update, incremental cloning and attached imports rebuild bindings from the bounded metadata; deletes remove them. Queries select indexed identities instead of scanning every metadata JSON object. The existing 2-second/2,000,000-step query budget is unchanged.

`call-sites-v3` fixes spurious outer calls that borrowed a name from an anonymous closure body. An upgrade from `call-sites-v2` also requires the rebuild described below. Reserving space for a better-supported target affects reads only.

`call-sites-v4` separates Rust macros from value calls. Rebuild v3 indexes as well. At the same commit, qualified macros can add edges and macros formerly linked to unrelated functions can become unresolved. Compare the call site, the hint ending in `!` and the definition kind.

`call-sites-v5` gives each Python method call one location, removes false targets from computed calls and recovers calls in assignment receivers. Rebuild v4 indexes too. Check that method name ranges and receiver hints survive as duplicate edges disappear.

`call-sites-v6` limits long-function excerpt ranges to the source actually retained. The symbol still covers its full declaration. Within the per-file budget, additional source windows can supply call evidence after a clipped prefix. A v5 excerpt could claim an omitted tail as part of its text. Check `readiness` with `repo status <alias> --expect-commit <sha> --format json`. For `invalid_scope`, run one durable rebuild of the authorized scope with `repo index <alias> --ref <sha>`. Verify the commit, required paths and diagnostics after completion. Chunk and search document counts can rise and BM25 scores can change. This change requires no database schema migration. To roll back, use the matching backup or rebuild with the earlier binary in a separate runtime directory.

Index progress JSON gains an optional `phase_timings_ms` object. Older responses can omit it and readers should tolerate extra fields on rollback. Rust callers using a `CodeIndexProgressSummary` struct literal need to initialize `phase_timings_ms` to `None` or use the default. Timings require no migration or rebuild. The fact version below determines when rebuilding is required.

The combined fact identity is `config-registry-v56-portable-evidence-source-io-isolation-v1-rust-qualified-calls-v1-okf-v1-call-sites-v6`. Rebuild scopes produced by earlier fact versions, including indexes that already support both portable evidence and source I/O isolation. Checkpoints retain both the ownership cursor and the processed-path count. Legacy snapshot imports default absent call byte ranges and I/O diagnostics to unknown. Startup checks marker-table existence directly through the shared SQLite schema inspector, retaining the marker module's existing size budget.

Call counts may also change when upgrading from older call extractors. Rust instance methods now share one selector between the method-name capture and the receiver expression. PHP, Ruby and Swift also change call extraction. Compare the published snapshot, file integrity, selectors and targets when checking an upgrade. A smaller reference count by itself does not show a loss of source coverage.

Schema marker 10 and the one-time portable evidence migration mark older facts stale for durable reindexing. After this migration, missing or incompatible binding tables, triggers or cleanup indexes cause an explicit startup error; startup does not silently create an empty projection over published facts or alter a writer's lease/checkpoint. Restore a matching runtime backup or index the authorized repositories in a new runtime home before switching service configuration. Binary rollback uses the corresponding pre-upgrade backup or a clean index rebuilt by the selected binary.

## Feedback Runtime State (#417)

Software feedback adds an independent `feedback` directory under the selected
runtime data directory. Its versioned JSON journal contains local reports/raw
evidence, publication policy, quota and send intent, issue associations and
regression evidence; the co-located lock and prepared recovery file are part of
its persistence boundary. It does not alter graph database schema. Feedback
filesystem work runs behind bounded blocking workers. POSIX directories/files
are restricted to the owning account; preserve the selected runtime directory's
Windows access controls as well. The journal is private state, not a release
artifact, cache or repository file.

Upgrade and rollback must retain this directory with runtime backups. Older
binaries without feedback ignore it; they cannot reconcile an uncertain newer
publication. Restore the matching journal before resuming feedback operations,
and never delete send intent to bypass `awaiting-reconciliation`. Do not share
or restore one journal into multiple independent publishing installations: the
local process lock does not provide distributed coordination. Prepared-state
recovery and capacity/corruption failures are explicit; do not edit journal
bytes manually. No background service or new unmanaged loop is installed: report,
submit, retry and track run bounded foreground workflows.

Publishing remains disabled until local configuration explicitly enables it.
Provision `RELAY_KNOWLEDGE_FEEDBACK_GITHUB_TOKEN` through the appropriate process
or managed-service environment and preserve its secret handling during upgrade.
The token is not written into policy or issue payloads. Configuration changes do
not retarget already attempted publications. A binary uninstall leaves feedback
state with other runtime data; an explicit runtime-data purge removes private
evidence and unresolved recovery identity too, so reconcile or back up first.
For diagnosis, use `feedback status`, `feedback preview` and policy-scoped `retry`.
Provider rate-limit deadlines reuse the existing `next_attempt_at_ms` journal
field, survive restart and require no journal migration. Early retries perform
no remote I/O. Upgrades reject reports that exceed their final encoded byte
budget after correlation IDs are inserted, before writing runtime state.

Skill packaging checks include the strict feedback input schema and the public
#416 friction example. `tools/release/update_skill_metadata_version.py --check`
validates allowed input shapes, unknown-field rejection, publication-policy
bounds and runner evidence requirements; `--self-test` also detects weakened
schema privacy boundaries. Rust tests parse the packaged example through the
production DTO, so an example/schema refresh accompanies contract changes.

## Local research artifact compatibility

Research catalogs, authored evidence bundles and requirements manifests remain user-owned
repository files; installation, upgrade and uninstall must not rewrite captured bytes or
remove these artifacts. Bundle import uses the existing runtime graph database and proposed
fact lifecycle; no new database schema, service, port or automatic indexing task is required.
Back up the runtime graph before rollback. Older binaries retain imported evidence as normal
graph records but cannot invoke the new bundle/audit/status commands. Map batch receipts use
the existing v4 history summary string and survive old-writer round trips within normal history
retention. Export a bundle before removing runtime state if a standalone deliverable is needed.
CLI/Web queries share the same imported facts and indexes. See the
[research workflow](../01-user-guide/14-research-workflow.md) for explicit version and review rules.

The Web Research panel ships with the matching backend binary and reuses the existing
operation endpoint and network policy. Archive access reuses configured file roots/scopes;
no indexing or repository registration is required for those roots. Roll back Web assets
and binary together, since older binaries do not recognize research operation payloads.

## Frozen delta budget recovery

A delta file that cannot fit its task's frozen byte/row quantum now returns
`resource_budget_exceeded` and becomes a dead letter on that attempt. This
adds no schema migration, state directory, or budget increase. Existing queued
or retrying tasks receive the new classification when their next fenced attempt
runs; published facts are not replaced by a failed target. Transient capacity
rejections retain their bounded retry/backoff behavior.

Preserve the task/checkpoint history, fix or split the source artifact in a new
commit, and follow the task for that exact head. `repo index --reset` only
requeues unfinished tasks with their original input and budget; it neither
supersedes old targets nor revives dead letters. Older binaries may report this
permanent condition as `qos_rejected` and consume the remaining retry attempts;
they do not automatically revive an already terminal record. No database edits
or concurrent old/new workers are needed for upgrade or rollback.

Queue admission must recognize canonical incremental-clone checkpoint tokens as fenced-task residue even after terminal task audit rows have been pruned. Such tokens are written only through the durable publication fence; they cannot become direct-writer authority merely because their task ended. Admission scans at most the 64-scope cap plus one overflow sentinel, leaves scope capacity and retention unchanged, and still rejects genuine direct checkpoints or malformed tokens. Recovery tests cover successors queued both before and after permanent failure.

The proxy compatibility and health-budget fix changes neither runtime directories nor schema. After upgrade, `host:port` proxies are normalized and invalid proxies fall back to direct connections with an `invalid_proxy` warning; services requiring a proxy must correct that warning before resuming outbound work. Service managers can inject `RELAY_KNOWLEDGE_HEALTH_STORAGE_BUDGET_MS=5000` (range 1–30000ms, default 500ms); restart the managed service and verify the effective status/health value. Before rollback, use full HTTP(S) proxy URLs; older binaries retain the fixed 500ms budget and do not expose the new warning/advice fields. Health maintenance advice is read-only. Schedule checkpoints in a maintenance window and never delete WAL files to bypass health timeouts. See [advanced configuration](../01-user-guide/12-advanced-configuration.md).

Hot-refreshing the HTTP timeout does not raise the current process health-response ceiling because existing listeners may retain an older value. Restart the managed service when increasing that ceiling so listeners and runtime agree. The health budget includes profile loading after the snapshot.

A hung health-profile filesystem read retains the sole reader slot; later probes report pending/stale state. Restore the mount/filesystem and use the service manager to restart stuck process resources. Upgrade and rollback do not migrate profile files or caches.
