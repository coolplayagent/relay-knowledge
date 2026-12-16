use rusqlite::{Connection, params};

use super::{
    super::{page_budget::PageBudget, progress, tests::sample_identity},
    SearchPage,
};
use crate::{domain::CodeIndexResourceBudget, storage::StorageError};

fn load_page(
    transaction: &rusqlite::Transaction<'_>,
    current: &progress::CloneProgress,
    rows: usize,
    bytes: usize,
) -> Result<SearchPage, StorageError> {
    let mut bounded = current.clone();
    bounded.page_row_limit = rows * 4 + super::super::PAGE_FIXED_MUTATION_ROWS;
    bounded.page_byte_limit = bytes;
    let identity = sample_identity(
        &bounded.source_scope,
        &bounded.repository_id,
        CodeIndexResourceBudget::default(),
    );
    let budget = PageBudget::new(&bounded, &identity, 4, 5)?;
    super::load_page(transaction, &bounded, budget, None)
}

#[test]
fn oversized_search_owner_is_rejected_before_canonical_payload_fetch() {
    let mut connection = search_database();
    insert_owner(
        &connection,
        "base",
        "reference",
        "missing-group",
        "src/lib.rs",
        &"x".repeat(128 * 1024),
    );
    let current = progress("base", "target");
    let transaction = connection.transaction().expect("transaction should begin");

    let error = match load_page(&transaction, &current, 1, 4096) {
        Err(error) => error,
        Ok(_) => panic!("oversized owner should fail before grouped canonical validation"),
    };

    assert!(matches!(error, StorageError::CapacityExceeded(_)));
}

#[test]
fn admitted_search_range_bulk_copies_exact_metadata_owners_and_skips_affected_paths() {
    let mut connection = search_database();
    for (record_id, path) in [("a", "a.rs"), ("b", "b.rs"), ("c", "c.rs")] {
        insert_owner(&connection, "base", "chunk", record_id, path, record_id);
    }
    connection
        .execute(
            "INSERT INTO code_repository_incremental_clone_affected_paths VALUES ('target', 'b.rs')",
            [],
        )
        .expect("affected path should insert");
    let current = progress("base", "target");
    let transaction = connection.transaction().expect("transaction should begin");
    let page = load_page(&transaction, &current, 3, 1_000_000).expect("bounded range should load");
    let last = page.last.as_ref().expect("range should have a cursor");

    let copied = super::super::search_bulk::copy(
        &transaction,
        &current,
        super::super::search_bulk::AdmittedRange {
            documents: page.documents,
            end: super::super::search_bulk::Range::Keys(&last.document_kind, &last.record_id),
            row_count: page.row_count,
            excluded_count: page.excluded_count,
        },
    )
    .expect("range should bulk copy");
    transaction.commit().expect("range should commit");

    let (search_rows, metadata_rows, affected_rows): (usize, usize, usize) = connection
        .query_row(
            "SELECT
                 (SELECT count(*) FROM code_repository_search WHERE source_scope = 'target'),
                 (SELECT count(*) FROM code_repository_search_metadata WHERE source_scope = 'target'),
                 (SELECT count(*) FROM code_repository_search_metadata
                  WHERE source_scope = 'target' AND path = 'b.rs')",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("copied owners should inspect");
    assert_eq!(
        (copied, search_rows, metadata_rows, affected_rows),
        (2, 2, 2, 0)
    );
}

#[test]
fn maximum_search_rowid_rejects_bulk_clone_before_any_target_owner_is_added() {
    let mut connection = search_database();
    insert_owner(&connection, "base", "chunk", "a", "a.rs", "content");
    connection
        .execute(
            "INSERT INTO code_repository_search (
                 rowid, source_scope, document_kind, record_id, path, language_id, content
             ) VALUES (?1, 'sentinel', 'chunk', 'max', 'max.rs', 'rust', 'sentinel')",
            [i64::MAX],
        )
        .expect("maximum rowid sentinel should insert");
    let current = progress("base", "target");
    let transaction = connection.transaction().expect("transaction should begin");
    let page = load_page(&transaction, &current, 1, 1_000_000).expect("base range should admit");
    let last = page.last.as_ref().expect("range should have a cursor");

    let error = super::super::search_bulk::copy(
        &transaction,
        &current,
        super::super::search_bulk::AdmittedRange {
            documents: page.documents,
            end: super::super::search_bulk::Range::Keys(&last.document_kind, &last.record_id),
            row_count: page.row_count,
            excluded_count: page.excluded_count,
        },
    )
    .expect_err("maximum rowid must reject automatic range allocation");
    transaction
        .rollback()
        .expect("failed range should roll back");

    let target_count = connection
        .query_row(
            "SELECT count(*) FROM code_repository_search WHERE source_scope = 'target'",
            [],
            |row| row.get::<_, usize>(0),
        )
        .expect("target rows should inspect");
    assert!(matches!(error, StorageError::Invariant(message) if message.contains("maximum")));
    assert_eq!(target_count, 0);
}

