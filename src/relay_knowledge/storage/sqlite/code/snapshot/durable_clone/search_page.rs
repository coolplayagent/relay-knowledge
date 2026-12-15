//! Bounded metadata-keyed copy of exact FTS owners.

use rusqlite::{Transaction, params};

use crate::storage::StorageError;

use super::{
    CloneIdentity, clone_capacity_error,
    page_budget::{MeasuredRow, PageBudget},
    progress, require_page_budget,
    row_order::{Input, Window},
    search_bulk::{self, AdmittedRange, Range},
};
use crate::storage::sqlite::code::snapshot::admission::ROW_STORAGE_OVERHEAD_BYTES;

#[cfg(test)]
#[path = "search_page_tests.rs"]
mod tests;

struct SearchCursor {
    document_kind: String,
    record_id: String,
}

struct SearchPage {
    row_count: usize,
    excluded_count: usize,
    reference_owner_count: usize,
    last: Option<SearchCursor>,
    last_rowid: Option<i64>,
    bytes: usize,
    has_more: bool,
}

pub(super) fn advance(
    transaction: &Transaction<'_>,
    current: &progress::CloneProgress,
    input: Input,
    identity: &CloneIdentity,
    now_ms: u64,
) -> Result<(), StorageError> {
    let window = input.window;
    let mut next = input.progress;
    let budget = PageBudget::new(&next, identity, 4, 5)?;
    let page = load_page(transaction, &next, budget, window)?;
    if let Some(window) = window {
        window.finish(
            transaction,
            &mut next,
            page.row_count,
            page.last_rowid,
            page.has_more,
        )?;
    }
    let copied = if page.row_count == 0 {
        0
    } else {
        let end = match (window, page.last.as_ref(), page.last_rowid) {
            (Some(range), _, Some(last)) => Range::Rows(range.first, last),
            (None, Some(last), _) => Range::Keys(&last.document_kind, &last.record_id),
            _ => return Err(clone_capacity_error(&current.source_scope)),
        };
        search_bulk::copy(
            transaction,
            &next,
            AdmittedRange {
                end,
                row_count: page.row_count,
                excluded_count: page.excluded_count,
            },
        )?
    };
    next.completed_page_ordinal =
        checked_add(next.completed_page_ordinal, 1, &current.source_scope)?;
    next.scanned_table_rows = checked_add(
        next.scanned_table_rows,
        page.row_count,
        &current.source_scope,
    )?;
    next.copied_table_rows = checked_add(next.copied_table_rows, copied, &current.source_scope)?;
    next.scanned_total_rows = checked_add(
        next.scanned_total_rows,
        page.row_count,
        &current.source_scope,
    )?;
    next.copied_total_rows = checked_add(
        next.copied_total_rows,
        copied.saturating_mul(2),
        &current.source_scope,
    )?;
    next.copied_total_bytes = checked_add(
        next.copied_total_bytes,
        page.bytes.saturating_mul(2),
        &current.source_scope,
    )?;
    next.scanned_reference_search_owner_count = checked_add(
        next.scanned_reference_search_owner_count,
        page.reference_owner_count,
        &current.source_scope,
    )?;
    if !page.has_more {
        require_reference_owner_proof(&next)?;
        next.finish_source()?;
    } else if window.is_none() {
        let last = page
            .last
            .ok_or_else(|| clone_capacity_error(&current.source_scope))?;
        next.cursor_key = Some(last.document_kind);
        next.cursor_tiebreaker = Some(last.record_id);
    }
    require_page_budget(&next, identity, page.row_count, page.bytes, 4, 5)?;
    progress::compare_and_store(transaction, current, &next, now_ms)
}

