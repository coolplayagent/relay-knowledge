//! Use real checkpoint and FTS tables, reopening the persisted position on
//! every page. Logical IDs deliberately interleave independent source files.

use std::cell::Cell;

use crate::storage::sqlite::code::scope_rows::PROBE_ROWS;
use rusqlite::{Connection, params};

use super::{
    super::{
        all_clone_tables, search_page, table_count, table_page,
        tests::{sample_identity, sample_progress},
    },
    *,
};
use crate::{domain::CodeIndexResourceBudget, storage::sqlite::code::schema};

fn database(references: usize) -> (Connection, CloneIdentity, CloneProgress) {
    let db = Connection::open_in_memory().unwrap();
    schema::initialize_code_schema(&db).unwrap();
    schema::ensure_code_query_indexes(&db).unwrap();
    db.execute_batch(
        "INSERT INTO code_repositories (
             repository_id, alias, root_path, path_filters_json, language_filters_json,
             state, indexed_file_count, symbol_count, reference_count, chunk_count, stale
         ) VALUES ('repo','demo','/demo','[]','[]','indexing',0,0,0,0,1);
         INSERT INTO code_repository_scopes (
             source_scope, repository_id, resolved_commit_sha, tree_hash, path_filters_json,
             language_filters_json, indexed_file_count, symbol_count, reference_count, chunk_count, stale
         ) VALUES ('base','repo','old','a','[]','[]',0,0,0,0,0),
                  ('target','repo','new','b','[]','[]',0,0,0,0,1);",
    ).unwrap();
    if references != 0 {
        db.execute(
            "WITH RECURSIVE seq(i) AS (VALUES(0) UNION ALL SELECT i+1 FROM seq WHERE i+1 < ?1)
             INSERT INTO code_repository_references (
                repository_id,source_scope,reference_id,file_id,path,name,kind,
                byte_start,byte_end,line_start,line_end
             ) SELECT 'repo','base',printf('%04d-%04d',i%64,i/64),i/64,
                      printf('src/%04d.rs',i/64),'target','call',i%64,i%64+1,1,1 FROM seq",
            [references],
        )
        .unwrap();
    }
    let budget = CodeIndexResourceBudget::new(
        512,
        1024 * 1024,
        MAX_SOURCE_ROWS_PER_PAGE + PAGE_FIXED_MUTATION_ROWS,
    )
    .unwrap();
    let identity = sample_identity("target", "repo", budget);
    let mut current = sample_progress("target", "repo", budget);
    current.base_source_fact_row_upper_bound = references.max(MAX_SOURCE_ROWS_PER_PAGE);
    current.base_manifest_reference_count = references;
    current.table_ordinal = all_clone_tables()
        .position(|t| t.table == "code_repository_references")
        .unwrap();
    (db, identity, current)
}

fn persist(db: &mut Connection, current: &CloneProgress) {
    let tx = db.transaction().unwrap();
    progress::insert(&tx, current, 1).unwrap();
    tx.execute(
        "INSERT INTO code_repository_index_checkpoints (
             source_scope, repository_id, state, resolved_commit_sha, tree_hash, path_filters_json,
             language_filters_json, total_path_count, parsed_file_count, committed_file_count,
             committed_symbol_count, committed_reference_count, committed_chunk_count,
             batch_count, resource_budget_json, updated_at_ms
         ) VALUES ('target','repo',?1,'new','b','[]','[]',0,0,0,0,0,0,0,'{}',1)",
        [progress::checkpoint_state(current).unwrap()],
    )
    .unwrap();
    tx.execute("INSERT INTO code_repository_incremental_clone_affected_paths VALUES ('target', 'src/0001.rs')", []).unwrap();
    tx.commit().unwrap();
}

