//! Trace guards for ordinary-reference pages that contain only call facts.

use rusqlite::{Connection, params, types::Value};

use super::paged_sql;
use super::paged_tests::{
    REFERENCE_SQL_TRACE, REFERENCE_SQL_TRACE_TEST, advance_and_commit, budget,
    capture_reference_sql, cursor, explain, initialize_and_commit, insert_reference, pending,
    reference_database, stale_reference_count,
};

#[test]
fn code_index_persistence_performance_suite_reference_resolution_skips_call_payload_and_updates() {
    for scan in [paged_sql::SCAN_FIRST, paged_sql::SCAN_AFTER] {
        assert!(
            scan.contains("CASE WHEN kind = 'call' THEN 0"),
            "call rows must skip ordinary-owner sizing: {scan}"
        );
    }
    let _trace_test = REFERENCE_SQL_TRACE_TEST
        .lock()
        .expect("trace test should serialize");
    let mut connection = reference_database();
    connection
        .execute_batch(
            "CREATE TABLE reference_update_audit (reference_id TEXT NOT NULL);
             CREATE TRIGGER audit_reference_update
             AFTER UPDATE ON code_repository_references
             BEGIN
                 INSERT INTO reference_update_audit VALUES (NEW.reference_id);
             END;",
        )
        .expect("audit trigger should initialize");
    {
        let transaction = connection
            .transaction()
            .expect("fixture transaction should open");
        for index in 0..1_025 {
            insert_reference(
                &transaction,
                &format!("reference:{index:04}"),
                "src/calls.rs",
                &format!("callee_{index:04}"),
                "call",
            );
        }
        transaction.commit().expect("fixture should commit");
    }
    let resource_budget = budget(16 * 1024 * 1024, 1_027);
    initialize_and_commit(&mut connection, resource_budget, 1_025);

    REFERENCE_SQL_TRACE
        .lock()
        .expect("trace should lock")
        .clear();
    connection.trace(Some(capture_reference_sql));
    assert_eq!(
        advance_and_commit(&mut connection, cursor(0, 0, None), resource_budget, 1_025,),
        pending(1, 1_025, Some("reference:1024"))
    );
    connection.trace(None);

    assert_eq!(
        connection
            .query_row("SELECT COUNT(*) FROM reference_update_audit", [], |row| {
                row.get::<_, usize>(0)
            })
            .expect("audit rows should count"),
        0
    );
    assert_eq!(stale_reference_count(&connection), 1_025);
    let trace = REFERENCE_SQL_TRACE
        .lock()
        .expect("trace should lock")
        .clone();
    assert!(
        trace.iter().all(|statement| !statement
            .trim_start()
            .to_ascii_lowercase()
            .starts_with("select path, name")),
        "ordinary resolution must not fetch call payloads: {trace:?}"
    );
    assert!(
        trace
            .iter()
            .all(|sql| !sql.contains("UPDATE code_repository_references")),
        "call-only pages should not run an ordinary UPDATE: {trace:?}"
    );
    assert_eq!(
        trace
            .iter()
            .filter(|statement| {
                let statement = statement.to_ascii_lowercase();
                statement.contains("select reference_id") && statement.contains("rowid =")
            })
            .count(),
        1,
        "one call-only page should fetch only its final durable cursor: {trace:?}"
    );
}

pub(super) fn assert_planned_updates_use_point_lookups(connection: &Connection) {
    let mut parameters = vec![
        Value::Text("scope".to_owned()),
        Value::Text("[]".to_owned()),
        Value::Text("reference:01".to_owned()),
    ];
    let first = explain(connection, paged_sql::UPDATE_FIRST, parameters.clone());
    parameters.push(Value::Text("reference:00".to_owned()));
    let after = explain(connection, paged_sql::UPDATE_AFTER, parameters);
    for plan in [first, after] {
        let joined = plan.join("\n");
        for table in ["reference", "symbol"] {
            assert!(
                joined.contains(&format!("SEARCH {table} USING INTEGER PRIMARY KEY")),
                "each selected row must be reached by rowid without an owner or page rescan:\n{joined}"
            );
        }
        assert!(
            !joined.contains("SCAN reference") && !joined.contains("SCAN symbol"),
            "{joined}"
        );
    }
}

#[test]
fn planned_rowids_cannot_cross_the_scope_cursor_or_call_boundary() {
    let mut db = reference_database();
    let tx = db.transaction().unwrap();
    for key in ["a", "b", "c", "d", "e", "f", "g"] {
        insert_reference(
            &tx,
            key,
            "src/a.rs",
            "Target",
            if key == "c" { "call" } else { "read" },
        );
    }
    tx.execute(
        "UPDATE code_repository_references SET source_scope = 'other' WHERE reference_id = 'd'",
        [],
    )
    .unwrap();
    tx.execute("INSERT INTO code_repository_symbols(source_scope,symbol_snapshot_id,path,name) VALUES ('other','wrong','src/a.rs','Target')", []).unwrap();
    let mut input = (1..=7)
        .map(|id| serde_json::json!({"reference": id, "symbol": null, "ambiguous": false}))
        .collect::<Vec<_>>();
    input[4]["symbol"] = serde_json::json!(1);
    input[5]["symbol"] = serde_json::json!(999);
    let batch = serde_json::to_string(&input).unwrap();
    let changed = tx
        .execute(paged_sql::UPDATE_AFTER, params!["scope", batch, "f", "a"])
        .unwrap();
    assert_eq!(changed, 1);
    let id: String = tx
        .query_row(
            "SELECT reference_id FROM code_repository_references WHERE target_hint = 'Target'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(id, "b");
}

#[test]
fn signed_rowid_extremes_survive_admission_and_bulk_resolution() {
    let mut db = reference_database();
    let tx = db.transaction().unwrap();
    insert_reference(&tx, "a", "src/a.rs", "A", "read");
    insert_reference(&tx, "b", "src/b.rs", "B", "read");
    for (rowid, key, name) in [(i64::MIN, "a", "A"), (i64::MAX, "b", "B")] {
        tx.execute(
            "UPDATE code_repository_references SET rowid = ?1 WHERE reference_id = ?2",
            params![rowid, key],
        )
        .unwrap();
        tx.execute("INSERT INTO code_repository_symbols(rowid,source_scope,symbol_snapshot_id,path,name) VALUES (?1,'scope',?2,'src/other.rs',?3)", params![rowid, key, name]).unwrap();
    }
    tx.commit().unwrap();
    let limits = budget(1024 * 1024, 4);
    initialize_and_commit(&mut db, limits, 2);
    assert_eq!(
        advance_and_commit(&mut db, cursor(0, 0, None), limits, 2),
        pending(1, 2, Some("b"))
    );
    let count: usize = db.query_row("SELECT count(*) FROM code_repository_references WHERE target_symbol_snapshot_id = reference_id AND resolution_state = 'resolved'", [], |row|row.get(0)).unwrap();
    assert_eq!(count, 2);
}