fn search_database() -> Connection {
    let connection = Connection::open_in_memory().expect("database should open");
    connection
        .execute_batch(
            "CREATE TABLE code_repository_search (
                 source_scope TEXT NOT NULL, document_kind TEXT NOT NULL,
                 record_id TEXT NOT NULL, path TEXT NOT NULL,
                 language_id TEXT NOT NULL, content TEXT NOT NULL
             );
             CREATE TABLE code_repository_search_metadata (
                 source_scope TEXT NOT NULL, document_kind TEXT NOT NULL,
                 record_id TEXT NOT NULL, path TEXT NOT NULL, search_rowid INTEGER NOT NULL,
                 UNIQUE (source_scope, document_kind, record_id)
             );
             CREATE TABLE code_repository_reference_search_groups (
                 source_scope TEXT NOT NULL, group_id TEXT NOT NULL, name TEXT NOT NULL,
                 kind TEXT NOT NULL, path TEXT NOT NULL, target_hint TEXT NOT NULL,
                 language_id TEXT NOT NULL, occurrence_count INTEGER NOT NULL,
                 PRIMARY KEY (source_scope, group_id)
             );
             CREATE TABLE code_repository_incremental_clone_affected_paths (
                 source_scope TEXT NOT NULL, path TEXT NOT NULL,
                 PRIMARY KEY (source_scope, path)
             );",
        )
        .expect("search schema should initialize");
    connection
}

fn insert_owner(
    connection: &Connection,
    scope: &str,
    kind: &str,
    record_id: &str,
    path: &str,
    content: &str,
) {
    connection
        .execute(
            "INSERT INTO code_repository_search
                 (source_scope, document_kind, record_id, path, language_id, content)
             VALUES (?1, ?2, ?3, ?4, 'rust', ?5)",
            params![scope, kind, record_id, path, content],
        )
        .expect("search row should insert");
    connection
        .execute(
            "INSERT INTO code_repository_search_metadata VALUES (?1, ?2, ?3, ?4, ?5)",
            params![scope, kind, record_id, path, connection.last_insert_rowid()],
        )
        .expect("metadata row should insert");
}

fn progress(base_scope: &str, source_scope: &str) -> progress::CloneProgress {
    progress::CloneProgress {
        source_scope: source_scope.to_owned(),
        repository_id: "repo".to_owned(),
        base_scope: base_scope.to_owned(),
        task_id: "task".to_owned(),
        delta_digest: "digest".to_owned(),
        phase: progress::PHASE_SEARCH.to_owned(),
        table_ordinal: super::super::table_count(),
        completed_page_ordinal: 1,
        cursor_key: None,
        cursor_tiebreaker: None,
        completed_table_ordinal: Some(super::super::table_count() - 1),
        expected_table_rows: Some(0),
        scanned_table_rows: 0,
        copied_table_rows: 0,
        scanned_total_rows: 0,
        copied_total_rows: 0,
        copied_total_bytes: 0,
        cloned_file_count: 0,
        cloned_symbol_count: 0,
        cloned_reference_count: 0,
        cloned_chunk_count: 0,
        cloned_diagnostic_count: 0,
        cloned_reference_group_count: 0,
        cloned_search_document_count: 0,
        base_manifest_reference_count: 0,
        base_manifest_group_count: 0,
        scanned_reference_occurrence_count: 0,
        scanned_reference_row_count: 0,
        scanned_reference_group_count: 0,
        scanned_reference_search_owner_count: 0,
        base_source_fact_row_upper_bound: 1,
        page_row_limit: 16,
        page_byte_limit: 1_000_000,
    }
}