fn load_page(
    transaction: &Transaction<'_>,
    current: &progress::CloneProgress,
    budget: PageBudget<'_>,
    window: Option<Window>,
) -> Result<SearchPage, StorageError> {
    if window.is_none() {
        require_cursor_exists(transaction, current)?;
    }
    let limit = i64::try_from(budget.row_limit.saturating_add(1))
        .map_err(|_| clone_capacity_error(&current.source_scope))?;
    let mut statement = transaction.prepare_cached(&admission_sql(
        window.is_some(),
        current.cursor_key.is_some(),
    ))?;
    let mut rows = match (
        window,
        current.cursor_key.as_ref(),
        current.cursor_tiebreaker.as_ref(),
    ) {
        (Some(rows), _, _) => statement.query(params![
            current.base_scope,
            current.source_scope,
            current.cloned_reference_group_count,
            limit,
            rows.first,
            rows.end(limit)
        ])?,
        (None, Some(kind), Some(record_id)) => statement.query(params![
            current.base_scope,
            current.source_scope,
            current.cloned_reference_group_count,
            limit,
            kind,
            record_id,
        ])?,
        (None, None, None) => statement.query(params![
            current.base_scope,
            current.source_scope,
            current.cloned_reference_group_count,
            limit,
        ])?,
        _ => {
            return Err(StorageError::Invariant(
                "incremental clone search cursor is incomplete".to_owned(),
            ));
        }
    };
    let allowed = budget.select(
        &mut rows,
        |row| {
            row.get::<_, Option<i64>>(1)?.ok_or_else(|| {
                StorageError::Invariant(format!(
                    "code search scope '{}' has metadata without an exact FTS owner",
                    current.base_scope
                ))
            })?;
            let bytes = row
                .get::<_, usize>(2)?
                .checked_add(current.source_scope.len().saturating_mul(2))
                .and_then(|value| value.checked_add(ROW_STORAGE_OVERHEAD_BYTES.saturating_mul(2)))
                .ok_or_else(|| clone_capacity_error(&current.source_scope))?;
            Ok(MeasuredRow {
                rowid: row.get(0)?,
                bytes,
                excluded: row.get(3)?,
                references: usize::from(row.get::<_, bool>(4)?),
            })
        },
        |rowid| {
            if let Some(rows) = window {
                return rows.cursor_bytes(transaction, current, rowid);
            }
            let cursor = load_cursor(transaction, current, rowid)?;
            Ok(cursor
                .document_kind
                .len()
                .saturating_add(cursor.record_id.len()))
        },
    )?;
    drop(rows);
    drop(statement);
    // Every exact owner was checked in this transaction during admission.
    // Only references also need a post-admission canonical content check.
    if let Some((first, last)) = allowed.reference_bounds {
        let exact = transaction
            .prepare_cached(&canonical_reference_sql(window.is_some()))?
            .query_row(params![current.base_scope, first, last], |row| {
                row.get::<_, usize>(0)
            })?;
        if exact != allowed.references {
            return Err(StorageError::Invariant(format!(
                "code search scope '{}' has a noncanonical owner in its admitted key range",
                current.base_scope
            )));
        }
    }
    let last = allowed
        .last_rowid
        .filter(|_| window.is_none())
        .map(|rowid| load_cursor(transaction, current, rowid))
        .transpose()?;
    Ok(SearchPage {
        row_count: allowed.row_count,
        excluded_count: allowed.excluded_count,
        reference_owner_count: allowed.references,
        last,
        last_rowid: allowed.last_rowid,
        bytes: allowed.bytes,
        has_more: allowed.has_more,
    })
}

fn load_cursor(
    transaction: &Transaction<'_>,
    current: &progress::CloneProgress,
    metadata_rowid: i64,
) -> Result<SearchCursor, StorageError> {
    transaction
        .query_row(
            "SELECT metadata.document_kind, metadata.record_id
             FROM code_repository_search_metadata metadata
             JOIN code_repository_search search
               ON search.rowid = metadata.search_rowid
              AND search.source_scope = metadata.source_scope
              AND search.document_kind = metadata.document_kind
              AND search.record_id = metadata.record_id
              AND search.path = metadata.path
             WHERE metadata.rowid = ?1 AND metadata.source_scope = ?2",
            params![metadata_rowid, current.base_scope],
            |row| {
                Ok(SearchCursor {
                    document_kind: row.get(0)?,
                    record_id: row.get(1)?,
                })
            },
        )
        .map_err(StorageError::from)
}

fn require_cursor_exists(
    transaction: &Transaction<'_>,
    current: &progress::CloneProgress,
) -> Result<(), StorageError> {
    let (kind, record_id) = match (
        current.cursor_key.as_ref(),
        current.cursor_tiebreaker.as_ref(),
    ) {
        (None, None) => return Ok(()),
        (Some(kind), Some(record_id)) => (kind, record_id),
        _ => {
            return Err(StorageError::Invariant(
                "incremental clone search cursor is incomplete".to_owned(),
            ));
        }
    };
    let exists = transaction.query_row(
        "SELECT EXISTS (
             SELECT 1
             FROM code_repository_search_metadata metadata
             JOIN code_repository_search search
               ON search.rowid = metadata.search_rowid
              AND search.source_scope = metadata.source_scope
              AND search.document_kind = metadata.document_kind
              AND search.record_id = metadata.record_id
              AND search.path = metadata.path
             WHERE metadata.source_scope = ?1
               AND metadata.document_kind = ?2
               AND metadata.record_id = ?3
         )",
        params![current.base_scope, kind, record_id],
        |row| row.get::<_, bool>(0),
    )?;
    if exists {
        return Ok(());
    }
    Err(StorageError::Invariant(format!(
        "incremental clone search cursor '{kind}'/'{record_id}' no longer has an exact owner"
    )))
}

