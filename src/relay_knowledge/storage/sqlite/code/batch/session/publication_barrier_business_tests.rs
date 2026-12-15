//! Business projection participation in the fenced publication barrier.

use super::*;
use crate::storage::sqlite::{code::lifecycle, software};

#[tokio::test]
async fn software_relationship_storage_rejects_invalid_public_flags_before_fenced_publish() {
    let store = registered_store().await;
    let (session, fence) = begin_fenced_session(
        &store,
        SOURCE_SCOPE,
        "invalid-relationship-fact",
        LEASE_OWNER,
        Default::default(),
    )
    .await;
    store
        .begin_code_index_session_with_fence(session.clone(), fence.clone())
        .await
        .unwrap();
    let mut facts = batch(SOURCE_SCOPE, 1);
    facts.files = vec![file(
        SOURCE_SCOPE,
        "file-1",
        "src/lib.rs",
        "rust",
        CodeParseStatus::Parsed,
    )];
    facts.feature_flags = vec![crate::domain::CodeFeatureFlagRecord {
        metadata: Default::default(),
        repository_id: "repo".into(),
        source_scope: SOURCE_SCOPE.into(),
        feature_flag_id: "flag".into(),
        usage_id: "usage".into(),
        file_id: "file-1".into(),
        path: "src/lib.rs".into(),
        language_id: "rust".into(),
        name: "FEATURE".into(),
        source_kind: "environment".into(),
        source_key: "FEATURE".into(),
        edge_kind: "reads_config".into(),
        confidence_basis_points: 10001,
        confidence_tier: "inferred".into(),
        byte_range: crate::domain::RepositoryCodeRange { start: 0, end: 1 },
        line_range: crate::domain::RepositoryCodeRange { start: 1, end: 1 },
        excerpt: "FEATURE".into(),
    }];
    store
        .apply_code_index_batch_with_fence(facts, fence.clone())
        .await
        .expect("public code facts stage before relationship validation");
    store
        .finalize_code_index_session_with_fence(session, fence.clone())
        .await
        .unwrap();
    crate::storage::stage_empty_business_projection_with_fence_for_test(
        &store,
        "repo",
        SOURCE_SCOPE,
        "commit",
        fence.clone(),
    )
    .await
    .unwrap();
    let error = store
        .refresh_software_global_status_with_fence(SOURCE_SCOPE.into(), fence)
        .await
        .expect_err("invalid relationship facts must prevent fresh publication");
    assert!(matches!(
        error,
        crate::storage::StorageError::InvalidInput(_)
    ));
    let checkpoint = store
        .code_index_checkpoint(SOURCE_SCOPE.into())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        checkpoint.state,
        "finalizing:software_projection:v3:relationships"
    );
    let status = store
        .code_repository_status("fixture".into())
        .await
        .unwrap()
        .unwrap();
    assert!(status.stale);
    assert_eq!(status.last_indexed_scope_id, None);
}