fn step(db: &mut Connection, identity: &CloneIdentity) -> Result<CloneProgress, StorageError> {
    let tx = db.transaction()?;
    let current = progress::load(&tx, "target")?.unwrap();
    if let Some(input) = prepare(&tx, &current, identity, 2)? {
        if current.phase == progress::PHASE_TABLES {
            table_page::advance(&tx, &current, input, identity, 2)?;
        } else {
            search_page::advance(&tx, &current, input, identity, 2)?;
        }
    }
    tx.commit()?;
    let next = progress::load(db, "target")?.unwrap();
    assert_eq!(
        next.completed_page_ordinal,
        current.completed_page_ordinal + 1
    );
    let checkpoint: String = db.query_row(
        "SELECT state FROM code_repository_index_checkpoints WHERE source_scope='target'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(checkpoint, progress::checkpoint_state(&next)?);
    Ok(next)
}

#[test]
fn code_index_persistence_performance_suite_clone_keeps_file_locality_across_checkpoints() {
    const FILES: usize = 520;
    const ROWS: usize = FILES * 64;
    let (mut db, identity, initial) = database(ROWS);
    persist(&mut db, &initial);
    let first = step(&mut db, &identity).unwrap();
    assert_eq!((first.scanned_total_rows, first.copied_total_rows), (0, 0));
    assert_eq!(first.cursor_tiebreaker.as_deref(), Some(MARKER));
    let mut current = step(&mut db, &identity).unwrap();
    assert_eq!(current.scanned_table_rows, 0);
    while current.table_ordinal == initial.table_ordinal {
        let previous = current.scanned_total_rows;
        current = step(&mut db, &identity).unwrap();
        assert!(current.scanned_total_rows > previous);
        assert!(current.completed_page_ordinal < 64);
    }
    assert_eq!(current.scanned_total_rows, ROWS);
    assert_eq!(current.cloned_reference_count, ROWS - 64);
    assert_eq!(current.copied_total_rows, ROWS - 64);
    assert!(current.cursor_key.is_none() && current.cursor_tiebreaker.is_none());
    // The 512-file caller cache would have to reload the same files for
    // every page of scattered primary keys. Each retained path is one run.
    let runs: usize = db
        .query_row(
            "SELECT count(*) FROM code_repository_references r
         LEFT JOIN code_repository_references previous ON previous.rowid = r.rowid - 1
           AND previous.source_scope = r.source_scope AND previous.path = r.path
         WHERE r.source_scope = 'target' AND previous.rowid IS NULL",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(runs, FILES - 1);
    let exact: usize = db
        .query_row(
            "SELECT count(*) FROM code_repository_references r JOIN code_repository_references b
           ON b.source_scope='base' AND b.reference_id=r.reference_id AND b.path=r.path
          AND b.byte_start=r.byte_start AND b.byte_end=r.byte_end AND b.name=r.name
         WHERE r.source_scope='target' AND r.path <> 'src/0001.rs'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(exact, ROWS - 64);
}

#[test]
fn sparse_or_long_keys_switch_once_to_logical_pages() {
    for mutation in [
        "UPDATE code_repository_references SET rowid=1000000 WHERE rowid=4",
        "UPDATE code_repository_references SET reference_id=hex(zeroblob(4096)) WHERE rowid=1",
        "UPDATE code_repository_references SET rowid=-9223372036854775808 WHERE rowid=1",
    ] {
        let (mut db, identity, initial) = database(2500);
        db.execute_batch(mutation).unwrap();
        persist(&mut db, &initial);
        let cursor = step(&mut db, &identity).unwrap();
        assert_eq!(
            cursor.cursor_key,
            Some(serde_json::to_string(&Cursor::Keys).unwrap())
        );
        let mut next = step(&mut db, &identity).unwrap();
        assert!(next.cursor_key.is_some() && next.cursor_tiebreaker.is_none());
        while next.table_ordinal == initial.table_ordinal {
            next = step(&mut db, &identity).unwrap();
            assert!(next.completed_page_ordinal < 10);
        }
        assert_eq!(
            (next.scanned_total_rows, next.cloned_reference_count),
            (2500, 2436)
        );
    }
}

#[test]
fn displaced_or_missing_rows_cannot_advance_a_proven_page() {
    for corrupt_anchor in [true, false] {
        let (mut db, identity, initial) = database(3500);
        persist(&mut db, &initial);
        step(&mut db, &identity).unwrap();
        let saved = step(&mut db, &identity).unwrap();
        assert!(saved.scanned_table_rows > 0);
        if corrupt_anchor {
            db.execute(
                "UPDATE code_repository_references SET reference_id='replaced' WHERE rowid=?1",
                [saved.scanned_table_rows],
            )
            .unwrap();
        } else {
            db.execute(
                "DELETE FROM code_repository_references WHERE rowid=?1",
                [saved.scanned_table_rows + 1],
            )
            .unwrap();
        }
        assert!(matches!(
            step(&mut db, &identity),
            Err(StorageError::Invariant(_))
        ));
        assert_eq!(progress::load(&db, "target").unwrap().unwrap(), saved);
    }
}

#[test]
fn narrow_budgets_and_existing_logical_cursors_keep_their_plan() {
    let (mut db, identity, mut current) = database(2);
    let tx = db.transaction().unwrap();
    for (rows, bytes, facts) in [
        (
            MAX_SOURCE_ROWS_PER_PAGE,
            1024 * 1024,
            MAX_SOURCE_ROWS_PER_PAGE,
        ),
        (100_000, PROBE_BYTES, MAX_SOURCE_ROWS_PER_PAGE),
        (100_000, 1024 * 1024, 2),
    ] {
        current.page_row_limit = rows;
        current.page_byte_limit = bytes;
        current.base_source_fact_row_upper_bound = facts;
        let input = prepare(&tx, &current, &identity, 0).unwrap().unwrap();
        assert!(input.window.is_none());
        assert_eq!(input.progress, current);
    }
    current.base_source_fact_row_upper_bound = MAX_SOURCE_ROWS_PER_PAGE;
    current.cursor_key = Some("0000-0000".into());
    current.scanned_table_rows = 1;
    assert_eq!(
        prepare(&tx, &current, &identity, 0)
            .unwrap()
            .unwrap()
            .progress,
        current
    );
    current.cursor_tiebreaker = Some("unknown".into());
    assert!(prepare(&tx, &current, &identity, 0).is_err());
    current.phase = progress::PHASE_SEARCH.to_owned();
    current.table_ordinal = table_count();
    assert_eq!(
        prepare(&tx, &current, &identity, 0)
            .unwrap()
            .unwrap()
            .progress,
        current
    );
    current.cursor_tiebreaker = None;
    assert!(prepare(&tx, &current, &identity, 0).is_err());
}

fn search_database(calls: usize) -> (Connection, CloneIdentity, CloneProgress) {
    let (mut db, identity, mut current) = database(0);
    current.phase = progress::PHASE_SEARCH.to_owned();
    current.table_ordinal = table_count();
    current.base_manifest_reference_count = calls + 2;
    current.base_manifest_group_count = 2;
    db.execute_batch(
        "INSERT INTO code_repository_reference_search_groups VALUES
            ('base','b','first','type','src/0001.rs','','rust',1),
            ('base','a','second','type','a.rs','target','rust',1);
         INSERT INTO code_repository_search VALUES
            ('base','reference','b','src/0001.rs','rust','first type src/0001.rs'),
            ('base','symbol','z','a.rs','rust','symbol content'),
            ('base','import','i','b.rs','rust','import content'),
            ('base','chunk','dirty','src/0001.rs','rust','old content'),
            ('base','reference','a','a.rs','rust','second type target a.rs');",
    )
    .unwrap();
    db.execute(
        "WITH RECURSIVE ids(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM ids WHERE i < ?1)
         INSERT INTO code_repository_search
         SELECT 'base','call',printf('c%06d',?1-i),'a.rs','rust','call body' FROM ids",
        [calls],
    )
    .unwrap();
    db.execute_batch(
        "INSERT INTO code_repository_search VALUES ('base','chunk','a','a.rs','rust','chunk content');
         INSERT INTO code_repository_search_metadata
             SELECT source_scope,document_kind,record_id,path,rowid FROM code_repository_search;"
    ).unwrap();
    persist(&mut db, &current);
    (db, identity, current)
}

thread_local! {
    static STORED_ADMISSIONS: Cell<usize> = const { Cell::new(0) };
    static STORED_COPIES: Cell<usize> = const { Cell::new(0) };
}

#[test]
fn code_index_persistence_performance_suite_clone_streams_owned_fts_intervals() {
    let calls = PROBE_ROWS + 1;
    let (mut db, identity, _) = search_database(calls);
    let first = step(&mut db, &identity).unwrap();
    assert!(first.cursor_key.as_deref().unwrap().starts_with(MARKER));
    assert!(first.cursor_tiebreaker.is_none());
    // Just seven owners remain. A seek on document_kind alone would scan
    // more than 32K earlier calls before reaching this suffix.
    db.progress_handler(10_000, Some(|| true));
    let mut saved = step(&mut db, &identity).expect("the continuation must seek both key columns");
    db.progress_handler(0, None::<fn() -> bool>);
    assert_eq!((saved.scanned_total_rows, saved.copied_total_rows), (0, 0));
    STORED_ADMISSIONS.set(0);
    STORED_COPIES.set(0);
    db.trace(Some(|sql| {
        if sql.contains("FROM main.code_repository_search_content") {
            let sql = sql.trim_start();
            if sql.starts_with("SELECT metadata.rowid,") {
                STORED_ADMISSIONS.set(STORED_ADMISSIONS.get() + 1);
            } else if sql.starts_with("INSERT INTO code_repository_search (") {
                STORED_COPIES.set(STORED_COPIES.get() + 1);
            }
        }
    }));
    let mut pages = 0;
    while saved.phase == progress::PHASE_SEARCH {
        let previous = saved.scanned_total_rows;
        saved = step(&mut db, &identity).unwrap();
        pages += 1;
        assert!(saved.scanned_total_rows > previous);
        assert!(saved.completed_page_ordinal < 128);
        if previous == 0 {
            // The first reusable document is the symbol at rowid 2. It is
            // last in logical key order, after every deferred call.
            assert_eq!(saved.copied_table_rows, 1);
            assert_eq!(saved.scanned_reference_search_owner_count, 2);
        }
    }
    db.trace(None);
    assert_eq!(STORED_ADMISSIONS.get(), pages);
    assert_eq!(STORED_COPIES.get(), 2);
    assert_eq!(saved.scanned_total_rows, calls + 6);
    assert_eq!(saved.cloned_search_document_count, 2);
    assert_eq!(saved.copied_total_rows, 4);
    assert_eq!(saved.phase, progress::PHASE_CLONE_COMPLETE);
    let matches: usize = db
        .query_row(
            "SELECT count(*) FROM code_repository_search s
         JOIN code_repository_search_metadata m ON m.search_rowid=s.rowid
           AND m.source_scope=s.source_scope AND m.document_kind=s.document_kind
           AND m.path=s.path AND m.record_id=s.record_id
         WHERE s.source_scope='target' AND code_repository_search MATCH 'content'
           AND (s.content='symbol content' OR s.content='chunk content')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(matches, 2);
}

#[test]
fn dense_fts_page_charges_the_resume_cursor_to_the_last_byte() {
    fn first_page(limit: usize) -> Result<usize, StorageError> {
        let (mut db, mut identity, mut initial) = database(0);
        identity.resource_budget.max_bytes_per_batch = limit;
        initial.page_byte_limit = limit;
        initial.phase = progress::PHASE_SEARCH.into();
        initial.table_ordinal = table_count();
        // The first document fits in 1 MiB with its cursor. The second
        // forces a continuation even at that initial, more generous limit.
        let body = "索引".repeat(34_000);
        db.execute(
            "INSERT INTO code_repository_search VALUES
               ('base','chunk','a','a.rs','rust',?1),
               ('base','chunk','b','b.rs','rust',?2)",
            params![body, "全文".repeat(2048)],
        )
        .unwrap();
        db.execute_batch(
            "INSERT INTO code_repository_search_metadata
             SELECT source_scope,document_kind,record_id,path,rowid FROM code_repository_search;",
        )
        .unwrap();
        persist(&mut db, &initial);
        let proof = step(&mut db, &identity).unwrap();
        assert_eq!(proof.scanned_total_rows, 0);
        let page = step(&mut db, &identity).inspect_err(|_| {
            assert_eq!(progress::load(&db, "target").unwrap(), Some(proof));
            let owners: usize = db
                .query_row(
                    "SELECT (SELECT count(*) FROM code_repository_search WHERE source_scope='target')
                          + (SELECT count(*) FROM code_repository_search_metadata WHERE source_scope='target')",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(owners, 0);
        })?;
        assert_eq!((page.scanned_table_rows, page.copied_table_rows), (1, 1));
        let source_bytes = ["base", "chunk", "a", "a.rs", "rust", &body]
            .iter()
            .map(|field| field.len())
            .sum::<usize>();
        let bytes = source_bytes
            + 2 * ("target".len() + super::super::admission::ROW_STORAGE_OVERHEAD_BYTES);
        assert_eq!(page.copied_total_bytes, bytes * 2);
        Ok(page_control_bytes(&page, &identity)? + bytes * 5)
    }

    let exact = first_page(1024 * 1024).unwrap();
    assert_eq!(first_page(exact).unwrap(), exact);
    assert!(matches!(
        first_page(exact - 1),
        Err(StorageError::CapacityExceeded(_))
    ));
}

#[test]
fn sparse_search_resumes_in_key_order_and_rechecks_the_previous_fts_owner() {
    let calls = 2_000;
    let (mut db, identity, _) = search_database(calls);
    // Leave an interior gap while preserving the exact metadata owner.
    db.execute_batch(
        "UPDATE code_repository_search SET rowid=1000000 WHERE rowid=6;
         UPDATE code_repository_search_metadata SET search_rowid=1000000 WHERE search_rowid=6;",
    )
    .unwrap();
    let probe = step(&mut db, &identity).unwrap();
    assert_eq!(probe.scanned_total_rows, 0);
    assert_eq!(probe.cursor_key.as_deref(), Some("rowid-v1:\"Keys\""));
    assert!(probe.cursor_tiebreaker.is_none());

    // The first logical page contains only deferred calls. Even these
    // must have an exact owner when a later attempt resumes the page.
    let page = step(&mut db, &identity).unwrap();
    assert_eq!(page.cursor_key.as_deref(), Some("call"));
    assert!(page.scanned_table_rows > 0 && page.scanned_table_rows < calls);
    assert_eq!(page.copied_total_rows, 0);
    let record = page.cursor_tiebreaker.as_deref().unwrap();
    let last: i64 = db
        .query_row(
            "SELECT search_rowid FROM code_repository_search_metadata
             WHERE source_scope='base' AND document_kind='call' AND record_id=?1",
            [record],
            |row| row.get(0),
        )
        .unwrap();
    db.execute(
        "UPDATE code_repository_search SET path='wrong.rs' WHERE rowid=?1",
        [last],
    )
    .unwrap();
    assert!(matches!(
        step(&mut db, &identity),
        Err(StorageError::Invariant(_))
    ));
    assert_eq!(progress::load(&db, "target").unwrap().unwrap(), page);
    db.execute(
        "UPDATE code_repository_search SET path='a.rs' WHERE rowid=?1",
        [last],
    )
    .unwrap();
    let mut next = page;
    while next.phase == progress::PHASE_SEARCH {
        let previous = next.scanned_total_rows;
        next = step(&mut db, &identity).unwrap();
        assert!(next.scanned_total_rows > previous);
    }
    assert_eq!(next.scanned_total_rows, calls + 6);
    assert_eq!(next.scanned_reference_search_owner_count, 2);
    assert_eq!(next.cloned_search_document_count, 2);
    assert_eq!(next.phase, progress::PHASE_CLONE_COMPLETE);
}

#[test]
fn missing_or_invalid_deferred_owners_roll_back_the_whole_admitted_interval() {
    for mutation in [
        "DELETE FROM code_repository_search WHERE rowid=6",
        "UPDATE code_repository_search SET path='other' WHERE rowid=6",
        "UPDATE code_repository_search SET content='wrong' WHERE rowid=1",
        "DELETE FROM code_repository_reference_search_groups WHERE group_id='a'",
        "UPDATE code_repository_search_metadata SET source_scope='another' WHERE search_rowid=3",
    ] {
        let (mut db, identity, _) = search_database(3);
        let saved = step(&mut db, &identity).unwrap();
        db.execute_batch(mutation).unwrap();
        assert!(
            matches!(step(&mut db, &identity), Err(StorageError::Invariant(_))),
            "{mutation}"
        );
        assert_eq!(progress::load(&db, "target").unwrap().unwrap(), saved);
        let inserted: usize = db
            .query_row(
                "SELECT count(*) FROM code_repository_search WHERE source_scope='target'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(inserted, 0);
    }
}

#[test]
fn changing_a_probe_anchor_or_checkpoint_rejects_a_resumed_step() {
    let (mut db, identity, initial) = database(PROBE_ROWS + 3);
    persist(&mut db, &initial);
    let first = step(&mut db, &identity).unwrap();
    let Cursor::Probe { after, .. } =
        serde_json::from_str(first.cursor_key.as_deref().unwrap()).unwrap()
    else {
        panic!("expected a probe continuation")
    };
    db.execute(
        "UPDATE code_repository_references SET reference_id=?1 WHERE rowid=?2",
        params!["replacement", after],
    )
    .unwrap();
    assert!(matches!(
        step(&mut db, &identity),
        Err(StorageError::Invariant(_))
    ));
    assert_eq!(progress::load(&db, "target").unwrap(), Some(first));

    let (mut db, identity, initial) = database(4);
    persist(&mut db, &initial);
    db.execute(
        "UPDATE code_repository_index_checkpoints SET state='changed'",
        [],
    )
    .unwrap();
    assert!(matches!(
        step(&mut db, &identity),
        Err(StorageError::Invariant(_))
    ));
    assert_eq!(progress::load(&db, "target").unwrap(), Some(initial));
}

#[test]
fn rowid_continuations_fit_the_measured_row_and_do_not_overflow() {
    let (mut db, identity, mut initial) = database(2);
    db.execute_batch("UPDATE code_repository_references SET rowid=rowid+9223372036854775805;")
        .unwrap();
    let tx = db.transaction().unwrap();
    let source = Source {
        table: FACT_TABLES[0],
        key: "reference_id",
    };
    let cursor = source.probe(&tx, &initial.base_scope, None).unwrap();
    store(source, &mut initial, cursor).unwrap();
    let window = prepare(&tx, &initial, &identity, 0)
        .unwrap()
        .unwrap()
        .window
        .unwrap();
    assert_eq!(window.end(100), i64::MAX);
    let size = window.cursor_bytes(&tx, &initial, i64::MAX - 1).unwrap();
    window
        .finish(&tx, &mut initial, 1, Some(i64::MAX - 1), true)
        .unwrap();
    assert_eq!(
        size,
        initial.cursor_key.as_ref().unwrap().len() + MARKER.len()
    );
    assert!(size <= super::super::admission::ROW_STORAGE_OVERHEAD_BYTES);
    initial.scanned_table_rows = 1;
    let tail = prepare(&tx, &initial, &identity, 0)
        .unwrap()
        .unwrap()
        .window
        .unwrap();
    tail.finish(&tx, &mut initial, 1, Some(i64::MAX), false)
        .unwrap();
    assert!(
        tail.finish(&tx, &mut initial, 1, Some(i64::MAX), true)
            .is_err()
    );
    assert!(tail.finish(&tx, &mut initial, 0, None, false).is_err());
    initial.scanned_table_rows = 2;
    assert!(prepare(&tx, &initial, &identity, 0).is_err());
}

#[test]
fn code_index_persistence_performance_suite_clone_clusters_scrambled_dense_pages() {
    const FILES: usize = 520;
    let (mut db, identity, initial) = database(FILES * 64);
    // Keep rowids consecutive but cycle across more paths than the caller
    // cache holds. Within a file, later references appear first.
    db.execute(
        "UPDATE code_repository_references
         SET rowid = 100000 + (63 - (rowid - 1) % 64) * ?1 + (rowid - 1) / 64",
        [FILES],
    )
    .unwrap();
    persist(&mut db, &initial);
    let mut pages = 0;
    let mut current = initial.clone();
    while current.table_ordinal == initial.table_ordinal {
        let before = current.scanned_total_rows;
        current = step(&mut db, &identity).unwrap();
        if current.scanned_total_rows > before {
            pages += 1;
        }
        assert!(current.completed_page_ordinal < 64);
    }
    assert!(pages > 1);
    assert_eq!(current.scanned_total_rows, FILES * 64);
    assert_eq!(current.cloned_reference_count, (FILES - 1) * 64);
    let resets: usize = db
        .query_row(
            "SELECT count(*) FROM code_repository_references r
         JOIN code_repository_references previous ON previous.rowid=r.rowid-1
          AND previous.source_scope=r.source_scope
         WHERE r.source_scope='target' AND (r.path,r.byte_start,r.reference_id)
             < (previous.path,previous.byte_start,previous.reference_id)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        resets,
        pages - 1,
        "only a new admitted page may restart the file order"
    );
}

#[test]
fn code_index_persistence_performance_suite_clone_keeps_large_bodies_in_storage_order() {
    const ROWS: usize = 160;
    let body = "索引".repeat(768);
    for (table, key, payload, insert) in [
        (
            "code_repository_feature_flags",
            "usage_id",
            "excerpt",
            "INSERT INTO code_repository_feature_flags (
                repository_id, source_scope, feature_flag_id, usage_id, file_id, path, language_id,
                name, source_kind, source_key, edge_kind, confidence_basis_points, confidence_tier,
                byte_start, byte_end, line_start, line_end, excerpt, metadata_json
             ) SELECT 'repo','base','feature',printf('%05d',?1-i),'file',printf('src/%04d.rs',i),
                'rust','flag','config','feature','reads',9000,'exact',i,i+1,1,1,?2,
                '{\"bindings\":[\"flag\"]}' FROM seq",
        ),
        (
            "code_repository_chunks",
            "chunk_id",
            "content",
            "INSERT INTO code_repository_chunks (
                repository_id,source_scope,chunk_id,file_id,path,language_id,content,
                byte_start,byte_end,line_start,line_end
             ) SELECT 'repo','base',printf('%05d',?1-i),'file',printf('src/%04d.rs',i),
                'rust',?2,i,i+1,1,1 FROM seq",
        ),
    ] {
        for dense in [true, false] {
            let (mut db, identity, mut initial) = database(0);
            initial.table_ordinal = all_clone_tables()
                .position(|fact| fact.table == table)
                .unwrap();
            db.execute(
                &format!("WITH RECURSIVE seq(i) AS (VALUES(0) UNION ALL SELECT i+1 FROM seq WHERE i+1<?1) {insert}"),
                params![ROWS, body],
            ).unwrap();
            if !dense {
                // Move just one unmodified row. Key order is the reverse of storage order.
                db.execute(&format!("UPDATE {table} SET rowid=10000 WHERE rowid=3"), [])
                    .unwrap();
            }
            persist(&mut db, &initial);
            let proof = step(&mut db, &identity).unwrap();
            assert_eq!(proof.scanned_total_rows, 0);
            let mut page = step(&mut db, &identity).unwrap();
            assert!(page.scanned_table_rows > 0 && page.scanned_table_rows < ROWS);
            assert_eq!(page.cursor_tiebreaker.as_deref(), dense.then_some(MARKER));
            let first: String = db.query_row(
                &format!("SELECT {key} FROM {table} WHERE source_scope='target' ORDER BY rowid LIMIT 1"),
                [], |r| r.get(0),
            ).unwrap();
            assert_eq!(first, if dense { "00160" } else { "00001" });
            while page.table_ordinal == initial.table_ordinal {
                let previous = page.scanned_total_rows;
                page = step(&mut db, &identity).unwrap();
                assert!(page.scanned_total_rows > previous);
            }
            assert_eq!(
                (page.scanned_total_rows, page.copied_total_rows),
                (ROWS, ROWS - 1)
            );
            let exact: usize = db
                .query_row(
                    &format!(
                        "SELECT count(*) FROM {table} target JOIN {table} base
                 ON base.source_scope='base' AND base.{key}=target.{key}
                  AND base.path=target.path AND target.{payload}=base.{payload}
                 WHERE target.source_scope='target' AND target.path<>'src/0001.rs'"
                    ),
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(exact, ROWS - 1);
            if table == "code_repository_chunks" {
                assert_eq!(page.cloned_chunk_count, ROWS - 1);
            } else {
                let bindings: usize = db
                    .query_row(
                        "SELECT count(*) FROM code_repository_config_bindings
                     WHERE source_scope='target' AND binding='flag'",
                        [],
                        |r| r.get(0),
                    )
                    .unwrap();
                assert_eq!(bindings, ROWS - 1);
            }
        }
    }
}

#[test]
fn symbols_keep_their_logical_order_for_enclosing_declaration_ties() {
    let (mut db, identity, mut current) = database(0);
    current.table_ordinal = all_clone_tables()
        .position(|table| table.table == "code_repository_symbols")
        .unwrap();
    db.execute_batch(
        "INSERT INTO code_repository_symbols (
           repository_id,source_scope,symbol_snapshot_id,canonical_symbol_id,file_id,
           path,language_id,name,qualified_name,kind,signature,byte_start,byte_end,line_start,line_end
         ) VALUES
           ('repo','base','z','cz','f','a.rs','rust','owner','owner','function','fn owner()',0,10,1,2),
           ('repo','base','a','ca','f','a.rs','rust','owner','owner','function','fn owner()',0,10,1,2);"
    ).unwrap();
    persist(&mut db, &current);
    let next = step(&mut db, &identity).unwrap();
    assert_eq!(next.cloned_symbol_count, 2);
    let selected: String = db
        .query_row(
            "SELECT symbol_snapshot_id FROM code_repository_symbols
         WHERE source_scope='target' AND path='a.rs' AND byte_start<=3 AND byte_end>3
         ORDER BY byte_start DESC,byte_end,name DESC,rowid DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(selected, "z");
}