fn checked_add(left: usize, right: usize, scope: &str) -> Result<usize, StorageError> {
    left.checked_add(right)
        .ok_or_else(|| clone_capacity_error(scope))
}

fn require_reference_owner_proof(progress: &progress::CloneProgress) -> Result<(), StorageError> {
    if progress.scanned_reference_search_owner_count == progress.base_manifest_group_count {
        return Ok(());
    }
    Err(StorageError::Invariant(format!(
        "incremental clone search owners for scope '{}' do not match its frozen grouped-reference manifest",
        progress.source_scope
    )))
}

// With dense metadata, stream the proven FTS interval and seek its
// owner by rowid. A missing row leaves a gap that Window::finish rejects.
// In key order the LEFT JOIN must expose missing owners to admission.
const ROW_SOURCE: &str = "code_repository_search search
     CROSS JOIN code_repository_search_metadata metadata NOT INDEXED ON metadata.rowid = search.rowid";
const KEY_SOURCE: &str = "code_repository_search_metadata metadata
     LEFT JOIN code_repository_search search ON search.rowid = metadata.search_rowid";
const EXACT_OWNER: &str = "search.rowid = metadata.search_rowid
     AND search.source_scope = metadata.source_scope
     AND search.document_kind = metadata.document_kind
     AND search.record_id = metadata.record_id AND search.path = metadata.path";

// The deferred documents still consume scan and byte budgets. Preserve
// temporary reference owners staged by older attempts through cleanup.
fn admission_sql(dense: bool, after: bool) -> String {
    let (from, predicate, order) = if dense {
        (
            ROW_SOURCE,
            "AND search.rowid BETWEEN ?5 AND ?6",
            "search.rowid",
        )
    } else {
        let lower = if after {
            "AND (metadata.document_kind, metadata.record_id) > (?5, ?6)"
        } else {
            ""
        };
        (
            KEY_SOURCE,
            lower,
            "metadata.document_kind, metadata.record_id",
        )
    };
    format!(
        "SELECT metadata.rowid,
            CASE WHEN {EXACT_OWNER} THEN search.rowid END,
            octet_length(metadata.source_scope) + octet_length(metadata.document_kind)
            + octet_length(metadata.record_id) + octet_length(metadata.path)
            + coalesce(octet_length(search.language_id), 0)
            + coalesce(octet_length(search.content), 0),
            CASE WHEN metadata.document_kind IN ('call', 'import')
                 OR (metadata.document_kind = 'reference' AND ?3 = 0) THEN 1
                 ELSE EXISTS (
                    SELECT 1 FROM code_repository_incremental_clone_affected_paths affected
                    WHERE affected.source_scope = ?2 AND affected.path = metadata.path
                 ) END,
            metadata.document_kind = 'reference'
     FROM {from}
     WHERE metadata.source_scope = ?1 {predicate}
     ORDER BY {order} LIMIT ?4"
    )
}

fn canonical_reference_sql(dense: bool) -> String {
    // For a logical page, resolve the two endpoint rowids back to record
    // IDs. Their storage order can be the reverse of their key order.
    let (from, range) = if dense {
        (ROW_SOURCE, "search.rowid BETWEEN ?2 AND ?3")
    } else {
        (
            KEY_SOURCE,
            "metadata.record_id BETWEEN (
           SELECT record_id FROM code_repository_search_metadata
           WHERE rowid = ?2 AND source_scope = ?1 AND document_kind = 'reference'
       ) AND (
           SELECT record_id FROM code_repository_search_metadata
           WHERE rowid = ?3 AND source_scope = ?1 AND document_kind = 'reference'
       )",
        )
    };
    format!(
        "SELECT count(*) FROM {from}
     WHERE metadata.source_scope = ?1 AND metadata.document_kind = 'reference'
       AND {range} AND {EXACT_OWNER}
       AND EXISTS (
           SELECT 1 FROM code_repository_reference_search_groups reference_group
           WHERE reference_group.source_scope = metadata.source_scope
             AND reference_group.group_id = metadata.record_id
             AND reference_group.path = metadata.path
             AND reference_group.language_id = search.language_id
             AND trim(reference_group.name) <> '' AND trim(reference_group.kind) <> ''
             AND trim(reference_group.path) <> ''
             AND search.content = reference_group.name || ' ' || reference_group.kind
                 || CASE WHEN trim(reference_group.target_hint) = '' THEN ''
                         ELSE ' ' || reference_group.target_hint END
                 || ' ' || reference_group.path
       )"
    )
}
