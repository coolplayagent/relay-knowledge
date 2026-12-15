//! Bulk copy for one byte-admitted metadata key range.

use rusqlite::{ToSql, Transaction, params, params_from_iter};

use crate::storage::StorageError;

use super::{clone_capacity_error, progress};

pub(super) enum Range<'a> {
    Keys(&'a str, &'a str),
    Rows(i64, i64),
}

pub(super) struct AdmittedRange<'a> {
    pub(super) end: Range<'a>,
    pub(super) row_count: usize,
    pub(super) excluded_count: usize,
}

pub(super) fn copy(
    transaction: &Transaction<'_>,
    current: &progress::CloneProgress,
    range: AdmittedRange<'_>,
) -> Result<usize, StorageError> {
    let expected = range
        .row_count
        .checked_sub(range.excluded_count)
        .ok_or_else(|| clone_capacity_error(&current.source_scope))?;
    if expected == 0 {
        return Ok(0);
    }
    super::super::super::search::require_consecutive_search_rowids(transaction, expected)?;
    let mut values: Vec<&dyn ToSql> = vec![
        &current.base_scope,
        &current.source_scope,
        &current.cloned_reference_group_count,
    ];
    let (from, bounds, order) = match &range.end {
        Range::Rows(first, last) => {
            values.push(first);
            values.push(last);
            ("code_repository_search source CROSS JOIN code_repository_search_metadata metadata NOT INDEXED
                  ON metadata.rowid = source.rowid", "source.rowid BETWEEN ?4 AND ?5", "source.rowid")
        }
        Range::Keys(last_kind, last_record_id) => {
            values.push(last_kind);
            values.push(last_record_id);
            let bounds = if let (Some(kind), Some(record_id)) =
                (&current.cursor_key, &current.cursor_tiebreaker)
            {
                values.push(kind);
                values.push(record_id);
                "(metadata.document_kind, metadata.record_id) > (?6, ?7)
                 AND (metadata.document_kind, metadata.record_id) <= (?4, ?5)"
            } else {
                "(metadata.document_kind, metadata.record_id) <= (?4, ?5)"
            };
            (
                "code_repository_search_metadata metadata JOIN code_repository_search source
                  ON source.rowid = metadata.search_rowid",
                bounds,
                "metadata.document_kind, metadata.record_id",
            )
        }
    };
    let mut copy = transaction.prepare_cached(&format!(
        "INSERT INTO code_repository_search (
             source_scope, document_kind, record_id, path, language_id, content
         )
         SELECT ?2, metadata.document_kind, metadata.record_id, metadata.path,
                source.language_id, source.content
         FROM {from}
         WHERE metadata.source_scope = ?1 AND {bounds}
           AND source.rowid = metadata.search_rowid AND source.source_scope = metadata.source_scope
           AND source.document_kind = metadata.document_kind
           AND source.record_id = metadata.record_id AND source.path = metadata.path
           AND metadata.document_kind NOT IN ('call', 'import')
           AND (metadata.document_kind <> 'reference' OR ?3 > 0)
           AND NOT EXISTS (
               SELECT 1 FROM code_repository_incremental_clone_affected_paths affected
               WHERE affected.source_scope = ?2 AND affected.path = metadata.path
           )
         ORDER BY {order}"
    ))?;
    let copied = copy.execute(params_from_iter(values))?;
    if copied != expected {
        return Err(StorageError::Invariant(format!(
            "incremental clone search range copied {copied} owners from {expected} admitted owners"
        )));
    }
    let last_rowid = transaction.last_insert_rowid();
    let copied_i64 =
        i64::try_from(copied).map_err(|_| clone_capacity_error(&current.source_scope))?;
    let first_rowid = last_rowid
        .checked_sub(copied_i64.saturating_sub(1))
        .ok_or_else(|| clone_capacity_error(&current.source_scope))?;
    let metadata = transaction.execute(
        "INSERT INTO code_repository_search_metadata (
             source_scope, document_kind, record_id, path, search_rowid
         )
         SELECT source_scope, document_kind, record_id, path, rowid
         FROM code_repository_search
         WHERE rowid BETWEEN ?1 AND ?2 AND source_scope = ?3",
        params![first_rowid, last_rowid, current.source_scope],
    )?;
    if metadata == copied {
        return Ok(copied);
    }
    Err(StorageError::Invariant(format!(
        "incremental clone search range persisted {copied} FTS rows but {metadata} metadata owners"
    )))
}
