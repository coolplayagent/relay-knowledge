//! Resolves TypeScript references through finalized named-import bindings.

use rusqlite::{Transaction, params};

use super::{
    imports::typescript,
    symbols::{ImportMatch, ImportSymbols},
};
use crate::storage::StorageError;

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;

pub(super) fn resolve_references(
    transaction: &Transaction<'_>,
    source_scope: &str,
    symbols: &mut ImportSymbols<'_>,
) -> Result<(), StorageError> {
    let imports = load_resolved_typescript_imports(transaction, source_scope)?;
    if imports.is_empty() {
        return Ok(());
    }

    let mut update_reference = transaction.prepare(
        "
        UPDATE code_repository_references
        SET target_symbol_snapshot_id = ?4,
            target_hint = ?5,
            resolution_state = 'resolved',
            confidence_basis_points = 8500,
            confidence_tier = 'inferred'
        WHERE source_scope = ?1
          AND path = ?2
          AND name = ?3
          AND resolution_state != 'resolved'
        ",
    )?;

    for import in imports {
        for binding in typescript::named_import_bindings(&import.module) {
            let ImportMatch::Unique {
                symbol_snapshot_id, ..
            } = symbols.lookup(
                &binding.imported_name,
                std::slice::from_ref(&import.target_hint),
            )?
            else {
                continue;
            };
            update_reference.execute(params![
                source_scope,
                import.path.as_str(),
                binding.local_name.as_str(),
                symbol_snapshot_id,
                binding.imported_name,
            ])?;
        }
    }

    Ok(())
}

struct ResolvedImport {
    path: String,
    module: String,
    target_hint: String,
}

fn load_resolved_typescript_imports(
    transaction: &Transaction<'_>,
    source_scope: &str,
) -> Result<Vec<ResolvedImport>, StorageError> {
    let mut statement = transaction.prepare(
        "
        SELECT import_row.path, import_row.module, import_row.target_hint
        FROM code_repository_imports import_row
        INNER JOIN code_repository_files file
            ON file.source_scope = import_row.source_scope AND file.path = import_row.path
        WHERE import_row.source_scope = ?1
          AND import_row.resolution_state = 'resolved'
          AND import_row.target_hint IS NOT NULL
          AND file.language_id IN ('typescript', 'tsx')
        ",
    )?;
    let rows = statement.query_map(params![source_scope], |row| {
        Ok(ResolvedImport {
            path: row.get(0)?,
            module: row.get(1)?,
            target_hint: row.get(2)?,
        })
    })?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StorageError::from)
}
