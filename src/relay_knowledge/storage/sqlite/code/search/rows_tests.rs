//! The physical reader is limited to the normal FTS5 layout. Compare it
//! with the public table and exercise the same metadata CAS prerequisites.

use rusqlite::{Connection, StatementStatus};

use super::SearchRows;
use crate::storage::{StorageError, sqlite::code::schema};

#[test]
fn code_index_persistence_performance_suite_reads_exact_stored_columns_by_primary_key() {
    let mut db = Connection::open_in_memory().unwrap();
    schema::initialize_code_schema(&db).unwrap();
    let tx = db.transaction().unwrap();
    let source = SearchRows::detect(&tx).unwrap();
    assert_eq!(source, SearchRows::Stored);
    tx.execute(
        "WITH RECURSIVE seq(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM seq WHERE i<4096)
         INSERT INTO code_repository_search
         SELECT '作用域','call',printf('doc-%d',i),'src/目录.rs','rust',?1 || i FROM seq",
        ["call résumé π\0索引"],
    )
    .unwrap();

    let sql = format!(
        "SELECT rowid, source_scope, document_kind, record_id, path, language_id, content
         FROM {} WHERE rowid BETWEEN ?1 AND ?2 ORDER BY rowid",
        source.source()
    );
    let plan = tx
        .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
        .unwrap()
        .query_map([4093, 4096], |row| row.get::<_, String>(3))
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    assert!(
        plan.iter()
            .any(|step| step.contains("code_repository_search_content")
                && step.contains("INTEGER PRIMARY KEY (rowid>? AND rowid<?)")),
        "{plan:?}"
    );
    let mut statement = tx.prepare(&sql).unwrap();
    let actual = statement
        .query_map([4093, 4096], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(6)?))
        })
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    assert_eq!(actual.len(), 4);
    assert_eq!(actual[0], (4093, "call résumé π\0索引4093".to_owned()));
    for status in [StatementStatus::FullscanStep, StatementStatus::Sort] {
        assert_eq!(statement.get_status(status), 0);
    }
    let matched: usize = tx
        .query_row(
            &format!(
                "SELECT count(*) FROM (
            {sql}
        ) stored JOIN code_repository_search s ON s.rowid=stored.rowid
        WHERE s.source_scope IS stored.source_scope AND s.document_kind IS stored.document_kind
          AND s.record_id IS stored.record_id AND s.path IS stored.path
          AND s.language_id IS stored.language_id AND s.content IS stored.content"
            ),
            [1, 4096],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(matched, 4096);
}

#[test]
fn changed_layout_or_a_temporary_table_keeps_the_virtual_reader() {
    let mut db = Connection::open_in_memory().unwrap();
    schema::initialize_code_schema(&db).unwrap();
    let tx = db.transaction().unwrap();
    assert_eq!(SearchRows::detect(&tx).unwrap(), SearchRows::Stored);
    tx.execute_batch("CREATE TEMP TABLE CODE_REPOSITORY_SEARCH(content);")
        .unwrap();
    assert_eq!(SearchRows::detect(&tx).unwrap(), SearchRows::Virtual);
    tx.execute_batch("DROP TABLE temp.CODE_REPOSITORY_SEARCH")
        .unwrap();
    assert_eq!(SearchRows::detect(&tx).unwrap(), SearchRows::Stored);
    tx.execute_batch(
        "DROP TABLE code_repository_search;
         CREATE VIRTUAL TABLE code_repository_search USING fts5(
            document_kind UNINDEXED, source_scope UNINDEXED, record_id UNINDEXED,
            path UNINDEXED, language_id UNINDEXED, content
         );
         INSERT INTO code_repository_search VALUES ('call','scope','id','a','rust','payload');",
    )
    .unwrap();
    let source = SearchRows::detect(&tx).unwrap();
    assert_eq!(source, SearchRows::Virtual);
    source.persist_metadata(&tx, 1, 1, Some("scope")).unwrap();
    let row: (String, String) = tx
        .query_row(
            "SELECT source_scope, document_kind FROM code_repository_search_metadata",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(row, ("scope".to_owned(), "call".to_owned()));
}

#[test]
fn contentless_and_external_tables_cannot_substitute_unrelated_payloads() {
    for content in ["''", "'another_table'"] {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch(&format!(
            "CREATE VIRTUAL TABLE code_repository_search USING fts5(
               source_scope UNINDEXED, document_kind UNINDEXED, record_id UNINDEXED,
               path UNINDEXED, language_id UNINDEXED, content, content={content}
            );"
        ))
        .unwrap();
        let tx = db.transaction().unwrap();
        assert_eq!(SearchRows::detect(&tx).unwrap(), SearchRows::Virtual);
        // This name is available because this FTS table has no internal
        // content. Even a matching seven-column ordinary table is unrelated.
        tx.execute_batch(super::CONTENT_DEFINITION).unwrap();
        assert_eq!(SearchRows::detect(&tx).unwrap(), SearchRows::Virtual);
    }
}

#[test]
fn an_incomplete_insert_a_rowid_gap_or_a_foreign_scope_cannot_claim_owners() {
    let mut db = Connection::open_in_memory().unwrap();
    schema::initialize_code_schema(&db).unwrap();
    for source in [SearchRows::Virtual, SearchRows::Stored] {
        let tx = db.transaction().unwrap();
        tx.execute(
            "INSERT INTO code_repository_search(rowid,source_scope,document_kind,record_id,path,content)
             VALUES (?1, 'base', 'chunk','max','a.rs','first')",
            [i64::MIN],
        ).unwrap();
        assert!(
            matches!(source.persist_metadata(&tx,1,1,None), Err(StorageError::Invariant(message)) if message.contains("underflows"))
        );
        tx.execute(
            "INSERT INTO code_repository_search(rowid,source_scope,document_kind,record_id,path,content)
             VALUES (41, 'base', 'chunk','one','a.rs','first'), (43, 'base', 'chunk','two','a.rs','second')",
            [],
        ).unwrap();
        for (expected, inserted, scope, message) in [
            (2, 1, None, "FTS insert"),
            (2, 2, None, "interval"),
            (1, 1, Some("target"), "metadata insert"),
        ] {
            let error = source
                .persist_metadata(&tx, expected, inserted, scope)
                .unwrap_err();
            assert!(matches!(error,StorageError::Invariant(text) if text.contains(message)));
        }
        assert_eq!(
            tx.query_row(
                "SELECT count(*) FROM code_repository_search_metadata",
                [],
                |r| r.get::<_, usize>(0)
            )
            .unwrap(),
            0
        );
        tx.rollback().unwrap();
    }
}
