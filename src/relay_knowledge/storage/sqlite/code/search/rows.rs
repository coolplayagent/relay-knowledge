//! Read a bounded range of stored documents without asking the FTS5 virtual
//! table to retrieve every column again. Writes and MATCH always use FTS5.

use rusqlite::{Transaction, params};

use crate::storage::{StorageError, sqlite::code::schema::SEARCH_TABLE_DEFINITION};

#[cfg(test)]
#[path = "rows_tests.rs"]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::storage::sqlite::code) enum SearchRows {
    Virtual,
    Stored,
}

// FTS5 §9.4 stores every column (including UNINDEXED fields) in declaration
// order. Only accept the exact, internal-content schema we create. A
// contentless or external-content FTS table can have a similarly named
// ordinary table that has nothing to do with its visible documents.
const CONTENT_DEFINITION: &str =
    "CREATE TABLE 'code_repository_search_content'(id INTEGER PRIMARY KEY, c0, c1, c2, c3, c4, c5)";

impl SearchRows {
    /// Choose once inside the transaction that consumes this projection.
    /// A different schema, including a temporary override, keeps the normal
    /// virtual table reader. Never cache this choice across schema changes.
    pub(in crate::storage::sqlite::code) fn detect(
        transaction: &Transaction<'_>,
    ) -> Result<Self, StorageError> {
        let mut statement = transaction.prepare_cached(
            "SELECT ft.sql, body.sql
             FROM main.sqlite_schema ft, main.sqlite_schema body
             WHERE ft.type = 'table' AND ft.name = 'code_repository_search'
               AND body.type = 'table' AND body.name = 'code_repository_search_content'
               AND NOT EXISTS (
                   SELECT 1 FROM temp.sqlite_schema
                   WHERE name = 'code_repository_search' COLLATE NOCASE
               )",
        )?;
        let mut schema = statement.query([])?;
        let Some(row) = schema.next()? else {
            return Ok(Self::Virtual);
        };
        let definition = row.get_ref(0)?.as_str().map_err(rusqlite::Error::from)?;
        let content = row.get_ref(1)?.as_str().map_err(rusqlite::Error::from)?;
        let normal = definition
            .strip_prefix("CREATE VIRTUAL TABLE ")
            .is_some_and(|sql| {
                sql.split_ascii_whitespace()
                    .eq(SEARCH_TABLE_DEFINITION.split_ascii_whitespace())
            });
        Ok(if normal && content == CONTENT_DEFINITION {
            Self::Stored
        } else {
            Self::Virtual
        })
    }

    /// Keep the virtual column names and rowid so both paths use the same
    /// scope, ownership, byte admission and canonical-content predicates.
    pub(in crate::storage::sqlite::code) fn source(self) -> &'static str {
        match self {
            Self::Virtual => "code_repository_search",
            Self::Stored => {
                "(SELECT id AS rowid, c0 AS source_scope, c1 AS document_kind,
                     c2 AS record_id, c3 AS path, c4 AS language_id, c5 AS content
                FROM main.code_repository_search_content)"
            }
        }
    }

    /// The caller must check consecutive allocation before inserting into
    /// FTS5 and must not run another insert before claiming these owners.
    pub(in crate::storage::sqlite::code) fn persist_metadata(
        self,
        transaction: &Transaction<'_>,
        expected: usize,
        inserted: usize,
        scope: Option<&str>,
    ) -> Result<(), StorageError> {
        if inserted != expected {
            return Err(StorageError::Invariant(format!(
                "search-document FTS insert affected {inserted} rows for {expected} pending documents"
            )));
        }
        let last = transaction.last_insert_rowid();
        let first_exclusive = i64::try_from(expected)
            .ok()
            .and_then(|rows| last.checked_sub(rows))
            .ok_or_else(|| StorageError::Invariant(format!(
                "search-document rowid interval underflows before {last} for {expected} pending documents"
            )))?;
        let source = self.source();
        let count = transaction
            .prepare_cached(&format!(
                "SELECT count(*) FROM {source} WHERE rowid > ?1 AND rowid <= ?2"
            ))?
            .query_row(params![first_exclusive, last], |row| row.get::<_, usize>(0))?;
        if count != expected {
            return Err(StorageError::Invariant(format!(
                "search-document FTS rowid interval ({first_exclusive}, {last}] contains {count} rows for {expected} pending documents"
            )));
        }
        // Buffered writers can span scopes. A grouped or copied page
        // belongs to exactly one target, checked again before the CAS.
        let filter = if scope.is_some() {
            "AND source_scope = ?3"
        } else {
            ""
        };
        let mut owners = transaction.prepare_cached(&format!(
            "INSERT INTO code_repository_search_metadata (
                 source_scope, document_kind, record_id, path, search_rowid
             )
             SELECT source_scope, document_kind, record_id, path, rowid
             FROM {source} WHERE rowid > ?1 AND rowid <= ?2 {filter}"
        ))?;
        let affected = match scope {
            Some(scope) => owners.execute(params![first_exclusive, last, scope])?,
            None => owners.execute(params![first_exclusive, last])?,
        };
        if affected != expected {
            return Err(StorageError::Invariant(format!(
                "search-document metadata insert affected {affected} rows for {expected} pending documents"
            )));
        }
        Ok(())
    }
}
