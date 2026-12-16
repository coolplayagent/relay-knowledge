//! Regression coverage for the SQL call projection, including its owner fence.

use std::cell::Cell;

use rusqlite::{Connection, limits::Limit, params};

use super::{super::call_targets, rebuild, search_documents};
use crate::{
    domain::CodeIndexResourceBudget,
    identity::stable_hash64,
    storage::sqlite::code::{schema, search::search_document_content},
};

fn call_database(rows: usize) -> Connection {
    let db = Connection::open_in_memory().unwrap();
    schema::initialize_code_schema(&db).unwrap();
    schema::ensure_code_query_indexes(&db).unwrap();
    db.execute_batch(
        "INSERT INTO code_repositories (
             repository_id, alias, root_path, path_filters_json, language_filters_json,
             state, indexed_file_count, symbol_count, reference_count, chunk_count, stale
         ) VALUES ('repo', 'fixture', '/fixture', '[]', '[]', 'indexing', 0, 0, 0, 0, 1);
         INSERT INTO code_repository_files (
             repository_id, source_scope, file_id, path, language_id, blob_hash,
             byte_len, line_count, parse_status
         ) VALUES ('repo', 'scope', 'f', 'src/a.rs', 'rust', 'blob', 40000, 20, 'parsed'),
                  ('repo', 'other', 'f', 'src/a.rs', 'other', 'blob', 40000, 20, 'parsed');
         INSERT INTO code_repository_symbols (
             repository_id, source_scope, symbol_snapshot_id, canonical_symbol_id,
             file_id, path, language_id, name, qualified_name, kind, signature,
             byte_start, byte_end, line_start, line_end
         ) VALUES ('repo','scope','a','ca','f','src/a.rs','rust','owner','owner',
                   'function','fn owner(π: u16)',0,30000,1,15),
                  ('repo','scope','b','cb','f','src/a.rs','rust','render','render',
                   'function','  fn render()  ',31000,32000,16,17),
                  ('repo','other','a','ca','f','src/a.rs','rust','unrelated','unrelated',
                   'function','another scope',0,30000,1,15);",
    )
    .unwrap();
    db.execute(
        "WITH RECURSIVE seq(i) AS (
             VALUES (1) UNION ALL SELECT i + 1 FROM seq WHERE i < ?1
         )
         INSERT INTO code_repository_references (
             repository_id, source_scope, reference_id, file_id, path, name,
             kind, target_symbol_snapshot_id, target_hint, resolution_state,
             confidence_basis_points, confidence_tier, byte_start, byte_end, line_start, line_end
         ) SELECT 'repo','scope','ref-' || i,'f','src/a.rs','render','call',
                  'b',?2,'resolved',10000,'exact',i,i+1,5,5 FROM seq",
        params![rows, "\u{2003}\t"],
    )
    .unwrap();
    db
}

fn original_call_id(reference: &str) -> String {
    let mut bytes = Vec::new();
    for field in ["repo", "scope", reference, "src/a.rs", "render", "5"] {
        bytes.extend_from_slice(&(field.len() as u64).to_le_bytes());
        bytes.extend_from_slice(field.as_bytes());
    }
    format!("call:{:016x}", stable_hash64(&bytes))
}

thread_local! {
    static PROJECTION_INSERTS: Cell<usize> = const { Cell::new(0) };
    static STORED_OWNER_INSERTS: Cell<usize> = const { Cell::new(0) };
}