#[tokio::test]
async fn code_index_persistence_performance_suite_fenced_projection_resumes_between_writer_quanta()
{
    const PROJECTED_FILE_COUNT: usize = 12_000;
    let store = registered_store().await;
    let now_ms = now_millis();
    let queued = store
        .queue_code_index_task(CodeIndexTaskSeed {
            repository_id: "repo".to_owned(),
            alias: "fixture".to_owned(),
            ref_selector: "HEAD".to_owned(),
            resolved_commit_sha: "commit".to_owned(),
            tree_hash: "tree".to_owned(),
            source_scope: SOURCE_SCOPE.to_owned(),
            path_filters: Vec::new(),
            language_filters: Vec::new(),
            mode: CodeIndexMode::Full,
            input_fingerprint: "fenced-full-publication".to_owned(),
            resource_budget: Default::default(),
            payload_json: "{}".to_owned(),
            now_ms,
        })
        .await
        .expect("full task should queue");
    let running = store
        .claim_code_index_task(CodeIndexTaskClaimRequest {
            task_id: Some(queued.task_id),
            lease_owner: LEASE_OWNER.to_owned(),
            lease_duration_ms: 60_000,
            max_attempts: 3,
            now_ms: now_millis(),
        })
        .await
        .expect("full task should claim")
        .expect("queued task should be claimable");
    let fence = CodeIndexPublicationFence {
        repository_id: running.repository_id.clone(),
        task_id: running.task_id.clone(),
        lease_owner: LEASE_OWNER.to_owned(),
        attempt_count: running.attempt_count,
        generation: running.publication_generation,
    };
    let session = session_for_scope(SOURCE_SCOPE, 0);
    store
        .begin_code_index_session_with_fence(session.clone(), fence.clone())
        .await
        .expect("fenced full session should begin");
    store
        .finalize_code_index_session_with_fence(session.clone(), fence.clone())
        .await
        .expect("fenced code facts should stage");
    store
        .run(|connection| {
            connection.execute(
                "
                WITH digits(value) AS (
                    VALUES (0), (1), (2), (3), (4), (5), (6), (7), (8), (9)
                ), generated(value) AS (
                    SELECT a.value + 10 * b.value + 100 * c.value +
                           1000 * d.value + 10000 * e.value
                    FROM digits a, digits b, digits c, digits d, digits e
                )
                INSERT INTO code_repository_files (
                    repository_id, source_scope, file_id, path, language_id,
                    blob_hash, byte_len, line_count, parse_status, is_generated
                )
                SELECT 'repo', ?1, printf('large-file-%05d', value),
                       printf('src/generated/file_%05d.rs', value), 'rust',
                       printf('blob-%05d', value), 32, 1, 'parsed', 0
                FROM generated
                WHERE value < ?2
                ",
                rusqlite::params![SOURCE_SCOPE, PROJECTED_FILE_COUNT],
            )?;
            connection.execute(
                "
                WITH digits(value) AS (
                    VALUES (0), (1), (2), (3), (4), (5), (6), (7), (8), (9)
                ), generated(value) AS (
                    SELECT a.value + 10 * b.value + 100 * c.value +
                           1000 * d.value + 10000 * e.value
                    FROM digits a, digits b, digits c, digits d, digits e
                )
                INSERT INTO code_repository_imports (
                    repository_id, source_scope, import_id, file_id, path, module,
                    target_hint, resolution_state, confidence_basis_points,
                    confidence_tier, line_start, line_end
                )
                SELECT 'repo', ?1, printf('large-import-%05d', value),
                       printf('large-file-%05d', value),
                       printf('src/generated/file_%05d.rs', value),
                       printf('external_sdk_%05d', value),
                       printf('external_sdk_%05d', value), 'external', 7000,
                       'inferred', 1, 1
                FROM generated
                WHERE value < ?2
                ",
                rusqlite::params![SOURCE_SCOPE, PROJECTED_FILE_COUNT],
            )?;
            Ok(())
        })
        .await
        .expect("large staged file surface should seed");
    let staged_checkpoint = store
        .code_index_checkpoint(SOURCE_SCOPE.to_owned())
        .await
        .expect("checkpoint should load")
        .expect("checkpoint should exist");
    assert_eq!(staged_checkpoint.state, "finalizing:software_projection");
    let staged_status = store
        .code_repository_status("fixture".to_owned())
        .await
        .expect("repository status should load")
        .expect("repository should exist");
    assert_eq!(staged_status.state, "indexing");
    assert!(staged_status.stale);
    crate::storage::stage_empty_business_projection_with_fence_for_test(
        &store,
        running.repository_id.clone(),
        SOURCE_SCOPE.to_owned(),
        running.resolved_commit_sha.clone(),
        fence.clone(),
    )
    .await
    .expect("business facts should stage before fenced publication");
    let reset_fence = fence.clone();
    let reset = store
        .run(move |connection| {
            let guard = lifecycle::publication_fence::prepare_guard(connection, reset_fence, None)?;
            software::advance_fenced_projection(connection, SOURCE_SCOPE, &guard)
        })
        .await
        .expect("reset should commit as one durable writer phase");
    assert!(matches!(
        reset,
        software::FencedProjectionAdvance::Pending { checkpoint_state }
            if checkpoint_state == "finalizing:software_projection:v3:dependencies"
    ));
    let dependency_fence = fence.clone();
    let dependencies = store
        .run(move |connection| {
            let guard =
                lifecycle::publication_fence::prepare_guard(connection, dependency_fence, None)?;
            software::advance_fenced_projection(connection, SOURCE_SCOPE, &guard)
        })
        .await
        .expect("dependencies should commit as a second durable writer phase");
    assert!(matches!(
        dependencies,
        software::FencedProjectionAdvance::Pending { checkpoint_state }
            if checkpoint_state == "finalizing:software_projection:v3:sdk_usages"
    ));
    let resumed_checkpoint = store
        .code_index_checkpoint(SOURCE_SCOPE.to_owned())
        .await
        .expect("resumable projection checkpoint should load")
        .expect("resumable projection checkpoint should exist");
    assert_eq!(
        resumed_checkpoint.state,
        "finalizing:software_projection:v3:sdk_usages"
    );
    let reopened = store
        .begin_code_index_session_with_fence(session, fence.clone())
        .await
        .expect("a new full-index session must resume the versioned projection");
    assert_eq!(reopened, resumed_checkpoint);
    let published = store
        .refresh_software_global_status_with_fence(SOURCE_SCOPE.to_owned(), fence.clone())
        .await
        .expect("software facts should complete fenced publication");
    assert!(!published.stale);
    assert_eq!(published.file_count, PROJECTED_FILE_COUNT);
    assert_eq!(published.sdk_usage_count, PROJECTED_FILE_COUNT);
    assert_eq!(published.relationship_count, PROJECTED_FILE_COUNT);

    // A retry keeps the real checkpoint and lease checks. Trace that final
    // read snapshot separately from the writer phases on this in-memory store.
    static READS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    store
        .run(|connection| {
            connection.trace(Some(|sql| {
                let sql = sql.trim().to_ascii_lowercase();
                let mut reads = READS.lock().unwrap();
                if sql.starts_with("begin deferred") {
                    reads.clear();
                } else if sql.starts_with("select") || sql.starts_with("with") {
                    reads.push(sql);
                }
            }));
            Ok(())
        })
        .await
        .unwrap();
    let replay = store
        .refresh_software_global_status_with_fence(SOURCE_SCOPE.into(), fence.clone())
        .await
        .expect("the same attempt can verify a completed publication");
    store
        .run(|connection| {
            connection.trace(None);
            Ok(())
        })
        .await
        .unwrap();
    let reads = std::mem::take(&mut *READS.lock().unwrap());
    assert_eq!(reads.len(), 1, "unexpected projection reads: {reads:?}");
    assert!(reads[0].contains("from software_global_status"));
    assert_eq!(published, replay);
    let projection = store
        .refresh_software_global_projection_with_fence(SOURCE_SCOPE.into(), fence)
        .await
        .expect("explicit full refresh must still load the published rows");
    assert_eq!(projection.status, published);
    assert_eq!(projection.sdk_usages.len(), PROJECTED_FILE_COUNT);
    assert_eq!(projection.entities.len(), published.entity_count);
    assert_eq!(projection.statements.len(), published.statement_count);
    let stored_edges = store
        .run(|connection| {
            connection
                .query_row(
                    "SELECT COUNT(*) FROM software_relationships WHERE source_scope = ?1",
                    rusqlite::params![SOURCE_SCOPE],
                    |row| row.get::<_, usize>(0),
                )
                .map_err(crate::storage::StorageError::from)
        })
        .await
        .expect("legacy relationship storage should remain readable after phase resume");
    assert_eq!(
        stored_edges, 0,
        "resuming fenced publication must not recreate redundant relationship rows"
    );
    let completed_checkpoint = store
        .code_index_checkpoint(SOURCE_SCOPE.to_owned())
        .await
        .expect("checkpoint should load")
        .expect("checkpoint should exist");
    assert_eq!(completed_checkpoint.state, "completed");
    let published_status = store
        .code_repository_status("fixture".to_owned())
        .await
        .expect("repository status should load")
        .expect("repository should exist");
    assert_eq!(published_status.state, "fresh");
    assert!(!published_status.stale);
    assert_eq!(
        published_status.last_indexed_scope_id.as_deref(),
        Some(SOURCE_SCOPE)
    );
    let active = store
        .active_code_index_task("repo".to_owned())
        .await
        .expect("active task should load")
        .expect("worker completes the task after the publication response");
    assert_eq!(active.state, CodeIndexTaskState::Running);
}

