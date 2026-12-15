//! An unpublished incremental target must derive call identities from its
//! own references after durable takeover, including on unchanged paths.

use super::{CodeIndexSnapshot, FILE_COUNT, SqliteGraphStore, exercise_fenced_clone};
use crate::{
    domain::{CodeCallRecord, CodeIndexPublicationFence},
    storage::{CodeIndexPublicationInput, CodeIndexPublicationStore as _, StorageError},
};

pub(super) async fn reject_changed_delta(
    store: &SqliteGraphStore,
    snapshot: &CodeIndexPublicationInput,
    fence: &CodeIndexPublicationFence,
) {
    let before = super::clone_observation(store, &snapshot.source_scope).await;
    let mut changed = (**snapshot).clone();
    changed.chunks[0].content.push_str("changed");
    let error = store
        .apply_code_index_snapshot_page(changed.into(), fence.clone())
        .await
        .expect_err("changing a fact at the same target must invalidate the persisted proof");
    assert!(
        matches!(error, StorageError::Invariant(message) if message.contains("progress identity"))
    );
    assert_eq!(
        super::clone_observation(store, &snapshot.source_scope).await,
        before
    );
}

#[tokio::test]
async fn code_index_persistence_performance_suite_incremental_edges_materialize_once() {
    exercise_fenced_clone(true).await;
}

pub(super) fn add_calls(base: &mut CodeIndexSnapshot) {
    for (index, reference) in base.references.iter_mut().enumerate() {
        reference.kind = "call".into();
        // Keep the replaced first file's key. Reverse the remaining keys
        // to distinguish cursor order from locality within each admitted page.
        if index != 0 {
            reference.reference_id = format!("reference-{:03}", FILE_COUNT - index);
        }
        base.calls.push(CodeCallRecord {
            repository_id: reference.repository_id.clone(),
            source_scope: reference.source_scope.clone(),
            file_id: reference.file_id.clone(),
            path: reference.path.clone(),
            call_id: format!("base-call-{index}"),
            caller_symbol_snapshot_id: None,
            caller_name: None,
            callee_symbol_snapshot_id: None,
            callee_name: reference.name.clone(),
            target_hint: reference.target_hint.clone(),
            resolution_state: reference.resolution_state.clone(),
            confidence_basis_points: reference.confidence_basis_points,
            confidence_tier: reference.confidence_tier.clone(),
            line_range: reference.line_range.clone(),
            byte_range: Some(reference.byte_range.clone()),
        });
    }
}

pub(super) async fn check_calls(store: &SqliteGraphStore, target: &str, finalized: bool) {
    let target = target.to_owned();
    store
        .run(move |connection| {
            let expected = if finalized { FILE_COUNT - 1 } else { 0 };
            let counts: (usize, usize, usize, usize) = connection.query_row(
                "SELECT
                (SELECT count(*) FROM code_repository_calls WHERE source_scope=?1),
                (SELECT count(*) FROM code_repository_search_metadata
                 WHERE source_scope=?1 AND document_kind='call'),
                (SELECT count(*) FROM code_repository_calls edge
                 JOIN code_repository_search_metadata m
                   ON m.source_scope=edge.source_scope AND m.record_id=edge.call_id
                  AND m.document_kind='call' AND m.path=edge.path
                 JOIN code_repository_search s
                   ON s.rowid=m.search_rowid AND s.source_scope=m.source_scope
                  AND s.record_id=m.record_id AND s.path=m.path AND s.document_kind='call'
                 WHERE edge.source_scope=?1 AND edge.call_id NOT LIKE 'base-call-%'
                   AND edge.callee_name <> 'base_name_0' AND instr(s.content, edge.callee_name)>0),
                (SELECT count(*) FROM code_repository_calls WHERE source_scope<>?1)",
                [&target],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )?;
            assert_eq!(counts, (expected, expected, expected, FILE_COUNT));
            let groups: (usize, usize, usize) = connection.query_row(
                "SELECT
                    (SELECT count(*) FROM code_repository_reference_search_groups WHERE source_scope=?1),
                    (SELECT count(*) FROM code_repository_search_metadata
                     WHERE source_scope=?1 AND document_kind='reference'),
                    (SELECT count(*) FROM code_repository_reference_search_groups g
                     JOIN code_repository_search_metadata m
                       ON m.source_scope=g.source_scope AND m.record_id=g.group_id
                      AND m.document_kind='reference' AND m.path=g.path
                     JOIN code_repository_search s
                       ON s.rowid=m.search_rowid AND s.source_scope=m.source_scope
                      AND s.record_id=m.record_id AND s.path=m.path AND s.document_kind='reference'
                     WHERE g.source_scope=?1 AND g.occurrence_count=1
                       AND g.name <> 'base_name_0' AND instr(s.content, g.name)>0)",
                [&target],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )?;
            let owners = if finalized { FILE_COUNT } else { 0 };
            assert_eq!(groups, (owners, owners, owners));
            let mut query = connection.prepare(
                "SELECT path FROM code_repository_references
             WHERE source_scope=?1 AND kind='call' ORDER BY rowid LIMIT 2",
            )?;
            let paths = query
                .query_map([&target], |row| row.get(0))?
                .collect::<rusqlite::Result<Vec<String>>>()?;
            assert_eq!(paths.len(), 2);
            assert!(paths[0] < paths[1], "{paths:?}");
            Ok(())
        })
        .await
        .unwrap();
}
