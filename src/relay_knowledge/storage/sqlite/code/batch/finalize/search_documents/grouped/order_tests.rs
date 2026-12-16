//! Commit and reload each proof and discovery page. Logical IDs deliberately
//! interleave files and the final row lowers a minimum from the first page.

use rusqlite::Connection;

use super::super::{
    super::tests::{initialize_reference_search_progress, search_database},
    ReferenceSearchAdvance, advance_reference_search_progress, load_progress, sql,
};
use crate::domain::{
    CodeIndexResourceBudget, CodeReferenceSearchRebuild as Checkpoint,
    CodeReferenceSearchRebuildStage::{self as Stage, Build, Cleanup, Discover},
};

const COUNT: usize = 520 * 64 + 1;

fn fixture(budget: CodeIndexResourceBudget) -> Connection {
    let mut db = search_database();
    let tx = db.transaction().unwrap();
    tx.execute_batch(
        "WITH RECURSIVE seq(i) AS (VALUES(0) UNION ALL SELECT i+1 FROM seq WHERE i<519)
         INSERT INTO code_repository_files SELECT 'scope', printf('src/%04d.rs', i), 'rust' FROM seq;
         INSERT INTO code_repository_references
             VALUES ('other', 'r000001', 'src/0000.rs', 'needle', 'read', NULL);
         WITH RECURSIVE seq(i) AS (VALUES(0) UNION ALL SELECT i+1 FROM seq WHERE i<33279)
         INSERT INTO code_repository_references
             SELECT 'scope', printf('r%06d',1+i/64+(i%64)*520), printf('src/%04d.rs',i/64),
                    'needle', 'read', NULL FROM seq;
         INSERT INTO code_repository_references
             VALUES ('scope', 'r000000', 'src/0000.rs', 'needle', 'read', '');
         CREATE TABLE merges(previous_id TEXT, current_id TEXT);
         CREATE TRIGGER count_merges AFTER UPDATE ON code_repository_reference_search_groups
             BEGIN INSERT INTO merges VALUES (old.group_id,new.group_id); END;",
    ).unwrap();
    initialize_reference_search_progress(&tx, "scope", budget, COUNT).unwrap();
    tx.commit().unwrap();
    db
}

fn checkpoint(stage: Stage, completed_page_ordinal: usize) -> Checkpoint {
    Checkpoint {
        protocol_version: 2,
        stage,
        completed_page_ordinal,
    }
}

fn step(db: &mut Connection, from: Checkpoint, to: Option<Checkpoint>) {
    let tx = db.transaction().unwrap();
    let next = advance_reference_search_progress(&tx, "scope", from).unwrap();
    assert_eq!(
        next,
        to.map_or(ReferenceSearchAdvance::Complete, |next| {
            ReferenceSearchAdvance::Pending {
                stage: next.stage,
                completed_page_ordinal: next.completed_page_ordinal,
            }
        })
    );
    tx.commit().unwrap();
}

