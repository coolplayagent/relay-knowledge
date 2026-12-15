//! Direct contracts for code search-document content.

use std::sync::Mutex;

use rusqlite::{Connection, limits::Limit, params};

use super::{
    EXACT_SEARCH_OWNER_PREDICATE_SQL, IdentifierTerms, SEARCH_DOCUMENT_INSERT_BATCH_SIZE,
    SEARCH_DOCUMENT_ROWID_HEADROOM_SQL, SearchDocumentInserter, search_document_content,
    search_document_content_into,
};

static SEARCH_SQL_TRACE: Mutex<Vec<String>> = Mutex::new(Vec::new());

#[test]
fn code_index_task_search_admission_measures_actual_utf8_owner_columns() {
    let mut connection = Connection::open_in_memory().unwrap();
    super::super::schema::initialize_code_schema(&connection).unwrap();
    let long_text = "带有空白 documentation \"quoted\" ".repeat(2_000);
    for kind in ["symbol", "chunk"] {
        let fields = [
            "NewHTTPClient",
            "配置::NewHTTPClient",
            long_text.as_str(),
            "src/文件.rs",
        ];
        let expected =
            super::search_document_text_bytes("scope", kind, kind, "src/文件.rs", "rust", fields)
                .unwrap();
        let transaction = connection.transaction().unwrap();
        let mut writer = SearchDocumentInserter::new(&transaction).unwrap();
        writer
            .insert("scope", kind, kind, "src/文件.rs", "rust", fields)
            .unwrap();
        writer.finish().unwrap();
        transaction.commit().unwrap();
        let stored = connection.query_row(
            "SELECT length(CAST(s.source_scope AS BLOB)) + length(CAST(s.document_kind AS BLOB))
                  + length(CAST(s.record_id AS BLOB)) + length(CAST(s.path AS BLOB))
                  + length(CAST(s.language_id AS BLOB)) + length(CAST(s.content AS BLOB))
                  + length(CAST(m.source_scope AS BLOB)) + length(CAST(m.document_kind AS BLOB))
                  + length(CAST(m.record_id AS BLOB)) + length(CAST(m.path AS BLOB))
             FROM code_repository_search s JOIN code_repository_search_metadata m
               ON s.rowid = m.search_rowid WHERE s.record_id = ?1",
            [kind], |row| row.get::<_, usize>(0),
        ).unwrap();
        assert_eq!(
            expected, stored,
            "account for the persisted text, including identifier expansion"
        );
    }
}

#[test]
fn symbol_search_content_preserves_identifier_expansion() {
    let content = search_document_content(
        "symbol",
        [
            "NewLRUCache",
            "",
            "leveldb::NewLRUCache",
            "function",
            "db/cache.cc",
        ],
    );

    assert_eq!(
        content,
        "NewLRUCache leveldb::NewLRUCache function db/cache.cc cache leveldb lru new newlrucache"
    );
}

#[test]
fn route_search_content_expands_handler_identifier_terms() {
    let content = search_document_content(
        "route",
        [
            "route endpoint http",
            "/api/users",
            "get",
            "listUsers",
            "express",
            "src/routes.ts",
        ],
    );

    assert_eq!(
        content,
        "route endpoint http /api/users get listUsers express src/routes.ts list listusers users"
    );
}

#[test]
fn non_symbol_search_content_keeps_only_nonempty_fields() {
    let content = search_document_content("chunk", ["", "body text", "  ", "src/lib.rs"]);

    assert_eq!(content, "body text src/lib.rs");
}

#[test]
fn reusable_search_content_buffers_do_not_leak_previous_terms() {
    let mut content = String::from("stale content");
    let mut symbol_terms = IdentifierTerms::default();
    symbol_terms.collect("stale");
    search_document_content_into(
        &mut content,
        &mut symbol_terms,
        "symbol",
        ["GraphIndex", "relay_knowledge::GraphIndex"],
    );
    assert_eq!(
        content,
        "GraphIndex relay_knowledge::GraphIndex graph graphindex index knowledge relay relay_knowledge"
    );

    search_document_content_into(&mut content, &mut symbol_terms, "chunk", ["new chunk"]);
    assert_eq!(content, "new chunk");
    assert!(symbol_terms.folded.is_empty());
    assert!(symbol_terms.spans.is_empty());
}

