//! Direct tests for source-root-aware symbol path matching.

use super::{ImportMatch, ImportSymbols, path_matches_candidate, symbol_fixture};
use rusqlite::StatementStatus;

#[test]
fn symbol_paths_match_normalized_source_root_candidates() {
    assert!(path_matches_candidate(
        "external_deps/python_sdk/client.py",
        &["external_deps/python_sdk/client.py".into()]
    ));
    assert!(path_matches_candidate(
        "external_deps/python_sdk/client.py",
        &["python_sdk/client.py".into()]
    ));
    assert!(path_matches_candidate(
        "external_deps/python_sdk/client.py",
        &["./python_sdk/client.py/".into()]
    ));
}

#[test]
fn symbol_paths_reject_unrelated_module_candidates() {
    assert!(!path_matches_candidate(
        "external_deps/python_sdk/client.py",
        &["other_sdk/client.py".into()]
    ));
}

#[test]
fn code_index_persistence_performance_suite_imports_probe_indexed_names_and_stop_on_ambiguity() {
    let db = symbol_fixture();
    db.execute_batch(
        "WITH RECURSIVE seq(i) AS (
             VALUES(1) UNION ALL SELECT i + 1 FROM seq WHERE i < 4096
         ) INSERT INTO code_repository_symbols
         SELECT 'scope', 'other-' || i, 'src/other.rs', 'x' || i FROM seq;
         WITH RECURSIVE seq(i) AS (
             VALUES(1) UNION ALL SELECT i + 1 FROM seq WHERE i < 4096
         ) INSERT INTO code_repository_symbols
         SELECT 'scope', 'same', 'src/one.rs', 'y' || i FROM seq;",
    )
    .unwrap();
    let mut symbols = ImportSymbols::new(&db, "scope").unwrap();
    let paths = ["src/one.rs".to_owned()];
    assert_eq!(
        symbols.lookup("same", &paths).unwrap(),
        ImportMatch::Ambiguous
    );
    assert_eq!(
        symbols.lookup("absent", &paths).unwrap(),
        ImportMatch::Missing
    );
    assert_eq!(
        symbols.lookup("Widget", &paths).unwrap(),
        ImportMatch::Unique {
            path: "src/one.rs".into(),
            symbol_snapshot_id: "one".into()
        }
    );
    assert_eq!(
        symbols.candidates.get_status(StatementStatus::FullscanStep),
        0
    );
    let steps = symbols.candidates.get_status(StatementStatus::VmStep);
    assert!(steps > 0 && steps < 120, "{steps} SQLite VM steps");
}