#[tokio::test]
async fn maven_legacy_projection_phases_replay_reactor_before_fenced_publication() {
    for phase in ["files", "topics", "relationships", "ontology", "publish"] {
        let store = registered_store().await;
        let (session, fence) = begin_fenced_session(
            &store,
            SOURCE_SCOPE,
            "legacy-reactor",
            LEASE_OWNER,
            Default::default(),
        )
        .await;
        store
            .begin_code_index_session_with_fence(session.clone(), fence.clone())
            .await
            .unwrap();
        let content = "<project><groupId>x</groupId><artifactId>root</artifactId><version>1</version></project>";
        let mut facts = batch(SOURCE_SCOPE, 1);
        let mut pom = file(
            SOURCE_SCOPE,
            "pom",
            "pom.xml",
            "xml",
            CodeParseStatus::Parsed,
        );
        pom.byte_len = content.len();
        facts.files.push(pom);
        facts.chunks.push(crate::domain::RepositoryCodeChunkRecord {
            repository_id: "repo".into(),
            source_scope: SOURCE_SCOPE.into(),
            chunk_id: "pom-chunk".into(),
            file_id: "pom".into(),
            path: "pom.xml".into(),
            language_id: "xml".into(),
            content: content.into(),
            byte_range: crate::domain::RepositoryCodeRange {
                start: 0,
                end: content.len() as u32,
            },
            line_range: crate::domain::RepositoryCodeRange { start: 1, end: 1 },
            symbol_snapshot_id: None,
        });
        store
            .apply_code_index_batch_with_fence(facts, fence.clone())
            .await
            .unwrap();
        store
            .finalize_code_index_session_with_fence(session, fence.clone())
            .await
            .unwrap();
        crate::storage::stage_empty_business_projection_with_fence_for_test(
            &store,
            "repo",
            SOURCE_SCOPE,
            "commit",
            fence.clone(),
        )
        .await
        .unwrap();
        let reset_fence = fence.clone();
        store.run(move |connection| {
            let guard = lifecycle::publication_fence::prepare_guard(connection, reset_fence, None)?;
            software::advance_fenced_projection(connection, SOURCE_SCOPE, &guard)?;
            connection.execute("UPDATE software_global_status SET projection_schema_version = 8 WHERE source_scope = ?1", [SOURCE_SCOPE])?;
            connection.execute("UPDATE code_repository_index_checkpoints SET state = ?1 WHERE source_scope = ?2", rusqlite::params![format!("finalizing:software_projection:v2:{phase}"), SOURCE_SCOPE])?;
            Ok(())
        }).await.unwrap();
        let projection = store
            .refresh_software_global_projection_with_fence(SOURCE_SCOPE.into(), fence)
            .await
            .unwrap();
        assert!(!projection.status.stale);
        let count = store
            .run(|connection| {
                crate::storage::sqlite::maven::reactor::require_complete(connection, SOURCE_SCOPE)?;
                connection
                    .query_row(
                        "SELECT COUNT(*) FROM maven_reactor_modules WHERE source_scope = ?1",
                        [SOURCE_SCOPE],
                        |row| row.get::<_, usize>(0),
                    )
                    .map_err(crate::storage::StorageError::from)
            })
            .await
            .unwrap();
        assert_eq!(
            count, 1,
            "legacy phase {phase} must not skip reactor refresh"
        );
    }
}