#[test]
fn buffered_search_inserts_keep_fts_and_metadata_in_lockstep() {
    let mut connection = Connection::open_in_memory().expect("database should open");
    super::super::schema::initialize_code_schema(&connection)
        .expect("code schema should initialize");
    let transaction = connection.transaction().expect("transaction should start");
    let mut inserter = SearchDocumentInserter::new(&transaction).expect("inserter should build");
    for index in 0..=SEARCH_DOCUMENT_INSERT_BATCH_SIZE {
        let record_id = format!("symbol-{index}");
        let symbol = format!("GraphIndex{index}");
        inserter
            .insert(
                "scope",
                "symbol",
                &record_id,
                "src/lib.rs",
                "rust",
                [symbol.as_str(), "relay_knowledge::GraphIndex"],
            )
            .expect("search document should buffer");
    }
    inserter.finish().expect("remaining documents should flush");
    transaction.commit().expect("transaction should commit");

    let expected = (SEARCH_DOCUMENT_INSERT_BATCH_SIZE + 1) as i64;
    let search_count: i64 = connection
        .query_row(
            "SELECT count(*) FROM code_repository_search WHERE source_scope = 'scope'",
            [],
            |row| row.get(0),
        )
        .expect("search rows should count");
    let metadata_count: i64 = connection
        .query_row(
            "SELECT count(*) FROM code_repository_search_metadata WHERE source_scope = 'scope'",
            [],
            |row| row.get(0),
        )
        .expect("metadata rows should count");
    let matched: i64 = connection
        .query_row(
            "SELECT count(*) FROM code_repository_search WHERE code_repository_search MATCH ?1",
            params!["graph"],
            |row| row.get(0),
        )
        .expect("expanded identifier terms should remain searchable");

    assert_eq!(search_count, expected);
    assert_eq!(metadata_count, expected);
    assert_eq!(matched, expected);
}

#[test]
fn search_document_groups_follow_the_runtime_variable_limit_and_fail_below_one_row() {
    let mut grouped = Connection::open_in_memory().expect("grouped database should open");
    super::super::schema::initialize_code_schema(&grouped)
        .expect("grouped schema should initialize");
    grouped.set_limit(Limit::SQLITE_LIMIT_VARIABLE_NUMBER, 12);
    let transaction = grouped
        .transaction()
        .expect("grouped transaction should start");
    let mut inserter = SearchDocumentInserter::new(&transaction)
        .expect("twelve variables should admit two search documents");
    assert_eq!(inserter.document_batch_size, 2);
    for index in 0..3 {
        inserter
            .insert(
                "scope",
                "chunk",
                &format!("chunk-{index}"),
                "src/lib.rs",
                "rust",
                ["bounded content"],
            )
            .expect("grouped document should insert");
    }
    inserter.finish().expect("grouped tail should flush");
    transaction
        .commit()
        .expect("grouped transaction should commit");
    assert_eq!(
        grouped
            .query_row("SELECT COUNT(*) FROM code_repository_search", [], |row| {
                row.get::<_, usize>(0)
            })
            .expect("grouped rows should count"),
        3
    );

    let mut exact = Connection::open_in_memory().expect("exact database should open");
    super::super::schema::initialize_code_schema(&exact).expect("exact schema should initialize");
    exact.set_limit(Limit::SQLITE_LIMIT_VARIABLE_NUMBER, 6);
    let transaction = exact.transaction().expect("exact transaction should start");
    let inserter = SearchDocumentInserter::new(&transaction)
        .expect("six variables should admit one search document");
    assert_eq!(inserter.document_batch_size, 1);
    transaction
        .rollback()
        .expect("exact transaction should roll back");

    let mut short = Connection::open_in_memory().expect("short database should open");
    super::super::schema::initialize_code_schema(&short).expect("short schema should initialize");
    short.set_limit(Limit::SQLITE_LIMIT_VARIABLE_NUMBER, 5);
    let transaction = short.transaction().expect("short transaction should start");
    let error = match SearchDocumentInserter::new(&transaction) {
        Ok(_) => panic!("five variables must not admit one search document"),
        Err(error) => error,
    };
    assert!(
        error
            .to_string()
            .contains("cannot admit one 6-column search-document row")
    );
    assert_eq!(
        transaction
            .query_row("SELECT COUNT(*) FROM code_repository_search", [], |row| {
                row.get::<_, usize>(0)
            })
            .expect("short rows should count"),
        0
    );
}

