//! Bulk copy for one byte-admitted metadata key range.

use rusqlite::{ToSql, Transaction, params_from_iter};

use crate::storage::{
    StorageError,
    sqlite::code::search::{SearchRows, require_consecutive_search_rowids},
};

use super::{clone_capacity_error, progress};

// With dense metadata, stream the proven FTS interval and seek its
// owner by rowid. A missing row leaves a gap that Window::finish rejects.
// In key order the LEFT JOIN must expose missing owners to admission.
pub(super) fn owner_join(documents: SearchRows, dense: bool) -> String {
    let source = documents.source();
    if dense {
        format!(
            "{source} search CROSS JOIN code_repository_search_metadata metadata NOT INDEXED
                 ON metadata.rowid = search.rowid"
        )
    } else {
        format!(
            "code_repository_search_metadata metadata LEFT JOIN {source} search
                 ON search.rowid = metadata.search_rowid"
        )
    }
}

pub(super) const EXACT_OWNER: &str = "search.rowid = metadata.search_rowid
     AND search.source_scope = metadata.source_scope
     AND search.document_kind = metadata.document_kind
     AND search.record_id = metadata.record_id AND search.path = metadata.path";

pub(super) enum Range<'a> {
    Keys(&'a str, &'a str),
    Rows(i64, i64),
}

pub(super) struct AdmittedRange<'a> {
    pub(super) documents: SearchRows,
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
    require_consecutive_search_rowids(transaction, expected)?;
    let mut values: Vec<&dyn ToSql> = vec![
        &current.base_scope,
        &current.source_scope,
        &current.cloned_reference_group_count,
    ];
    let (from, bounds, order) = match &range.end {
        Range::Rows(first, last) => {
            values.push(first);
            values.push(last);
            (
                owner_join(range.documents, true),
                "search.rowid BETWEEN ?4 AND ?5",
                "search.rowid",
            )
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
                owner_join(range.documents, false),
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
                search.language_id, search.content
         FROM {from}
         WHERE metadata.source_scope = ?1 AND {bounds}
           AND {EXACT_OWNER}
           AND metadata.document_kind NOT IN ('call', 'import')
           AND (metadata.document_kind <> 'reference' OR ?3 > 0)
           AND NOT EXISTS (
               SELECT 1 FROM code_repository_incremental_clone_affected_paths affected
               WHERE affected.source_scope = ?2 AND affected.path = metadata.path
           )
         ORDER BY {order}"
    ))?;
    let copied = copy.execute(params_from_iter(values))?;
    range
        .documents
        .persist_metadata(transaction, expected, copied, Some(&current.source_scope))?;
    Ok(copied)
}