#[test]
fn code_index_persistence_performance_suite_clone_checks_every_owner_and_defers_edge_documents() {
    let mut connection = search_database();
    for (kind, record_id, path) in [
        ("call", "a", "keep.rs"),
        ("call", "b", "dirty.rs"),
        ("chunk", "c", "keep.rs"),
        ("import", "d", "keep.rs"),
        ("symbol", "e", "dirty.rs"),
        ("symbol", "f", "keep.rs"),
    ] {
        insert_owner(&connection, "base", kind, record_id, path, record_id);
    }
    connection.execute(
        "INSERT INTO code_repository_incremental_clone_affected_paths VALUES ('target','dirty.rs')", [],
    ).unwrap();
    let mut current = progress("base", "target");
    let tx = connection.transaction().unwrap();
    for (expected, first, last_kind) in [(0, "a", "call"), (1, "c", "import"), (1, "e", "symbol")] {
        let page = load_page(&tx, &current, 2, 100_000).unwrap();
        assert_eq!(page.row_count, 2);
        assert!(page.bytes > 0);
        let last = page.last.unwrap();
        assert_eq!(last.document_kind, last_kind);
        assert!(last.record_id.as_str() > first);
        let copied = super::super::search_bulk::copy(
            &tx,
            &current,
            super::super::search_bulk::AdmittedRange {
                documents: page.documents,
                end: super::super::search_bulk::Range::Keys(&last.document_kind, &last.record_id),
                row_count: page.row_count,
                excluded_count: page.excluded_count,
            },
        )
        .unwrap();
        assert_eq!(copied, expected);
        current.cursor_key = Some(last.document_kind);
        current.cursor_tiebreaker = Some(last.record_id);
    }
    assert_eq!(load_page(&tx, &current, 2, 100_000).unwrap().row_count, 0);
    let mut docs = tx.prepare(
        "SELECT record_id FROM code_repository_search_metadata WHERE source_scope='target' ORDER BY record_id"
    ).unwrap();
    let ids = docs
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<Vec<String>>>()
        .unwrap();
    assert_eq!(ids, ["c", "f"]);
    tx.execute(
        "UPDATE code_repository_search SET path='broken' WHERE record_id='a'",
        [],
    )
    .unwrap();
    assert!(
        matches!(load_page(&tx, &progress("base","target"), 2, 100_000),
        Err(StorageError::Invariant(message)) if message.contains("exact FTS owner"))
    );
}

#[test]
fn admitted_references_validate_logical_keys_across_mixed_pages_and_affected_paths() {
    let mut connection = search_database();
    connection.execute_batch(
        "INSERT INTO code_repository_incremental_clone_affected_paths VALUES ('target','dirty.rs');
         INSERT INTO code_repository_reference_search_groups VALUES
             ('base','a','first','type','a.rs','','rust',1),
             ('base','b','second','type','b.rs','hint','rust',2),
             ('base','c','last','type','dirty.rs','','rust',1);"
    ).unwrap();
    for (kind, id, path, content) in [
        ("reference", "c", "dirty.rs", "invalid"),
        ("reference", "b", "b.rs", "second type hint b.rs"),
        ("symbol", "z", "b.rs", "later"),
        ("reference", "a", "a.rs", "first type a.rs"),
        ("import", "i", "a.rs", "earlier"),
    ] {
        insert_owner(&connection, "base", kind, id, path, content);
    }
    insert_owner(&connection, "other", "reference", "ab", "a.rs", "invalid");
    let tx = connection.transaction().unwrap();
    let mut current = progress("base", "target");
    let page = load_page(&tx, &current, 3, 100_000).unwrap();
    assert_eq!(
        (
            page.row_count,
            page.excluded_count,
            page.reference_owner_count
        ),
        (3, 3, 2)
    );
    assert!(page.has_more);
    let last = page.last.unwrap();
    assert_eq!(last.record_id, "b");
    current.cursor_key = Some(last.document_kind);
    current.cursor_tiebreaker = Some(last.record_id);
    assert!(matches!(load_page(&tx, &current, 3, 100_000),
        Err(StorageError::Invariant(message)) if message.contains("noncanonical")));
    tx.execute(
        "UPDATE code_repository_search SET content='last type dirty.rs' WHERE record_id='c'",
        [],
    )
    .unwrap();
    let end = load_page(&tx, &current, 3, 100_000).unwrap();
    assert_eq!(
        (end.row_count, end.excluded_count, end.reference_owner_count),
        (2, 1, 1)
    );
    assert!(!end.has_more);
    tx.execute(
        "DELETE FROM code_repository_reference_search_groups WHERE group_id='b'",
        [],
    )
    .unwrap();
    assert!(
        matches!(load_page(&tx, &progress("base", "target"), 5, 100_000),
        Err(StorageError::Invariant(message)) if message.contains("noncanonical"))
    );
}

