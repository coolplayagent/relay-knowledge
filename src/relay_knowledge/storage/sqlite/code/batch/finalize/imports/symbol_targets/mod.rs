//! Convert path-qualified symbol evidence to the name used by Java and Python imports.

use super::{
    super::symbols::{ImportMatch, ImportSymbols},
    ImportResolution,
};
use crate::storage::StorageError;

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;

pub(super) fn resolve_name_in_paths(
    name: &str,
    symbol_paths: &[String],
    symbols: &mut ImportSymbols<'_>,
) -> Result<ImportResolution, StorageError> {
    Ok(match symbols.lookup(name, symbol_paths)? {
        ImportMatch::Unique { .. } => ImportResolution::Resolved(name.to_owned()),
        ImportMatch::Ambiguous => ImportResolution::Ambiguous,
        ImportMatch::Missing => ImportResolution::Unresolved,
    })
}
