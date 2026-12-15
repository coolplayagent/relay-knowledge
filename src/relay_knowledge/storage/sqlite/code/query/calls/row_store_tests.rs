use super::call_rows_sql;

#[test]
fn call_row_query_keeps_scope_order_and_bound_contracts() {
    let sql = call_rows_sql("AND c.callee_name = ?");

    assert!(sql.contains("WHERE c.source_scope = ?"));
    assert!(sql.contains("AND c.callee_name = ?"));
    assert!(sql.contains("ORDER BY f.is_generated ASC, c.path ASC, c.line_start ASC"));
    assert!(sql.contains("LIMIT ?"));
}

#[test]
fn code_index_persistence_performance_suite_call_site_tail_uses_a_scoped_file_lookup() {
    use crate::storage::sqlite::code::schema;
    let db = rusqlite::Connection::open_in_memory().unwrap();
    schema::initialize_code_schema(&db).unwrap();
    schema::ensure_code_query_indexes(&db).unwrap();
    // A scope with many unique symbol chunks has an attractive average
    // symbol selectivity. The shared NULL bucket spans every file.
    db.execute_batch(
        "ANALYZE;
         INSERT INTO sqlite_stat1(tbl,idx,stat) VALUES
             ('code_repository_chunks','code_repository_chunks_symbol_lookup','32768 32768 2'),
             ('code_repository_chunks','code_repository_chunks_lookup','32768 32768 32');
         ANALYZE sqlite_schema;",
    )
    .unwrap();
    let sql = format!(
        "EXPLAIN QUERY PLAN {}",
        call_rows_sql("AND c.callee_name = ?")
    );
    let mut plan = db.prepare(&sql).unwrap();
    let operations: Vec<String> = plan
        .query_map(rusqlite::params!["scope", "tail", 10], |row| row.get(3))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert!(
        operations.iter().any(|op| op.contains(
            "SEARCH surface USING INDEX code_repository_chunks_lookup (source_scope=? AND path=?)"
        )),
        "{operations:?}"
    );
    assert_eq!(operations.iter().filter(|op|
        op.contains("SEARCH chunk USING INDEX code_repository_chunks_symbol_lookup (source_scope=? AND symbol_snapshot_id=?)")
    ).count(), 2, "{operations:?}");
}