#[test]
fn code_index_persistence_performance_suite_clone_canonical_check_seeks_only_admitted_groups() {
    let connection = search_database();
    connection
        .execute_batch(
            "WITH RECURSIVE keys(n) AS (
             VALUES(1024) UNION ALL SELECT n-1 FROM keys WHERE n > 1
         )
         INSERT INTO code_repository_search
         SELECT 'base', 'reference', printf('%04d', n), 'a.rs', 'rust', 'name type a.rs'
         FROM keys;
         INSERT INTO code_repository_search_metadata
         SELECT source_scope, document_kind, record_id, path, rowid FROM code_repository_search;
         INSERT INTO code_repository_reference_search_groups
         SELECT source_scope, record_id, 'name', 'type', path, '', language_id, 1
         FROM code_repository_search;",
        )
        .unwrap();
    let mut statement = connection
        .prepare(&super::canonical_reference_sql(
            super::SearchRows::Virtual,
            false,
        ))
        .unwrap();
    let count = statement
        .query_row(params!["base", 514, 513], |row| row.get::<_, usize>(0))
        .unwrap();
    assert_eq!(count, 2);
    assert_eq!(
        statement.get_status(rusqlite::StatementStatus::FullscanStep),
        0
    );
    assert_eq!(statement.get_status(rusqlite::StatementStatus::Sort), 0);
    assert!(statement.get_status(rusqlite::StatementStatus::VmStep) < 500);
}

#[test]
fn staged_legacy_groups_keep_their_fts_owners_on_first_and_continuation_pages() {
    let mut connection = search_database();
    insert_owner(&connection, "base", "chunk", "x", "a.rs", "text");
    insert_owner(&connection, "base", "symbol", "y", "a.rs", "name");
    for id in ["a", "b", "c", "d"] {
        let path = format!("{id}.rs");
        insert_owner(
            &connection,
            "base",
            "reference",
            id,
            &path,
            &format!("name type {path}"),
        );
        connection
            .execute(
                "INSERT INTO code_repository_reference_search_groups VALUES
             ('base',?1,'name','type',?2,'','rust',1)",
                params![id, path],
            )
            .unwrap();
    }
    connection
        .execute_batch(
            "INSERT INTO code_repository_incremental_clone_affected_paths VALUES
           ('old','b.rs'), ('new','b.rs');
         INSERT INTO code_repository_reference_search_groups
         SELECT 'old',group_id,name,kind,path,target_hint,language_id,occurrence_count
         FROM code_repository_reference_search_groups WHERE path <> 'b.rs';",
        )
        .unwrap();
    let tx = connection.transaction().unwrap();
    for (target, count, expected) in [("new", 0, [1, 1]), ("old", 3, [2, 3])] {
        let mut current = progress("base", target);
        current.cloned_reference_group_count = count;
        for expected_page in expected {
            let page = load_page(&tx, &current, 3, 100_000).unwrap();
            assert_eq!(page.reference_owner_count, 2);
            let last = page.last.unwrap();
            let copied = super::super::search_bulk::copy(
                &tx,
                &current,
                super::super::search_bulk::AdmittedRange {
                    documents: page.documents,
                    end: super::super::search_bulk::Range::Keys(
                        &last.document_kind,
                        &last.record_id,
                    ),
                    row_count: page.row_count,
                    excluded_count: page.excluded_count,
                },
            )
            .unwrap();
            assert_eq!(copied, expected_page);
            current.cursor_key = Some(last.document_kind);
            current.cursor_tiebreaker = Some(last.record_id);
        }
        let exact = tx
            .query_row(
                "SELECT count(*) FROM code_repository_reference_search_groups g
             JOIN code_repository_search_metadata m ON g.source_scope=m.source_scope
              AND g.group_id=m.record_id AND m.document_kind='reference' AND m.path=g.path
             WHERE g.source_scope=?1",
                [target],
                |row| row.get::<_, usize>(0),
            )
            .unwrap();
        assert_eq!(exact, count);
    }
}
