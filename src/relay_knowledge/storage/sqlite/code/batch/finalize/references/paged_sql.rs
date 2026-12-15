//! Static first-page and continuation SQL for ordinary-reference resolution.

// A page scan remains one lazy PK statement. Rust stops `rows.next()` at the
// first over-budget candidate, so byte admission never materializes the tail.
// The fixed 153 bytes conservatively cover five integer payloads and serial
// types, eleven text serial types, and the SQLite record-header varint.
pub(super) const SCAN_FIRST: &str = "SELECT rowid,
         length(CAST(reference_id AS BLOB)), kind = 'call',
         CASE WHEN kind = 'call' THEN 0 ELSE
             length(CAST(repository_id AS BLOB))
             + length(CAST(source_scope AS BLOB))
             + length(CAST(reference_id AS BLOB))
             + length(CAST(file_id AS BLOB))
             + length(CAST(path AS BLOB))
             + 2 * length(CAST(name AS BLOB))
             + length(CAST(kind AS BLOB)) + 153
         END
     FROM code_repository_references
     WHERE source_scope = ?1
     ORDER BY reference_id LIMIT ?2";

pub(super) const SCAN_AFTER: &str = "SELECT rowid,
         length(CAST(reference_id AS BLOB)), kind = 'call',
         CASE WHEN kind = 'call' THEN 0 ELSE
             length(CAST(repository_id AS BLOB))
             + length(CAST(source_scope AS BLOB))
             + length(CAST(reference_id AS BLOB))
             + length(CAST(file_id AS BLOB))
             + length(CAST(path AS BLOB))
             + 2 * length(CAST(name AS BLOB))
             + length(CAST(kind AS BLOB)) + 153
         END
     FROM code_repository_references
     WHERE source_scope = ?1 AND reference_id > ?2
     ORDER BY reference_id LIMIT ?3";

pub(super) const FETCH_CANDIDATE: &str = "SELECT path, name
     FROM code_repository_references WHERE source_scope = ?1 AND rowid = ?2";

pub(super) const NAME_OWNERS: &str = "SELECT length(CAST(symbol_snapshot_id AS BLOB)), rowid
     FROM code_repository_symbols INDEXED BY code_repository_symbols_name_path_lookup
     WHERE source_scope = ?1 AND name = ?2 LIMIT 2";

pub(super) const PATH_OWNERS: &str = "SELECT length(CAST(symbol_snapshot_id AS BLOB)), rowid
     FROM code_repository_symbols INDEXED BY code_repository_symbols_name_path_lookup
     WHERE source_scope = ?1 AND name = ?2 AND path = ?3 LIMIT 2";

// Drive the UPDATE from the admitted rowids. Without NOT INDEXED, SQLite
// can loop over the entire scope index for every row in the decision list.
// The source scope, keyset range and non-call guard still fence each write.
// This bounded decision schema is private to one transaction.
macro_rules! update_page {
    ($lower_bound:literal) => {
        concat!(
            "WITH decisions AS MATERIALIZED (
                 SELECT json_extract(value, '$.reference') AS reference_rowid,
                        json_extract(value, '$.symbol') AS symbol_rowid,
                        json_extract(value, '$.ambiguous') AS ambiguous
                 FROM json_each(?2)
             )
             UPDATE code_repository_references AS reference NOT INDEXED
             SET target_symbol_snapshot_id = symbol.symbol_snapshot_id,
                 target_hint = reference.name,
                 resolution_state = CASE
                     WHEN decisions.symbol_rowid IS NOT NULL THEN 'resolved'
                     WHEN decisions.ambiguous THEN 'ambiguous' ELSE 'unresolved' END,
                 confidence_basis_points = CASE
                     WHEN decisions.symbol_rowid IS NOT NULL THEN 8000
                     WHEN decisions.ambiguous THEN 5000 ELSE 2500 END,
                 confidence_tier = CASE
                     WHEN decisions.symbol_rowid IS NOT NULL THEN 'inferred' ELSE 'ambiguous' END
             FROM decisions
             LEFT JOIN code_repository_symbols symbol
               ON symbol.rowid = decisions.symbol_rowid AND symbol.source_scope = ?1
             WHERE reference.rowid = decisions.reference_rowid
               AND reference.source_scope = ?1 AND reference.kind != 'call'
               AND symbol.rowid IS decisions.symbol_rowid
               AND reference.reference_id <= ?3",
            $lower_bound
        )
    };
}

pub(super) const UPDATE_FIRST: &str = update_page!("");
pub(super) const UPDATE_AFTER: &str = update_page!(" AND reference.reference_id > ?4");

pub(super) const FETCH_CURSOR: &str = "SELECT reference_id
     FROM code_repository_references WHERE source_scope = ?1 AND rowid = ?2";
