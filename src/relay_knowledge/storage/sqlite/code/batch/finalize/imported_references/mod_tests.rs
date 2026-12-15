//! Direct tests for imported-symbol uniqueness and target-path matching.

use super::super::symbols::{ImportMatch, ImportSymbols, symbol_fixture};

#[test]
fn imported_symbol_resolution_requires_one_name_and_target_path_match() {
    let db = symbol_fixture();
    let mut symbols = ImportSymbols::new(&db, "scope").unwrap();
    let target = ["src/protocol.ts".to_owned()];
    assert_eq!(
        symbols.lookup("RuntimeClient", &target).unwrap(),
        ImportMatch::Unique {
            path: "src/protocol.ts".into(),
            symbol_snapshot_id: "protocol".into()
        }
    );
    db.execute(
        "INSERT INTO code_repository_symbols VALUES ('scope','RuntimeClient','src/protocol.ts','second')",
        [],
    ).unwrap();
    assert_eq!(
        symbols.lookup("RuntimeClient", &target).unwrap(),
        ImportMatch::Ambiguous
    );
}