#[test]
fn tail_owner_failure_rolls_back_the_preceding_cached_full_batch() {
    let mut connection = Connection::open_in_memory().expect("database should open");
    super::super::schema::initialize_code_schema(&connection)
        .expect("code schema should initialize");
    let transaction = connection.transaction().expect("transaction should start");
    let mut inserter = SearchDocumentInserter::new(&transaction).expect("inserter should build");
    for index in 0..SEARCH_DOCUMENT_INSERT_BATCH_SIZE {
        let record_id = format!("reference-{index}");
        inserter
            .insert(
                "scope",
                "reference",
                &record_id,
                "src/lib.rs",
                "rust",
                ["full batch content"],
            )
            .expect("the cached full batch should flush");
    }
    inserter
        .insert(
            "scope",
            "reference",
            "reference-0",
            "src/tail.rs",
            "rust",
            ["conflicting tail content"],
        )
        .expect("the conflicting tail should buffer");

    inserter
        .finish()
        .expect_err("the tail metadata owner must not replace the full-batch owner");
    assert_eq!(
        transaction
            .query_row("SELECT COUNT(*) FROM code_repository_search", [], |row| {
                row.get::<_, usize>(0)
            })
            .expect("pending FTS rows should count"),
        SEARCH_DOCUMENT_INSERT_BATCH_SIZE + 1
    );
    assert_eq!(
        transaction
            .query_row(
                "SELECT COUNT(*) FROM code_repository_search_metadata",
                [],
                |row| row.get::<_, usize>(0),
            )
            .expect("pending metadata rows should count"),
        SEARCH_DOCUMENT_INSERT_BATCH_SIZE
    );
    transaction
        .rollback()
        .expect("the caller should roll back both batches");

    assert_eq!(
        connection
            .query_row("SELECT COUNT(*) FROM code_repository_search", [], |row| {
                row.get::<_, usize>(0)
            })
            .expect("rolled-back FTS rows should count"),
        0
    );
    assert_eq!(
        connection
            .query_row(
                "SELECT COUNT(*) FROM code_repository_search_metadata",
                [],
                |row| row.get::<_, usize>(0),
            )
            .expect("rolled-back metadata rows should count"),
        0
    );
}

#[test]
fn duplicate_search_owner_fails_without_orphaning_a_new_fts_row() {
    let mut connection = Connection::open_in_memory().expect("database should open");
    super::super::schema::initialize_code_schema(&connection)
        .expect("code schema should initialize");
    let transaction = connection.transaction().expect("transaction should start");
    let mut inserter = SearchDocumentInserter::new(&transaction).expect("inserter should build");
    inserter
        .insert(
            "scope",
            "reference",
            "reference-1",
            "src/lib.rs",
            "rust",
            ["first content"],
        )
        .expect("first search document should buffer");
    inserter.finish().expect("first document should flush");
    transaction.commit().expect("first document should commit");

    let transaction = connection.transaction().expect("transaction should start");
    let mut duplicate =
        SearchDocumentInserter::new(&transaction).expect("duplicate inserter should build");
    duplicate
        .insert(
            "scope",
            "reference",
            "reference-1",
            "src/lib.rs",
            "rust",
            ["replacement content"],
        )
        .expect("duplicate document should buffer");
    duplicate
        .finish()
        .expect_err("metadata ownership must never replace an existing FTS owner");
    transaction
        .rollback()
        .expect("failed duplicate should roll back its FTS row");

    assert_eq!(
        connection
            .query_row(
                "SELECT COUNT(*) FROM code_repository_search WHERE source_scope = 'scope'",
                [],
                |row| row.get::<_, usize>(0),
            )
            .expect("FTS rows should count"),
        1
    );
    assert_eq!(
        connection
            .query_row(
                "SELECT COUNT(*) FROM code_repository_search_metadata
                 WHERE source_scope = 'scope'",
                [],
                |row| row.get::<_, usize>(0),
            )
            .expect("metadata rows should count"),
        1
    );
}