#[test]
fn code_index_persistence_performance_suite_call_projection_streams_pages_with_exact_owners() {
    let mut db = call_database(2051);
    db.set_limit(Limit::SQLITE_LIMIT_VARIABLE_NUMBER, 17);
    PROJECTION_INSERTS.set(0);
    STORED_OWNER_INSERTS.set(0);
    db.trace(Some(|sql| {
        if sql
            .trim_start()
            .starts_with("INSERT INTO code_repository_search (")
            && sql.contains("FROM code_repository_calls")
        {
            PROJECTION_INSERTS.set(PROJECTION_INSERTS.get() + 1);
        }
        if sql
            .trim_start()
            .starts_with("INSERT INTO code_repository_search_metadata (")
            && sql.contains("FROM main.code_repository_search_content")
        {
            STORED_OWNER_INSERTS.set(STORED_OWNER_INSERTS.get() + 1);
        }
    }));
    let tx = db.transaction().unwrap();
    rebuild(
        &tx,
        "scope",
        "repo",
        CodeIndexResourceBudget {
            max_rows_per_batch: 1024,
            ..Default::default()
        },
    )
    .unwrap();
    tx.commit().unwrap();
    db.trace(None);
    // Each page reserves both the FTS row and its metadata row. The SQL
    // parameter limit must not reduce the projection to two documents.
    assert_eq!(PROJECTION_INSERTS.get(), 5);
    assert_eq!(STORED_OWNER_INSERTS.get(), 5);
    let expected = search_document_content(
        "call",
        [
            "owner",
            "render",
            "\u{2003}\t",
            "fn owner(π: u16)",
            "  fn render()  ",
            "src/a.rs",
        ],
    );
    let count = db
        .query_row(
            "SELECT count(*) FROM code_repository_calls c
         JOIN code_repository_search_metadata m ON m.record_id = c.call_id
            AND m.source_scope = c.source_scope AND m.document_kind = 'call' AND m.path = c.path
         JOIN code_repository_search s ON s.rowid = m.search_rowid AND s.record_id = c.call_id
            AND s.source_scope = c.source_scope AND s.document_kind = m.document_kind
            AND s.path = c.path
         WHERE c.source_scope = 'scope' AND s.content = ?1 AND s.language_id = 'rust'
           AND c.caller_symbol_snapshot_id = 'a' AND c.callee_symbol_snapshot_id = 'b'",
            [expected],
            |row| row.get::<_, usize>(0),
        )
        .unwrap();
    assert_eq!(count, 2051);
    for byte in [1, 512, 513, 2051] {
        let id: String = db
            .query_row(
                "SELECT call_id FROM code_repository_calls WHERE byte_start = ?1",
                [byte],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(id, original_call_id(&format!("ref-{byte}")));
    }
}

#[test]
fn call_targets_skip_only_protected_hints_and_resolve_every_eligible_page() {
    let mut db = call_database(2051);
    db.execute_batch(
        "UPDATE code_repository_references SET target_hint = NULL, target_symbol_snapshot_id = NULL
         WHERE byte_start IN (1, 1024, 2049, 2051);
         UPDATE code_repository_references SET confidence_tier = 'extracted' WHERE byte_start = 2;
         UPDATE code_repository_references SET kind = 'other' WHERE byte_start = 2049;
         CREATE TRIGGER protect_resolved BEFORE UPDATE ON code_repository_references
         WHEN OLD.target_hint IS NOT NULL OR OLD.kind != 'call'
         BEGIN SELECT RAISE(ABORT, 'unexpected resolution'); END;",
    )
    .unwrap();
    let tx = db.transaction().unwrap();
    call_targets::resolve_references(&tx, "scope", usize::MAX).unwrap();
    let updated: usize = tx.query_row(
        "SELECT count(*) FROM code_repository_references WHERE
         target_symbol_snapshot_id = 'b' AND confidence_tier = 'inferred' AND target_hint = 'render'",
        [], |row| row.get(0),
    ).unwrap();
    assert_eq!(updated, 3);
}

#[test]
fn sparse_call_projection_keeps_unresolved_edges_and_replaces_only_its_scope() {
    let mut db = call_database(1);
    db.execute_batch(
        "INSERT INTO code_repository_calls (
             repository_id,source_scope,call_id,file_id,path,callee_name,target_hint,line_start,line_end
         ) VALUES ('repo','scope','z','f','unknown.rs','external','sdk::external',9,9),
                  ('repo','other','separate','f','src/a.rs','outside',NULL,2,2),
                  ('repo','scope','a','f','src/a.rs','plain',NULL,3,3);"
    ).unwrap();
    let tx = db.transaction().unwrap();
    for scope in ["other", "scope", "scope"] {
        search_documents::rebuild_call_search_documents(&tx, scope, 2).unwrap();
    }
    let mut select = tx
        .prepare(
            "SELECT record_id, language_id, content FROM code_repository_search ORDER BY record_id",
        )
        .unwrap();
    let actual = select
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(
        actual,
        [
            ("a".into(), "rust".into(), "plain src/a.rs".into()),
            ("separate".into(), "other".into(), "outside src/a.rs".into()),
            (
                "z".into(),
                "".into(),
                "external sdk::external unknown.rs".into()
            ),
        ]
    );
}