#[test]
fn code_index_persistence_performance_suite_discovery_merges_only_split_file_groups() {
    let mut db = fixture(CodeIndexResourceBudget::default());
    step(
        &mut db,
        checkpoint(Cleanup, 0),
        Some(checkpoint(Cleanup, 1)),
    );
    step(
        &mut db,
        checkpoint(Cleanup, 1),
        Some(checkpoint(Discover, 0)),
    );
    step(
        &mut db,
        checkpoint(Discover, 0),
        Some(checkpoint(Discover, 1)),
    );
    {
        let tx = db.transaction().unwrap();
        let p = load_progress(&tx, "scope").unwrap();
        assert_eq!(p.cleanup_cursor_rowid, Some(2));
        assert_eq!(p.discovered_reference_count, 32_768);
        assert_eq!(p.discovered_group_count, 512);
        // A lost commit must not advance the cursor or count a merge twice.
        advance_reference_search_progress(&tx, "scope", checkpoint(Discover, 1)).unwrap();
        tx.rollback().unwrap();
    }
    step(
        &mut db,
        checkpoint(Discover, 1),
        Some(checkpoint(Discover, 2)),
    );
    step(&mut db, checkpoint(Discover, 2), Some(checkpoint(Build, 0)));
    step(&mut db, checkpoint(Build, 0), Some(checkpoint(Build, 1)));
    step(&mut db, checkpoint(Build, 1), None);
    let merges: (usize, String, String) = db
        .query_row(
            "SELECT count(*),min(previous_id),min(current_id) FROM merges",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(merges, (1, "r000001".to_owned(), "r000000".to_owned()));
    let totals: (usize, usize, usize) = db
        .query_row(
            "SELECT count(*),sum(occurrence_count),max(occurrence_count)
         FROM code_repository_reference_search_groups g
         JOIN code_repository_search_metadata m ON m.source_scope=g.source_scope
           AND m.record_id=g.group_id AND m.document_kind='reference' AND m.path=g.path
         JOIN code_repository_search s ON s.rowid=m.search_rowid AND s.record_id=g.group_id
           AND s.source_scope=g.source_scope AND s.path=g.path AND s.language_id=g.language_id
         WHERE g.source_scope='scope' AND s.content MATCH 'needle'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(totals, (520, COUNT, 65));
    let manifest: (usize, usize) = db
        .query_row(
            "SELECT reference_count, group_count FROM code_repository_reference_search_manifests
         WHERE source_scope='scope' AND projection_version=2",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(manifest, (COUNT, 520));
}

#[test]
fn code_index_persistence_performance_suite_discovery_seeks_both_rowid_bounds() {
    let db = search_database();
    for (query, arity) in [
        (sql::DISCOVERY_SCAN_ROWS, 3),
        (sql::DISCOVERY_UPSERT_ROWS, 5),
        (sql::BUILD_SCAN_ROWS, 3),
        (sql::BUILD_INSERT_SEARCH_ROWS, 3),
    ] {
        let mut stmt = db.prepare(&format!("EXPLAIN QUERY PLAN {query}")).unwrap();
        let details = stmt
            .query_map(rusqlite::params_from_iter(1..=arity), |r| {
                r.get::<_, String>(3)
            })
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
            .join("\n");
        assert!(
            details.contains("USING INTEGER PRIMARY KEY (rowid>? AND rowid<?)"),
            "{details}"
        );
        assert!(
            !details.contains("USE TEMP B-TREE FOR ORDER BY"),
            "{details}"
        );
    }
}

#[test]
fn incomplete_or_interleaved_scopes_retain_logical_keys() {
    for (mutation, proof_page) in [
        (
            "UPDATE code_repository_references SET rowid=50000 WHERE rowid=3",
            true,
        ),
        (
            "UPDATE code_repository_references SET reference_id=hex(zeroblob(3000))
             WHERE rowid=2",
            false,
        ),
        (
            "INSERT INTO code_repository_reference_search_groups(
                rowid,source_scope,group_id,name,kind,path,target_hint,language_id,occurrence_count
             ) VALUES (9223372036854775807,'other','id','n','k','p','','',1)",
            false,
        ),
    ] {
        let mut db = fixture(CodeIndexResourceBudget::default());
        db.execute_batch(mutation).unwrap();
        let ordinal = usize::from(proof_page);
        if proof_page {
            step(
                &mut db,
                checkpoint(Cleanup, 0),
                Some(checkpoint(Cleanup, 1)),
            );
        }
        step(
            &mut db,
            checkpoint(Cleanup, ordinal),
            Some(checkpoint(Discover, 0)),
        );
        step(
            &mut db,
            checkpoint(Discover, 0),
            Some(checkpoint(Discover, 1)),
        );
        let tx = db.transaction().unwrap();
        let p = load_progress(&tx, "scope").unwrap();
        assert!(p.cleanup_cursor_rowid.is_none() && p.cleanup_cursor_record_id.is_none());
        assert_eq!(p.discovered_reference_count, 32_768);
        assert_eq!(p.discovery_cursor_reference_id.as_deref(), Some("r032767"));
        assert_eq!(p.discovered_group_count, 520);
    }
}

#[test]
fn invalid_proof_anchors_or_discovery_owners_cannot_advance() {
    let mut db = fixture(CodeIndexResourceBudget::default());
    step(
        &mut db,
        checkpoint(Cleanup, 0),
        Some(checkpoint(Cleanup, 1)),
    );
    for mutation in [
        "UPDATE code_repository_reference_search_progress SET cleanup_cursor_rowid=1",
        "UPDATE code_repository_reference_search_progress SET cleanup_cursor_record_id='{}'",
        "UPDATE code_repository_references SET reference_id='moved' WHERE rowid=
         (SELECT cleanup_cursor_rowid FROM code_repository_reference_search_progress)",
        "UPDATE code_repository_reference_search_progress SET expected_reference_count=41234",
    ] {
        let tx = db.transaction().unwrap();
        tx.execute_batch(mutation).unwrap();
        assert!(advance_reference_search_progress(&tx, "scope", checkpoint(Cleanup, 1)).is_err());
    }
    step(
        &mut db,
        checkpoint(Cleanup, 1),
        Some(checkpoint(Discover, 0)),
    );
    for mutation in [
        "UPDATE code_repository_reference_search_progress SET cleanup_cursor_record_id='rowid-v1:12'",
        "DELETE FROM code_repository_references WHERE rowid=10",
        "UPDATE code_repository_references SET source_scope='other' WHERE rowid=9",
        "INSERT INTO code_repository_reference_search_groups
         VALUES ('scope', 'r000000', 'needle', 'read', 'src/0000.rs', '', 'rust', 1)",
    ] {
        let tx = db.transaction().unwrap();
        tx.execute_batch(mutation).unwrap();
        assert!(advance_reference_search_progress(&tx, "scope", checkpoint(Discover, 0)).is_err());
    }
    step(
        &mut db,
        checkpoint(Discover, 0),
        Some(checkpoint(Discover, 1)),
    );
    for mutation in [
        "DELETE FROM code_repository_references WHERE rowid=32769",
        "DELETE FROM code_repository_references WHERE rowid>=32770",
        "UPDATE code_repository_reference_search_groups SET group_id='r000000' WHERE group_id='r000001'",
        "UPDATE code_repository_reference_search_groups SET group_id='r000522' WHERE group_id='r000001'",
    ] {
        let tx = db.transaction().unwrap();
        tx.execute_batch(mutation).unwrap();
        assert!(advance_reference_search_progress(&tx, "scope", checkpoint(Discover, 1)).is_err());
    }
    let tx = db.transaction().unwrap();
    assert!(advance_reference_search_progress(&tx, "scope", checkpoint(Discover, 0)).is_err());
    assert_eq!(
        tx.query_row("SELECT count(*) FROM merges", [], |r| r.get::<_, usize>(0))
            .unwrap(),
        0
    );
}

#[test]
fn discovery_charges_the_marker_and_stops_before_an_oversized_payload() {
    let mut db = fixture(CodeIndexResourceBudget {
        max_bytes_per_batch: 300_000,
        ..CodeIndexResourceBudget::default()
    });
    step(
        &mut db,
        checkpoint(Cleanup, 0),
        Some(checkpoint(Cleanup, 1)),
    );
    step(
        &mut db,
        checkpoint(Cleanup, 1),
        Some(checkpoint(Discover, 0)),
    );
    {
        let tx = db.transaction().unwrap();
        tx.execute(
            "UPDATE code_repository_references SET target_hint=hex(zeroblob(150000))
                    WHERE rowid=2",
            [],
        )
        .unwrap();
        assert!(matches!(
            advance_reference_search_progress(&tx, "scope", checkpoint(Discover, 0)),
            Err(crate::storage::StorageError::CapacityExceeded(_))
        ));
        assert_eq!(
            load_progress(&tx, "scope")
                .unwrap()
                .discovered_reference_count,
            0
        );
    }
    db.execute(
        "UPDATE code_repository_references SET target_hint=hex(zeroblob(149930))
                WHERE rowid=11",
        [],
    )
    .unwrap();
    step(
        &mut db,
        checkpoint(Discover, 0),
        Some(checkpoint(Discover, 1)),
    );
    let tx = db.transaction().unwrap();
    let p = load_progress(&tx, "scope").unwrap();
    assert_eq!(
        (p.discovered_reference_count, p.discovered_group_count),
        (9, 1)
    );
    assert_eq!(p.discovery_cursor_reference_id.as_deref(), Some("r004161"));
    let occurrences: usize = tx.query_row(
        "SELECT occurrence_count FROM code_repository_reference_search_groups WHERE source_scope='scope'",
        [], |r| r.get(0),
    ).unwrap();
    assert_eq!(occurrences, 9);
    assert!(matches!(
        advance_reference_search_progress(&tx, "scope", checkpoint(Discover, 1)),
        Err(crate::storage::StorageError::CapacityExceeded(_))
    ));
}

#[test]
fn paid_cleanup_or_insufficient_probe_headroom_keeps_the_original_step_bound() {
    for paid in [true, false] {
        let mut budget = CodeIndexResourceBudget::default();
        if !paid {
            budget.max_bytes_per_batch = super::PROBE_BYTES + super::MARKER_BYTES;
        }
        let mut db = fixture(budget);
        if paid {
            db.execute_batch(
                "INSERT INTO code_repository_reference_search_groups
                 VALUES ('scope','old','needle','read','old.rs','','rust',1);
                 INSERT INTO code_repository_search VALUES
                   ('scope','reference','old','old.rs','rust','needle read old.rs');
                 INSERT INTO code_repository_search_metadata
                   SELECT source_scope,document_kind,record_id,path,rowid FROM code_repository_search;",
            ).unwrap();
            step(
                &mut db,
                checkpoint(Cleanup, 0),
                Some(checkpoint(Cleanup, 1)),
            );
        }
        step(
            &mut db,
            checkpoint(Cleanup, usize::from(paid)),
            Some(checkpoint(Discover, 0)),
        );
        let tx = db.transaction().unwrap();
        let p = load_progress(&tx, "scope").unwrap();
        assert_eq!(p.cleaned_count, usize::from(paid));
        assert!(p.cleanup_cursor_rowid.is_none() && p.cleanup_cursor_record_id.is_none());
    }
}

fn discovered_groups() -> Connection {
    let mut db = fixture(CodeIndexResourceBudget::default());
    // Every occurrence now has a distinct key. The smallest logical ID
    // belongs to the last group in its file instead of the first one.
    db.execute_batch(
        "UPDATE code_repository_references SET name=printf('n%06d',rowid)
         WHERE source_scope='scope';",
    )
    .unwrap();
    for (from, to) in [
        (checkpoint(Cleanup, 0), checkpoint(Cleanup, 1)),
        (checkpoint(Cleanup, 1), checkpoint(Discover, 0)),
        (checkpoint(Discover, 0), checkpoint(Discover, 1)),
        (checkpoint(Discover, 1), checkpoint(Discover, 2)),
    ] {
        step(&mut db, from, Some(to));
    }
    db
}

#[test]
fn code_index_persistence_performance_suite_builds_dense_groups_in_file_order_after_replay() {
    let mut db = discovered_groups();
    // Roll back the first group proof and repeat it from the same checkpoint.
    {
        let tx = db.transaction().unwrap();
        advance_reference_search_progress(&tx, "scope", checkpoint(Discover, 2)).unwrap();
        let mut progress = load_progress(&tx, "scope").unwrap();
        assert_eq!(progress.discovered_group_count, COUNT);
        assert_eq!(progress.built_count, 0);
        assert!(progress.build_cursor_group_id.is_some());
        // After a proof commit a smaller budget must fail closed. Switching
        // orders here would discard the persisted progress of this attempt.
        progress.page_byte_limit = super::PROBE_BYTES + super::MARKER_BYTES;
        assert!(matches!(
            super::group_order(&tx, "scope", &progress),
            Err(crate::storage::StorageError::CapacityExceeded(_))
        ));
        tx.rollback().unwrap();
    }
    step(
        &mut db,
        checkpoint(Discover, 2),
        Some(checkpoint(Discover, 3)),
    );
    for mutation in [
        "UPDATE code_repository_reference_search_progress SET build_cursor_group_id='bad'",
        "UPDATE code_repository_reference_search_progress SET build_cursor_group_id='\"Keys\"'",
        "UPDATE code_repository_reference_search_progress SET build_cursor_group_id=hex(zeroblob(129))",
        "UPDATE code_repository_reference_search_progress SET completed_page_ordinal=1",
        "UPDATE code_repository_reference_search_progress SET completed_page_ordinal=2",
        "UPDATE code_repository_reference_search_progress SET discovery_cursor_reference_id='stale'",
        "UPDATE code_repository_reference_search_progress SET discovered_group_count=32765",
        "UPDATE code_repository_reference_search_progress SET discovered_group_count=32766",
        "UPDATE code_repository_reference_search_progress
         SET discovered_group_count=discovered_group_count-1",
        "UPDATE code_repository_reference_search_progress
         SET discovered_reference_count=discovered_reference_count-1,
             discovered_group_count=discovered_group_count-1",
        "UPDATE code_repository_reference_search_groups SET group_id='changed'
         WHERE rowid=(SELECT json_extract(build_cursor_group_id,'$.Probe.after')
            FROM code_repository_reference_search_progress)",
    ] {
        let tx = db.transaction().unwrap();
        tx.execute_batch(mutation).unwrap();
        let ordinal = load_progress(&tx, "scope").unwrap().completed_page_ordinal;
        assert!(
            advance_reference_search_progress(&tx, "scope", checkpoint(Discover, ordinal)).is_err(),
            "{mutation}"
        );
        tx.rollback().unwrap();
    }
    step(&mut db, checkpoint(Discover, 3), Some(checkpoint(Build, 0)));
    for mutation in [
        "UPDATE code_repository_reference_search_groups SET source_scope='another' WHERE rowid=42",
        "UPDATE code_repository_reference_search_progress SET cleanup_cursor_rowid=9223372036854775807",
        "UPDATE code_repository_reference_search_progress SET build_total_count=32768",
        "UPDATE code_repository_reference_search_progress SET cleanup_cursor_record_id='unsupported'",
    ] {
        let tx = db.transaction().unwrap();
        tx.execute_batch(mutation).unwrap();
        assert!(
            advance_reference_search_progress(&tx, "scope", checkpoint(Build, 0)).is_err(),
            "{mutation}"
        );
        tx.rollback().unwrap();
    }
    step(&mut db, checkpoint(Build, 0), Some(checkpoint(Build, 1)));
    {
        let tx = db.transaction().unwrap();
        let state = load_progress(&tx, "scope").unwrap();
        assert_eq!(state.cleanup_cursor_rowid, Some(1));
        assert_eq!(state.built_count, 32768);
        let matched: usize = tx
            .query_row(
                "SELECT count(*) FROM code_repository_search_metadata m
             JOIN code_repository_reference_search_groups g ON g.source_scope=m.source_scope
               AND g.group_id=m.record_id AND g.path=m.path AND g.rowid=m.search_rowid
             WHERE m.source_scope='scope' AND m.document_kind='reference'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(matched, state.built_count);
        // A saved group ID cannot be the endpoint of an empty prefix.
        // In particular the planner must never seek to low - 1.
        let mut corrupt = state;
        corrupt.built_count = 0;
        assert!(matches!(
            super::super::build_page_plan(&tx, "scope", &corrupt),
            Err(crate::storage::StorageError::Invariant(_))
        ));
        advance_reference_search_progress(&tx, "scope", checkpoint(Build, 1)).unwrap();
        tx.rollback().unwrap();
    }
    for mutation in [
        "UPDATE code_repository_reference_search_groups SET group_id='replaced' WHERE rowid=32768",
        "DELETE FROM code_repository_reference_search_groups WHERE rowid=33281",
        "UPDATE code_repository_reference_search_progress SET build_cursor_group_id='foreign'",
    ] {
        let tx = db.transaction().unwrap();
        tx.execute_batch(mutation).unwrap();
        assert!(
            advance_reference_search_progress(&tx, "scope", checkpoint(Build, 1)).is_err(),
            "{mutation}"
        );
        assert_eq!(load_progress(&tx, "scope").unwrap().built_count, 32768);
        tx.rollback().unwrap();
    }
    step(&mut db, checkpoint(Build, 1), Some(checkpoint(Build, 2)));
    {
        let tx = db.transaction().unwrap();
        tx.execute(
            "UPDATE code_repository_reference_search_groups SET group_id='changed' WHERE rowid=?1",
            [COUNT],
        )
        .unwrap();
        assert!(advance_reference_search_progress(&tx, "scope", checkpoint(Build, 2)).is_err());
        assert_eq!(load_progress(&tx, "scope").unwrap().built_count, COUNT);
        tx.rollback().unwrap();
    }
    step(&mut db, checkpoint(Build, 2), None);
    let total: usize = db
        .query_row(
            "SELECT count(*) FROM code_repository_search_metadata m
         JOIN code_repository_search s ON s.rowid=m.search_rowid AND s.source_scope=m.source_scope
          AND s.record_id=m.record_id AND s.path=m.path AND s.document_kind=m.document_kind
         WHERE m.source_scope='scope' AND m.document_kind='reference'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(total, COUNT);
}

#[test]
fn sparse_groups_or_an_exhausted_proof_allowance_keep_logical_build_cursors() {
    let mut db = discovered_groups();
    {
        let tx = db.transaction().unwrap();
        let mut state = load_progress(&tx, "scope").unwrap();
        state.completed_page_ordinal = COUNT;
        assert!(matches!(
            super::group_order(&tx, "scope", &state).unwrap(),
            super::Cursor::Keys
        ));
        state.completed_page_ordinal = 2;
        state.page_byte_limit = super::PROBE_BYTES + super::MARKER_BYTES;
        assert!(matches!(
            super::group_order(&tx, "scope", &state).unwrap(),
            super::Cursor::Keys
        ));
        tx.rollback().unwrap();
    }
    {
        let tx = db.transaction().unwrap();
        // More stored groups than the frozen count would require an extra
        // proof page even though all counted groups have been visited.
        tx.execute_batch(
            "INSERT INTO code_repository_reference_search_groups
             SELECT source_scope, 'extra-' || group_id, 'extra-' || name, kind, path,
                    target_hint, language_id, occurrence_count
             FROM code_repository_reference_search_groups WHERE source_scope='scope' LIMIT 32765;",
        )
        .unwrap();
        advance_reference_search_progress(&tx, "scope", checkpoint(Discover, 2)).unwrap();
        assert!(advance_reference_search_progress(&tx, "scope", checkpoint(Discover, 3)).is_err());
        tx.rollback().unwrap();
    }
    db.execute_batch(
        "UPDATE code_repository_reference_search_groups SET rowid=90000 WHERE rowid=4;
         INSERT INTO code_repository_reference_search_groups VALUES (
            'another','foreign','unrelated','read','foreign.rs','','rust',1
         );",
    )
    .unwrap();
    step(
        &mut db,
        checkpoint(Discover, 2),
        Some(checkpoint(Discover, 3)),
    );
    step(&mut db, checkpoint(Discover, 3), Some(checkpoint(Build, 0)));
    step(&mut db, checkpoint(Build, 0), Some(checkpoint(Build, 1)));
    {
        let tx = db.transaction().unwrap();
        let state = load_progress(&tx, "scope").unwrap();
        assert_eq!(state.cleanup_cursor_rowid, None);
        assert_eq!(state.build_cursor_group_id.as_deref(), Some("r032767"));
        tx.commit().unwrap();
    }
    step(&mut db, checkpoint(Build, 1), Some(checkpoint(Build, 2)));
    step(&mut db, checkpoint(Build, 2), None);
    let counts: (usize, usize) = db
        .query_row(
            "SELECT count(*),sum(source_scope<>'scope') FROM code_repository_search_metadata",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(counts, (COUNT, 0));
}