#[test]
fn highest_unowned_fts_row_does_not_block_new_owned_documents_or_surface() {
    let mut connection = Connection::open_in_memory().expect("database should open");
    super::super::schema::initialize_code_schema(&connection)
        .expect("code schema should initialize");
    let transaction = connection.transaction().expect("transaction should start");
    let mut initial = SearchDocumentInserter::new(&transaction).expect("inserter should build");
    initial
        .insert(
            "scope",
            "reference",
            "reference-1",
            "src/lib.rs",
            "rust",
            ["owned content"],
        )
        .expect("initial document should buffer");
    initial.finish().expect("initial document should flush");
    transaction
        .commit()
        .expect("initial document should commit");

    connection
        .execute(
            "INSERT INTO code_repository_search (
                 rowid, source_scope, document_kind, record_id, path, language_id, content
             ) VALUES (9000000, 'scope', 'reference', 'reference-1', 'src/lib.rs', 'rust',
                       'legacy_orphan_term')",
            [],
        )
        .expect("legacy orphan should insert above the owned rowid");

    let transaction = connection.transaction().expect("transaction should start");
    let mut next = SearchDocumentInserter::new(&transaction).expect("inserter should build");
    next.insert(
        "scope",
        "reference",
        "reference-2",
        "src/next.rs",
        "rust",
        ["current_owned_term"],
    )
    .expect("new document should buffer");
    next.finish()
        .expect("the legacy orphan must stay outside the new metadata interval");
    transaction.commit().expect("new document should commit");

    let owned_count: usize = connection
        .query_row(
            &format!(
                "SELECT COUNT(*) FROM code_repository_search
                 WHERE code_repository_search MATCH 'current_owned_term'
                 {EXACT_SEARCH_OWNER_PREDICATE_SQL}"
            ),
            [],
            |row| row.get(0),
        )
        .expect("owned match should count");
    let orphan_count: usize = connection
        .query_row(
            &format!(
                "SELECT COUNT(*) FROM code_repository_search
                 WHERE code_repository_search MATCH 'legacy_orphan_term'
                 {EXACT_SEARCH_OWNER_PREDICATE_SQL}"
            ),
            [],
            |row| row.get(0),
        )
        .expect("orphan match should count");

    assert_eq!(owned_count, 1);
    assert_eq!(orphan_count, 0);
}

#[test]
fn interleaved_raw_fts_write_stays_outside_the_derived_metadata_interval() {
    let mut connection = Connection::open_in_memory().expect("database should open");
    super::super::schema::initialize_code_schema(&connection)
        .expect("code schema should initialize");
    let transaction = connection.transaction().expect("transaction should start");
    let mut inserter = SearchDocumentInserter::new(&transaction).expect("inserter should build");
    inserter
        .insert(
            "owned-scope",
            "reference",
            "owned-reference",
            "src/owned.rs",
            "rust",
            ["owned_pending_term"],
        )
        .expect("owned document should buffer");
    transaction
        .execute(
            "INSERT INTO code_repository_search (
                 source_scope, document_kind, record_id, path, language_id, content
             ) VALUES (
                 'raw-scope', 'reference', 'raw-reference', 'src/raw.rs', 'rust',
                 'interleaved_raw_term'
             )",
            [],
        )
        .expect("raw FTS row should interleave in the caller transaction");

    inserter
        .finish()
        .expect("the later owned interval should not claim the raw row");
    assert_eq!(
        transaction
            .query_row(
                "SELECT COUNT(*) FROM code_repository_search_metadata
                 WHERE source_scope = 'owned-scope'",
                [],
                |row| row.get::<_, usize>(0),
            )
            .expect("owned metadata rows should count"),
        1
    );
    assert_eq!(
        transaction
            .query_row(
                "SELECT COUNT(*) FROM code_repository_search_metadata
                 WHERE source_scope = 'raw-scope'",
                [],
                |row| row.get::<_, usize>(0),
            )
            .expect("raw metadata rows should count"),
        0
    );
    transaction.commit().expect("transaction should commit");
}