#[test]
fn skipped_edge_or_owner_rolls_back_earlier_call_pages() {
    for (table, filter, message) in [
        ("code_repository_calls", "NEW.byte_start = 3", "call edge"),
        (
            "code_repository_search_metadata",
            "(SELECT count(*) FROM code_repository_search_metadata) = 2",
            "metadata insert",
        ),
    ] {
        let mut db = call_database(4);
        db.execute_batch(&format!(
            "CREATE TRIGGER skip_tail BEFORE INSERT ON {table} WHEN {filter}
             BEGIN SELECT RAISE(IGNORE); END;"
        ))
        .unwrap();
        let tx = db.transaction().unwrap();
        let error = rebuild(
            &tx,
            "scope",
            "repo",
            CodeIndexResourceBudget {
                max_rows_per_batch: 4,
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(error.to_string().contains(message), "{error}");
        tx.rollback().unwrap();
        for owner in [
            "code_repository_calls",
            "code_repository_search",
            "code_repository_search_metadata",
        ] {
            let rows: i64 = db
                .query_row(&format!("SELECT count(*) FROM {owner}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(rows, 0);
        }
    }
}

#[test]
fn call_projection_resolves_the_callee_by_identity_across_files_and_preserves_missing_targets() {
    let mut db = call_database(3);
    db.execute_batch(
        "UPDATE code_repository_symbols SET path = 'src/b.rs' WHERE symbol_snapshot_id = 'b';
         UPDATE code_repository_references SET name = 'alias';
         UPDATE code_repository_references SET target_symbol_snapshot_id = 'missing' WHERE byte_start = 2;
         UPDATE code_repository_references SET target_symbol_snapshot_id = NULL WHERE byte_start = 3;
         INSERT INTO code_repository_symbols (
             repository_id, source_scope, symbol_snapshot_id, canonical_symbol_id,
             file_id, path, language_id, name, qualified_name, kind, signature,
             byte_start, byte_end, line_start, line_end
         ) VALUES ('repo','other','missing','c','f','src/a.rs','rust','foreign','foreign',
                   'function','fn foreign()',0,9,1,1);",
    ).unwrap();
    let tx = db.transaction().unwrap();
    rebuild(&tx, "scope", "repo", CodeIndexResourceBudget::default()).unwrap();
    let mut query = tx
        .prepare(
            "SELECT caller_name, callee_name, callee_symbol_snapshot_id
         FROM code_repository_calls WHERE source_scope='scope' ORDER BY byte_start",
        )
        .unwrap();
    let actual: Vec<(String, String, Option<String>)> = query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(
        actual,
        [
            ("owner".into(), "render".into(), Some("b".into())),
            ("owner".into(), "alias".into(), Some("missing".into())),
            ("owner".into(), "alias".into(), None),
        ]
    );
}

#[test]
fn a_call_search_page_must_admit_both_the_document_and_its_owner() {
    let mut db = call_database(1);
    let tx = db.transaction().unwrap();
    search_documents::rebuild_call_search_documents(&tx, "scope", 1).unwrap();
    rebuild(&tx, "scope", "repo", CodeIndexResourceBudget::default()).unwrap();
    let error = search_documents::rebuild_call_search_documents(&tx, "scope", 1).unwrap_err();
    assert!(matches!(
        error,
        crate::storage::StorageError::CapacityExceeded(_)
    ));
    let owned: usize = tx
        .query_row(
            "SELECT count(*) FROM code_repository_search_metadata m
         JOIN code_repository_search s ON s.rowid=m.search_rowid
         WHERE m.source_scope='scope' AND m.document_kind='call'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(owned, 1);
}
