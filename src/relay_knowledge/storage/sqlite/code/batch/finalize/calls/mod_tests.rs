//! Cached and direct lookups must choose the same half-open enclosing range.

use rusqlite::{Connection, StatementStatus};

use super::Callers;
use crate::domain::CodeIndexResourceBudget;

fn database() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(
        "CREATE TABLE code_repository_symbols (
            source_scope TEXT, path TEXT, symbol_snapshot_id TEXT, name TEXT,
            byte_start INTEGER, byte_end INTEGER
         );
         CREATE INDEX by_path ON code_repository_symbols(source_scope, path);
         INSERT INTO code_repository_symbols VALUES
             ('scope','file','outer','outer',10,100),
             ('scope','file','inner','inner',20,40),
             ('scope','file','middle','middle',20,80),
             ('scope','file','after','after',60,70),
             ('scope','file','last','same_range',60,70),
             ('scope','file','tie','same_range',60,70),
             ('scope','next','other','other',0,5),
             ('other','file','excluded','excluded',25,29);
         WITH RECURSIVE seq(i) AS (
             VALUES (1) UNION ALL SELECT i + 1 FROM seq WHERE i < 4096
         )
         INSERT INTO code_repository_symbols
         SELECT 'scope', 'unused', i, 'data', i, i+1 FROM seq;",
    )
    .unwrap();
    db
}

#[test]
fn caller_lookup_uses_sorted_prefix_and_prefers_innermost_symbol() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    for (rows, bytes) in [(6, 4096), (5, 4096), (100, 5), (100, 2)] {
        let budget = CodeIndexResourceBudget::new(1, bytes, rows).unwrap();
        let mut callers = Callers::new(&tx, "scope", budget).unwrap();
        for (byte, expected) in [
            (0, None),
            (10, Some("outer")),
            (27, Some("inner")),
            (30, Some("inner")),
            (40, Some("middle")),
            (69, Some("tie")),
            (70, Some("middle")),
            (80, Some("outer")),
            (100, None),
        ] {
            assert_eq!(
                callers
                    .at("file", byte)
                    .unwrap()
                    .map(|c| c.symbol_snapshot_id.as_str()),
                expected
            );
        }
        assert!(callers.rows <= rows);
        if (rows, bytes) == (6, 4096) {
            assert_eq!(callers.rows, 6);
        }
        assert!(callers.bytes <= bytes);
        assert_eq!(callers.at("next", 1).unwrap().unwrap().name, "other");
        assert!(callers.by_path.len() <= 1);
        assert_eq!(callers.at("file", 23).unwrap().unwrap().name, "inner");
        assert_eq!(
            callers.enclosing.get_status(StatementStatus::FullscanStep),
            0
        );
    }
}

#[test]
fn code_index_persistence_performance_suite_callers_load_only_referenced_paths() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    let budget = CodeIndexResourceBudget::new(8, 8192, 6).unwrap();
    let mut callers = Callers::new(&tx, "scope", budget).unwrap();
    assert!(callers.at("file", 5).unwrap().is_none());
    let steps = callers.list.get_status(StatementStatus::VmStep);
    assert!(steps > 0 && steps < 150, "{steps} VM steps for six symbols");
    for _ in 0..100 {
        assert_eq!(callers.at("file", 22).unwrap().unwrap().name, "inner");
    }
    assert_eq!(callers.list.get_status(StatementStatus::VmStep), steps);
    assert_eq!(callers.list.get_status(StatementStatus::FullscanStep), 0);
    assert_eq!(callers.enclosing.get_status(StatementStatus::Run), 0);
    assert!(callers.at("absent", 0).unwrap().is_none());
    assert!(callers.at("absent", 1).unwrap().is_none());
    assert_eq!(callers.list.get_status(StatementStatus::Run), 2);
    assert_eq!(callers.rows, 6);
    assert!(callers.at("next", 0).unwrap().is_some());
    assert_eq!(callers.rows, 1);
    assert_eq!(callers.by_path.len(), 1);
    assert!(callers.at("file", 55).unwrap().is_some());
    assert_eq!(callers.rows, 6);
}

#[test]
fn code_index_persistence_performance_suite_large_caller_files_advance_by_complete_byte_windows() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    let budget = CodeIndexResourceBudget::new(8, 1024 * 1024, 512).unwrap();
    let mut callers = Callers::new(&tx, "scope", budget).unwrap();
    for pos in 1..=4096 {
        let caller = callers.at("unused", pos).unwrap().unwrap();
        assert_eq!(caller.symbol_snapshot_id, pos.to_string());
        assert!(callers.rows <= 512);
    }
    assert_eq!(callers.list.get_status(StatementStatus::Run), 8);
    assert_eq!(callers.enclosing.get_status(StatementStatus::Run), 0);
    // Reopening a previous window and then jumping to the tail stays exact.
    for pos in [4, 4090, 1024, 1] {
        assert_eq!(
            callers
                .at("unused", pos)
                .unwrap()
                .unwrap()
                .symbol_snapshot_id,
            pos.to_string()
        );
    }
}

#[test]
fn overlapping_callers_beyond_the_cache_budget_require_an_exact_lookup() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    let budget = CodeIndexResourceBudget::new(1, 4096, 2).unwrap();
    let mut callers = Callers::new(&tx, "scope", budget).unwrap();
    assert_eq!(callers.at("file", 26).unwrap().unwrap().name, "inner");
    assert_eq!(callers.enclosing.get_status(StatementStatus::Run), 1);
    assert_eq!(callers.rows, 0);
    assert_eq!(
        callers.at("file", 60).unwrap().unwrap().symbol_snapshot_id,
        "tie"
    );
    assert!(callers.at("file", 120).unwrap().is_none());
    assert_eq!(callers.at("file", 15).unwrap().unwrap().name, "outer");
}