#[test]
fn maximum_fts_rowid_fails_before_a_pending_document_is_inserted() {
    let mut connection = Connection::open_in_memory().expect("database should open");
    super::super::schema::initialize_code_schema(&connection)
        .expect("code schema should initialize");
    connection
        .execute(
            "INSERT INTO code_repository_search (
                 rowid, source_scope, document_kind, record_id, path, language_id, content
             ) VALUES (?1, 'legacy', 'reference', 'maximum', 'legacy.rs', 'rust', 'maximum')",
            params![i64::MAX],
        )
        .expect("maximum legacy rowid should insert");

    let transaction = connection.transaction().expect("transaction should start");
    transaction
        .execute(
            "INSERT INTO code_repository_search (
                 rowid, source_scope, document_kind, record_id, path, language_id, content
             ) VALUES (42, 'raw', 'reference', 'raw', 'raw.rs', 'rust', 'raw')",
            [],
        )
        .expect("an unrelated caller write should be pending");
    let mut inserter = SearchDocumentInserter::new(&transaction).expect("inserter should build");
    inserter
        .insert(
            "owned",
            "reference",
            "pending",
            "pending.rs",
            "rust",
            ["must_not_be_inserted"],
        )
        .expect("document should buffer without writing");
    let error = inserter
        .finish()
        .expect_err("maximum rowid must fail before random allocation");
    assert!(error.to_string().contains("maximum SQLite rowid"));
    assert_eq!(
        transaction
            .query_row(
                "SELECT COUNT(*) FROM code_repository_search
                 WHERE content = 'must_not_be_inserted'",
                [],
                |row| row.get::<_, usize>(0),
            )
            .expect("pending FTS rows should count"),
        0
    );
    assert_eq!(
        transaction
            .query_row(
                "SELECT COUNT(*) FROM code_repository_search_metadata",
                [],
                |row| row.get::<_, usize>(0),
            )
            .expect("metadata rows should count"),
        0
    );
    transaction
        .rollback()
        .expect("the caller should roll back unrelated writes too");
    assert_eq!(
        connection
            .query_row("SELECT COUNT(*) FROM code_repository_search", [], |row| {
                row.get::<_, usize>(0)
            })
            .expect("only the committed maximum row should remain"),
        1
    );
}

#[test]
fn code_index_persistence_performance_suite_search_insert_uses_post_insert_intervals_without_max_scan()
 {
    let mut connection = Connection::open_in_memory().expect("database should open");
    super::super::schema::initialize_code_schema(&connection)
        .expect("code schema should initialize");
    connection
        .execute(
            "INSERT INTO code_repository_search (
                 rowid, source_scope, document_kind, record_id, path, language_id, content
             ) VALUES (9000000, 'legacy', 'reference', 'orphan', 'legacy.rs', 'rust', 'orphan')",
            [],
        )
        .expect("high orphan should insert");

    SEARCH_SQL_TRACE.lock().expect("trace should lock").clear();
    connection.trace(Some(capture_search_sql));
    let transaction = connection.transaction().expect("transaction should start");
    let mut inserter = SearchDocumentInserter::new(&transaction).expect("inserter should build");
    for index in 0..=SEARCH_DOCUMENT_INSERT_BATCH_SIZE {
        let record_id = format!("reference-{index:04}");
        inserter
            .insert(
                "scope",
                "reference",
                &record_id,
                "src/lib.rs",
                "rust",
                ["owned"],
            )
            .expect("document should buffer or flush");
    }
    inserter.finish().expect("tail should flush");
    transaction.commit().expect("transaction should commit");
    connection.trace(None);

    let trace = SEARCH_SQL_TRACE.lock().expect("trace should lock").clone();
    assert!(
        trace.iter().all(|statement| {
            !statement
                .split_whitespace()
                .collect::<String>()
                .to_ascii_lowercase()
                .contains("max(rowid)")
        }),
        "search insertion must not scan the FTS virtual table for max(rowid): {trace:?}"
    );
    for count in [SEARCH_DOCUMENT_INSERT_BATCH_SIZE as i64, 1] {
        let constraint = format!("rowid > {}", i64::MAX - count);
        assert_eq!(
            trace
                .iter()
                .filter(|statement| statement.contains(&constraint))
                .count(),
            1,
            "expected one probe for exactly {count} rowids: {trace:?}"
        );
    }
    assert_eq!(
        trace
            .iter()
            .filter(|statement| {
                statement
                    .split_whitespace()
                    .collect::<String>()
                    .starts_with("INSERTINTOcode_repository_search(")
            })
            .count(),
        2,
        "one 1024-document group plus its tail must use two bounded main FTS inserts: {trace:?}"
    );
    assert_eq!(
        connection
            .query_row(
                "SELECT COUNT(*) FROM code_repository_search_metadata
                 WHERE source_scope = 'legacy'",
                [],
                |row| row.get::<_, usize>(0),
            )
            .expect("orphan ownership should count"),
        0
    );
    let owned_interval = connection
        .query_row(
            "SELECT MIN(search_rowid), MAX(search_rowid), COUNT(*)
             FROM code_repository_search_metadata
             WHERE source_scope = 'scope'",
            [],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, usize>(2)?,
                ))
            },
        )
        .expect("owned interval should load");
    assert_eq!(
        owned_interval,
        (
            9_000_001,
            9_000_000 + SEARCH_DOCUMENT_INSERT_BATCH_SIZE as i64 + 1,
            SEARCH_DOCUMENT_INSERT_BATCH_SIZE + 1,
        )
    );

    let plan = connection
        .prepare(&format!(
            "EXPLAIN QUERY PLAN {SEARCH_DOCUMENT_ROWID_HEADROOM_SQL}"
        ))
        .expect("probe plan should prepare")
        .query_map(params![i64::MAX - 1_024], |row| row.get::<_, String>(3))
        .expect("probe plan should run")
        .collect::<Result<Vec<_>, _>>()
        .expect("probe plan should collect");
    assert!(
        plan.iter().any(|detail| {
            detail.contains("code_repository_search VIRTUAL TABLE INDEX") && detail.contains('>')
        }),
        "batch admission must use the indexed FTS rowid range: {plan:?}"
    );
}

