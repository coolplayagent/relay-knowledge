//! Observe a real fenced transition. A refused maintenance request must
//! leave the committed search manifest intact and the next phase runnable.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use rusqlite::{
    hooks::{AuthAction, AuthContext, Authorization},
    params,
};

use super::{batch, begin_fenced_session, file, registered_store, terminal_receipt};
use crate::{
    domain::{CodeIndexBatch, CodeIndexResourceBudget, CodeParseStatus},
    storage::{
        CodeIndexFinalizationStep, CodeIndexPublicationStore as _, StorageError,
        sqlite::code::{checkpoint_receipt, schema, scope_rows::PROBE_LIMIT},
    },
};

#[tokio::test]
async fn code_index_persistence_performance_suite_checkpoints_large_increments_after_commit() {
    const SCOPE: &str = "git_snapshot:wal-before-calls";
    for (references, batch_rows, incremental, expected) in [
        (1, 16, true, 0),
        (PROBE_LIMIT, PROBE_LIMIT + 1, true, 0),
        (PROBE_LIMIT, PROBE_LIMIT, false, 0),
        (PROBE_LIMIT, PROBE_LIMIT, true, 1),
    ] {
        let store = registered_store().await;
        let (mut session, fence) = begin_fenced_session(
            &store,
            SCOPE,
            "wal-before-calls",
            "wal-worker",
            CodeIndexResourceBudget {
                max_rows_per_batch: batch_rows,
                ..CodeIndexResourceBudget::default()
            },
        )
        .await;
        store
            .begin_code_index_session_with_fence(session.clone(), fence.clone())
            .await
            .unwrap();
        store
            .apply_code_index_batch_with_fence(
                CodeIndexBatch {
                    files: vec![file(SCOPE, "f", "lib.rs", "rust", CodeParseStatus::Parsed)],
                    ..batch(SCOPE, 1)
                },
                fence.clone(),
            )
            .await
            .unwrap();
        let receipt = incremental.then(|| {
            let receipt = terminal_receipt(&fence.task_id);
            session.base_resolved_commit_sha = Some(receipt.base_resolved_commit_sha.clone());
            checkpoint_receipt::encode(&receipt).unwrap()
        });
        let events = Arc::new(Mutex::new(Vec::new()));
        let observed = events.clone();
        let committed = Arc::new(AtomicBool::new(false));
        let marker = committed.clone();
        store
            .run(move |connection| {
                schema::ensure_code_query_indexes(connection)?;
                let tx = connection.transaction()?;
                tx.execute(
                    "WITH RECURSIVE ids(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM ids WHERE i<?2)
                 INSERT INTO code_repository_references
                    (repository_id,source_scope,reference_id,file_id,path,name,kind,
                     byte_start,byte_end,line_start,line_end)
                 SELECT 'repo',?1,printf('r%06d',i),'f','lib.rs','x','read',i,i+1,i,i FROM ids",
                    params![SCOPE, references],
                )?;
                tx.execute(
                    "UPDATE code_repository_index_checkpoints
                 SET state='finalizing:refresh_dependencies', committed_reference_count=?2,
                     incremental_summary_json=?3 WHERE source_scope=?1",
                    params![SCOPE, references, receipt],
                )?;
                tx.commit()?;
                if expected == 1 {
                    // Simulate losing the final checkpoint comparison after
                    // the manifest insert and progress deletion.
                    connection.execute_batch(
                        "CREATE TEMP TRIGGER reject_manifest BEFORE UPDATE OF state
                         ON code_repository_index_checkpoints
                         WHEN new.state='finalizing:rebuild_reference_search'
                         BEGIN SELECT RAISE(IGNORE); END;",
                    )?;
                }
                let committed = marker.clone();
                connection.commit_hook(Some(move || {
                    committed.store(true, Ordering::SeqCst);
                    false
                }));
                connection.authorizer(Some(move |request: AuthContext<'_>| {
                    if let AuthAction::Pragma {
                        pragma_name: "wal_checkpoint",
                        pragma_value,
                    } = request.action
                    {
                        observed.lock().unwrap().push((
                            request.database_name.map(str::to_owned),
                            pragma_value.map(str::to_owned),
                            marker.load(Ordering::SeqCst),
                        ));
                        return Authorization::Deny;
                    }
                    Authorization::Allow
                }));
                Ok(())
            })
            .await
            .unwrap();
        let mut manifest_visits = 0;
        let mut reject_manifest = expected == 1;
        let mut previous = None;
        for _ in 0..16 {
            committed.store(false, Ordering::SeqCst);
            let step = store
                .advance_code_index_session_with_fence(session.clone(), fence.clone())
                .await;
            if let Err(StorageError::Invariant(message)) = &step {
                assert!(
                    reject_manifest
                        && message.ends_with("to 'finalizing:rebuild_reference_search'")
                );
                assert!(!committed.load(Ordering::SeqCst));
                assert!(events.lock().unwrap().is_empty());
                let saved = store
                    .run(|connection| {
                        let state = connection.query_row(
                            "SELECT c.state FROM code_repository_index_checkpoints c
                             JOIN code_repository_reference_search_progress p USING(source_scope)
                             WHERE c.source_scope=?1 AND p.stage='build' AND p.built_count=p.build_total_count
                               AND NOT EXISTS (SELECT 1 FROM code_repository_reference_search_manifests
                                               WHERE source_scope=?1)",
                            [SCOPE],
                            |row| row.get::<_, String>(0),
                        )?;
                        connection.execute_batch("DROP TRIGGER reject_manifest")?;
                        Ok(state)
                    })
                    .await
                    .unwrap();
                assert_eq!(previous.as_ref(), Some(&saved));
                reject_manifest = false;
                continue;
            }
            let CodeIndexFinalizationStep::Pending { checkpoint_state } = step.unwrap() else {
                panic!("early publication");
            };
            if checkpoint_state == "finalizing:rebuild_reference_search" {
                manifest_visits += 1;
                if expected == 1 && manifest_visits == 1 {
                    // Repair returns to the same phase without committing
                    // another manifest. It must not trigger another sync.
                    store
                        .run(|connection| {
                            connection.execute_batch(
                                "DROP INDEX code_repository_imports_scope_path_line_lookup",
                            )?;
                            Ok(())
                        })
                        .await
                        .unwrap();
                }
            }
            assert_eq!(
                events.lock().unwrap().len(),
                if manifest_visits > 0 { expected } else { 0 }
            );
            if checkpoint_state == "finalizing:rebuild_calls" {
                break;
            }
            previous = Some(checkpoint_state);
        }
        assert!(!reject_manifest);
        assert_eq!(manifest_visits, 1 + expected);
        if expected == 1 {
            assert_eq!(
                events.lock().unwrap().as_slice(),
                &[(Some("main".to_owned()), Some("PASSIVE".to_owned()), true)]
            );
        }
        let row: (String, usize, usize) = store
            .run(move |connection| {
                Ok(connection.query_row(
                    "SELECT state, reference_count, group_count
                     FROM code_repository_index_checkpoints
                     JOIN code_repository_reference_search_manifests USING(source_scope)
                     WHERE source_scope=?1",
                    [SCOPE],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )?)
            })
            .await
            .unwrap();
        assert_eq!(row, ("finalizing:rebuild_calls".to_owned(), references, 1));
    }
}
