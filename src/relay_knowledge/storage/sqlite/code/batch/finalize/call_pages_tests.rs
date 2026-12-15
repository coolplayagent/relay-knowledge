//! Both access plans must stay scope-local and avoid sorting the input.

use rusqlite::{Connection, StatementStatus, params};

use super::{CallInput, CallPages};

fn reference_table() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    connection
        .execute_batch(
            "CREATE TABLE code_repository_references (
             source_scope TEXT NOT NULL, reference_id TEXT NOT NULL,
             PRIMARY KEY(source_scope, reference_id)
         );
         CREATE INDEX other_lookup ON code_repository_references(source_scope);",
        )
        .unwrap();
    connection
}

#[test]
fn code_index_persistence_performance_suite_dense_call_inputs_follow_rowid_without_sorting() {
    let mut connection = reference_table();
    let tx = connection.transaction().unwrap();
    tx.execute_batch(
        "INSERT INTO code_repository_references VALUES ('other', 'outside');
         WITH RECURSIVE counter(n) AS (
             VALUES (1) UNION ALL SELECT n + 1 FROM counter WHERE n < 2051
         )
         INSERT INTO code_repository_references
         SELECT 'target', printf('%04d', 2052 - n) FROM counter;
         INSERT INTO code_repository_references VALUES ('other', 'later');",
    )
    .unwrap();
    let mut pages = CallPages::new(&tx, "target", CallInput::References, 1024).unwrap();
    let mut select = pages.prepare("SELECT reference_id", "", "").unwrap();
    let mut ids = Vec::<String>::new();
    let mut sizes = Vec::new();
    while let Some(page) = pages.next_page().unwrap() {
        sizes.push(page.count);
        let rows = select
            .query_map(params!["target", page.first, page.last], |row| row.get(0))
            .unwrap();
        ids.extend(rows.collect::<rusqlite::Result<Vec<String>>>().unwrap());
    }
    assert_eq!(sizes, [1024, 1024, 3]);
    assert_eq!(
        ids,
        (1..=2051)
            .rev()
            .map(|id| format!("{id:04}"))
            .collect::<Vec<_>>()
    );
    assert_eq!(select.get_status(StatementStatus::FullscanStep), 0);
    assert_eq!(select.get_status(StatementStatus::Sort), 0);
}

#[test]
fn interleaved_scopes_use_inclusive_bounded_keysets_even_at_rowid_extremes() {
    let mut connection = reference_table();
    let tx = connection.transaction().unwrap();
    for (rowid, scope, id) in [
        (i64::MIN, "target", "z"),
        (-1, "target", ""),
        (0, "other", "a"),
        (3, "target", "α"),
        (i64::MAX, "target", "a"),
    ] {
        tx.execute(
            "INSERT INTO code_repository_references(rowid, source_scope, reference_id) VALUES (?1, ?2, ?3)",
            params![rowid, scope, id],
        ).unwrap();
    }
    for limit in [1, 2, 3] {
        let mut pages = CallPages::new(&tx, "target", CallInput::References, limit).unwrap();
        let mut select = pages.prepare("SELECT reference_id", "", "").unwrap();
        let mut ids = Vec::<String>::new();
        while let Some(page) = pages.next_page().unwrap() {
            assert!(page.count <= limit);
            let rows = select
                .query_map(params!["target", page.first, page.last], |row| row.get(0))
                .unwrap();
            ids.extend(rows.collect::<rusqlite::Result<Vec<String>>>().unwrap());
        }
        assert_eq!(ids, ["", "a", "z", "α"]);
        assert_eq!(select.get_status(StatementStatus::FullscanStep), 0);
        assert_eq!(select.get_status(StatementStatus::Sort), 0);
    }
    let mut empty = CallPages::new(&tx, "missing", CallInput::References, 1).unwrap();
    assert!(empty.next_page().unwrap().is_none());
}

#[test]
fn consecutive_rowid_windows_stop_at_the_maximum_without_wrapping() {
    let mut connection = reference_table();
    let tx = connection.transaction().unwrap();
    for (rowid, id) in [(i64::MAX - 1, "first"), (i64::MAX, "last")] {
        tx.execute(
            "INSERT INTO code_repository_references(rowid, source_scope, reference_id)
             VALUES (?1, 'target', ?2)",
            params![rowid, id],
        )
        .unwrap();
    }
    let mut pages = CallPages::new(&tx, "target", CallInput::References, usize::MAX).unwrap();
    let page = pages.next_page().unwrap().unwrap();
    assert_eq!(page.count, 2);
    assert_eq!(page.last, i64::MAX.into());
    let mut select = pages.prepare("SELECT reference_id", "", "").unwrap();
    let ids = select
        .query_map(params!["target", page.first, page.last], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<Vec<String>>>()
        .unwrap();
    assert_eq!(ids, ["first", "last"]);
    assert!(pages.next_page().unwrap().is_none());
}