fn capture_search_sql(statement: &str) {
    SEARCH_SQL_TRACE
        .lock()
        .expect("trace should lock")
        .push(statement.to_owned());
}

#[test]
fn code_index_persistence_performance_suite_identifier_expansion_reuses_the_token_buffer() {
    let mut content = String::new();
    let mut terms = IdentifierTerms::default();
    let fields = [
        "getHTTP2Response__Body_",
        "包::路由::_MAX_Key9Plus4OK2Name-ABC_DD",
        "π::ignored",
    ];
    search_document_content_into(&mut content, &mut terms, "symbol", fields);
    assert_eq!(
        content,
        concat!(
            "getHTTP2Response__Body_ 包::路由::_MAX_Key9Plus4OK2Name-ABC_DD π::ignored ",
            "_max_ abc abc_dd body body_ dd get gethttp2response http2 key9 ",
            "key9plus4ok2name max name ok2 plus4 response__"
        )
    );
    // Terms from overlapping decompositions must not copy the token text.
    assert_eq!(
        terms.folded,
        "gethttp2response__body__max_key9plus4ok2nameabc_dd"
    );
    let storage = (terms.folded.as_ptr(), terms.spans.as_ptr());
    let capacity = (terms.folded.capacity(), terms.spans.capacity());
    for _ in 0..1024 {
        search_document_content_into(&mut content, &mut terms, "symbol", fields);
        assert_eq!(storage, (terms.folded.as_ptr(), terms.spans.as_ptr()));
        assert_eq!(capacity, (terms.folded.capacity(), terms.spans.capacity()));
    }
}

#[test]
fn code_index_persistence_performance_suite_rowid_capacity_covers_the_whole_fts_batch() {
    for available in [1, 2] {
        let mut connection = Connection::open_in_memory().unwrap();
        super::super::schema::initialize_code_schema(&connection).unwrap();
        let transaction = connection.transaction().unwrap();
        transaction
            .execute(
                "INSERT INTO code_repository_search (rowid, content) VALUES (?1, 'prior')",
                [i64::MAX - available],
            )
            .unwrap();
        let mut inserter = SearchDocumentInserter::new(&transaction).unwrap();
        for id in ["first", "second"] {
            inserter
                .insert("owned", "symbol", id, "a.rs", "rust", ["new"])
                .unwrap();
        }
        let result = inserter.finish();
        let expected = if available == 1 {
            assert!(
                result
                    .unwrap_err()
                    .to_string()
                    .contains("maximum SQLite rowid")
            );
            0
        } else {
            result.expect("exactly enough rowids remain for the batch");
            2
        };
        let counts = transaction.query_row(
            "SELECT (SELECT COUNT(*) FROM code_repository_search WHERE source_scope = 'owned'),
                    (SELECT COUNT(*) FROM code_repository_search_metadata WHERE source_scope = 'owned')",
            [], |row| Ok((row.get::<_, usize>(0)?, row.get::<_, usize>(1)?))
        ).unwrap();
        assert_eq!(counts, (expected, expected));
    }
}
