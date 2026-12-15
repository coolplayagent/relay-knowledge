use super::{ImportResolution, ImportSymbols, named_import_bindings, resolve_import};
use crate::storage::sqlite::code::batch::finalize::symbols::symbol_fixture;

#[test]
fn typescript_named_bindings_preserve_import_and_local_names() {
    let bindings =
        named_import_bindings("import { type Widget as LocalWidget, Helper } from './model';");

    assert_eq!(bindings.len(), 2);
    assert_eq!(bindings[0].imported_name, "Widget");
    assert_eq!(bindings[0].local_name, "LocalWidget");
    assert_eq!(bindings[1].imported_name, "Helper");
    assert_eq!(bindings[1].local_name, "Helper");
}

#[test]
fn typescript_symbol_index_is_only_needed_for_named_imports() {
    let db = symbol_fixture();
    let mut symbols = ImportSymbols::new(&db, "scope").unwrap();
    let paths = std::collections::BTreeMap::from([(
        "src/side_effect.ts".to_owned(),
        vec!["src/side_effect.ts".to_owned()],
    )]);
    assert_eq!(
        resolve_import(
            "src/client.ts",
            "import { RuntimeClient } from './protocol';",
            &paths,
            &mut symbols,
        )
        .unwrap(),
        ImportResolution::Resolved("src/protocol.ts".to_owned())
    );
    db.execute("DROP TABLE code_repository_symbols", [])
        .unwrap();
    assert_eq!(
        resolve_import(
            "src/client.ts",
            "import './side_effect';",
            &paths,
            &mut symbols,
        )
        .unwrap(),
        ImportResolution::Resolved("src/side_effect.ts".to_owned())
    );
    assert!(
        resolve_import(
            "src/client.ts",
            "import { RuntimeClient } from './protocol';",
            &paths,
            &mut symbols,
        )
        .is_err()
    );
}
