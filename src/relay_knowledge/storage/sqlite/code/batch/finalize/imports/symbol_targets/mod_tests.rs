//! Direct tests for imported-symbol target uniqueness.

use super::resolve_name_in_paths;
use crate::storage::sqlite::code::batch::finalize::{
    imports::ImportResolution,
    symbols::{ImportSymbols, symbol_fixture},
};

#[test]
fn symbol_target_resolution_distinguishes_unique_and_ambiguous_matches() {
    let db = symbol_fixture();
    let mut symbols = ImportSymbols::new(&db, "scope").unwrap();
    assert_eq!(
        resolve_name_in_paths("Widget", &["src/one.rs".to_owned()], &mut symbols).unwrap(),
        ImportResolution::Resolved("Widget".to_owned())
    );
    assert_eq!(
        resolve_name_in_paths(
            "Widget",
            &["src/one.rs".to_owned(), "src/two.rs".to_owned()],
            &mut symbols,
        )
        .unwrap(),
        ImportResolution::Ambiguous
    );
    assert_eq!(
        resolve_name_in_paths("Widget", &["missing.rs".to_owned()], &mut symbols).unwrap(),
        ImportResolution::Unresolved
    );
}