#[tokio::test]
async fn code_index_persistence_performance_suite_projection_rechecks_lease_after_wal_conflict() {
    use crate::{
        domain::{CodeRepositoryRegistration, CodeSoftwareProjectionPhase},
        storage::{SqliteGraphStore, StorageError},
    };
    use rusqlite::hooks::{AuthAction, AuthContext, Authorization};

    for expire in [false, true] {
        // Two independent connections need a private, file-backed WAL.
        let (dir, store) = tokio::task::spawn_blocking(move || {
            let dir = std::env::temp_dir().join(format!(
                "projection-wal-{}-{}-{expire}",
                std::process::id(),
                now_millis()
            ));
            std::fs::create_dir(&dir).unwrap();
            let store = SqliteGraphStore::open(dir.join("test.sqlite")).unwrap();
            (dir, store)
        })
        .await
        .unwrap();
        store
            .upsert_code_repository(
                CodeRepositoryRegistration::new("repo", "fixture", "/tmp/repo", vec![], vec![])
                    .unwrap(),
            )
            .await
            .unwrap();
        let (_, fence) = staged_publication_session(&store, LEASE_OWNER).await;
        crate::storage::stage_empty_business_projection_with_fence_for_test(
            &store,
            "repo",
            SOURCE_SCOPE,
            "commit",
            fence.clone(),
        )
        .await
        .unwrap();

        let initial_fence = fence.clone();
        let (sent, received) = std::sync::mpsc::sync_channel(1);
        store
            .run(move |connection| {
                let guard =
                    lifecycle::publication_fence::prepare_guard(connection, initial_fence, None)?;
                for expected in [
                    CodeSoftwareProjectionPhase::Dependencies,
                    CodeSoftwareProjectionPhase::SdkUsages,
                    CodeSoftwareProjectionPhase::Lifecycle,
                ] {
                    let advance =
                        software::advance_fenced_projection(connection, SOURCE_SCOPE, &guard)?;
                    assert!(matches!(
                        advance,
                        software::FencedProjectionAdvance::Pending { checkpoint_state }
                            if checkpoint_state == expected.checkpoint_state()
                    ));
                }

                // Commit once after the scope read but before the writer upgrade.
                // This forces SQLITE_BUSY_SNAPSHOT without racing a timer.
                let mut other = Some(rusqlite::Connection::open(connection.path().unwrap())?);
                connection.authorizer(Some(move |context: AuthContext<'_>| {
                    if matches!(
                        context.action,
                        AuthAction::Update {
                            table_name: "code_repository_publication_fences",
                            ..
                        }
                    ) && let Some(writer) = other.take()
                    {
                        let changed = writer.execute(
                            "UPDATE code_repository_index_tasks
                             SET lease_expires_at_ms =
                                 CASE WHEN ?1 THEN 1 ELSE lease_expires_at_ms + 1 END
                             WHERE task_id = ?2 AND state = 'running'",
                            rusqlite::params![expire, guard.task_id()],
                        );
                        let _ = sent.try_send(changed);
                    }
                    Authorization::Allow
                }));
                Ok(())
            })
            .await
            .unwrap();
        let result = store
            .refresh_software_global_projection_with_fence(SOURCE_SCOPE.to_owned(), fence)
            .await;
        let checkpoint = store
            .code_index_checkpoint(SOURCE_SCOPE.to_owned())
            .await
            .unwrap()
            .unwrap();
        drop(store);
        tokio::task::spawn_blocking(move || std::fs::remove_dir_all(dir))
            .await
            .unwrap()
            .unwrap();

        assert_eq!(received.try_recv().unwrap().unwrap(), 1);
        if expire {
            assert!(matches!(
                result,
                Err(StorageError::InvalidInput(message)) if message.contains("no longer active")
            ));
            assert_eq!(
                checkpoint.state,
                CodeSoftwareProjectionPhase::Lifecycle.checkpoint_state()
            );
        } else {
            assert!(!result.unwrap().status.stale);
            assert_eq!(checkpoint.state, "completed");
        }
    }
}

