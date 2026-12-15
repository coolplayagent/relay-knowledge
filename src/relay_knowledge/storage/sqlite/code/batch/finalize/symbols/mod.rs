//! Probe just the indexed names used by imports. Stream same-name candidates
//! until a second matching declaration proves ambiguity.

use rusqlite::{Connection, Statement, params};

use crate::{code::source_roots::source_module_candidates, storage::StorageError};

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;

pub(super) struct ImportSymbols<'a> {
    scope: &'a str,
    candidates: Statement<'a>,
}

#[derive(Debug, Eq, PartialEq)]
pub(super) enum ImportMatch {
    Missing,
    Unique {
        path: String,
        symbol_snapshot_id: String,
    },
    Ambiguous,
}

impl<'a> ImportSymbols<'a> {
    pub(super) fn new(connection: &'a Connection, scope: &'a str) -> Result<Self, StorageError> {
        let candidates = connection.prepare(
            "SELECT path, symbol_snapshot_id FROM code_repository_symbols
             WHERE source_scope = ?1 AND name = ?2",
        )?;
        Ok(Self { scope, candidates })
    }

    pub(super) fn lookup(
        &mut self,
        name: &str,
        module_paths: &[String],
    ) -> Result<ImportMatch, StorageError> {
        let mut matches = ImportMatch::Missing;
        let mut rows = self.candidates.query(params![self.scope, name])?;
        while let Some(row) = rows.next()? {
            let path = row.get_ref(0)?.as_str().map_err(rusqlite::Error::from)?;
            if !path_matches_candidate(path, module_paths) {
                continue;
            }
            if matches != ImportMatch::Missing {
                return Ok(ImportMatch::Ambiguous);
            }
            matches = ImportMatch::Unique {
                path: path.to_owned(),
                symbol_snapshot_id: row.get(1)?,
            };
        }
        Ok(matches)
    }
}

fn path_matches_candidate(path: &str, candidates: &[String]) -> bool {
    let mut normalized = candidates
        .iter()
        .map(|candidate| normalize_module_path(candidate));
    if normalized.clone().any(|candidate| candidate == path) {
        return true;
    }
    let modules = source_module_candidates(path);
    normalized.any(|candidate| modules.iter().any(|module| module == candidate))
}

fn normalize_module_path(path: &str) -> &str {
    let mut normalized = path.trim();
    while let Some(stripped) = normalized.strip_prefix("./") {
        normalized = stripped;
    }
    normalized.trim_end_matches('/')
}

#[cfg(test)]
pub(super) fn symbol_fixture() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(
        "CREATE TABLE code_repository_symbols (
             source_scope TEXT, name TEXT, path TEXT, symbol_snapshot_id TEXT
         );
         CREATE INDEX names ON code_repository_symbols(source_scope, name, path);
         INSERT INTO code_repository_symbols VALUES
             ('scope','Widget','src/one.rs','one'),
             ('scope','Widget','src/two.rs','two'),
             ('scope','RuntimeClient','src/protocol.ts','protocol'),
             ('scope','RuntimeClient','src/other.ts','other'),
             ('external','RuntimeClient','src/protocol.ts','ignored');",
    )
    .unwrap();
    db
}
