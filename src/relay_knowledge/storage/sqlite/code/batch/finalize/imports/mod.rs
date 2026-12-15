//! Coordinates language-aware import finalization through bounded path and symbol owners.

use std::collections::BTreeMap;

use rusqlite::{Transaction, params};

use super::{search_documents, symbols::ImportSymbols};
use crate::storage::StorageError;

mod languages;
mod module_paths;
mod specifier;
mod symbol_targets;

#[cfg(test)]
#[path = "resolution_tests.rs"]
mod resolution_tests;

pub(super) use languages::typescript;

pub(super) fn resolve(
    transaction: &Transaction<'_>,
    source_scope: &str,
    files: &BTreeMap<String, String>,
    symbols: &mut ImportSymbols<'_>,
) -> Result<(), StorageError> {
    let module_paths = module_paths::index(files);
    let imports = load_import_keys(transaction, source_scope)?;
    let mut update_import = transaction.prepare(
        "
        UPDATE code_repository_imports
        SET target_hint = ?3,
            resolution_state = ?4,
            confidence_basis_points = ?5,
            confidence_tier = ?6
        WHERE source_scope = ?1 AND import_id = ?2
        ",
    )?;
    for import in imports {
        let resolution = languages::resolve(
            files.get(&import.path).map(String::as_str),
            &import.path,
            &import.module,
            &module_paths,
            symbols,
        )?;
        let (state, confidence, tier, target_hint) = resolution_fields(resolution, &import.module);
        update_import.execute(params![
            source_scope,
            import.import_id,
            target_hint,
            state,
            confidence,
            tier
        ])?;
    }

    search_documents::rebuild_import_search_documents(transaction, source_scope)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum ImportResolution {
    Resolved(String),
    Ambiguous,
    Unresolved,
}

#[derive(Debug)]
struct ImportKey {
    import_id: String,
    path: String,
    module: String,
}

fn load_import_keys(
    transaction: &Transaction<'_>,
    source_scope: &str,
) -> Result<Vec<ImportKey>, StorageError> {
    let mut statement = transaction.prepare(
        "
        SELECT import_id, path, module
        FROM code_repository_imports
        WHERE source_scope = ?1
        ",
    )?;
    let rows = statement.query_map(params![source_scope], |row| {
        Ok(ImportKey {
            import_id: row.get(0)?,
            path: row.get(1)?,
            module: row.get(2)?,
        })
    })?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StorageError::from)
}

fn resolution_fields(
    resolution: ImportResolution,
    module: &str,
) -> (&'static str, u16, &'static str, String) {
    let unresolved_target_hint = || {
        specifier::c_include_specifier(module)
            .map(|specifier| specifier.target)
            .unwrap_or(module)
            .to_owned()
    };
    match resolution {
        ImportResolution::Resolved(target_hint) => ("resolved", 8_000, "inferred", target_hint),
        ImportResolution::Ambiguous => ("ambiguous", 5_000, "ambiguous", unresolved_target_hint()),
        ImportResolution::Unresolved => {
            ("unresolved", 2_500, "ambiguous", unresolved_target_hint())
        }
    }
}