#[tokio::test]
async fn fenced_status_rejects_missing_stale_and_wrong_repository_after_publication() {
    let store = registered_store().await;
    let (session, fence) = staged_publication_session(&store, LEASE_OWNER).await;
    crate::storage::stage_empty_business_projection_with_fence_for_test(
        &store,
        session.repository_id.clone(),
        SOURCE_SCOPE,
        session.resolved_commit_sha,
        fence.clone(),
    )
    .await
    .unwrap();
    store
        .refresh_software_global_status_with_fence(SOURCE_SCOPE.into(), fence)
        .await
        .unwrap();
    store
        .run(|connection| {
            assert!(
                software::refreshed_fenced_status(connection, "absent", "repo")
                    .unwrap_err()
                    .to_string()
                    .contains("disappeared")
            );
            assert!(
                software::refreshed_fenced_status(connection, SOURCE_SCOPE, "elsewhere")
                    .unwrap_err()
                    .to_string()
                    .contains("no longer belongs")
            );
            connection.execute(
                "UPDATE software_global_status SET stale=1 WHERE source_scope=?1",
                [SOURCE_SCOPE],
            )?;
            assert!(
                software::refreshed_fenced_status(connection, SOURCE_SCOPE, "repo")
                    .unwrap_err()
                    .to_string()
                    .contains("remained stale")
            );
            Ok(())
        })
        .await
        .unwrap();
}
