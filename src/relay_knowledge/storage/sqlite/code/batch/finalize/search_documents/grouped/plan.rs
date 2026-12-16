//! Stream byte costs first. Only the admitted endpoint becomes a cursor.

use rusqlite::{Transaction, params};

use super::{
    PagePlan, Progress, checked_add, grouped_checkpoint_bytes, order, progress_byte_overflow,
    progress_row_bytes_without_active_cursor, require_quantum_bytes, sql,
};
use crate::storage::{
    StorageError,
    sqlite::code::scope_rows::{REFERENCE_GROUPS, REFERENCES, Source},
};

pub(super) fn cleanup_page_plan(
    transaction: &Transaction<'_>,
    source_scope: &str,
    progress: &Progress,
) -> Result<PagePlan<String>, StorageError> {
    streaming_page_plan(
        transaction,
        source_scope,
        progress,
        sql::CLEANUP_SCAN_FIRST,
        sql::CLEANUP_SCAN_AFTER,
        sql::CLEANUP_FETCH_CURSOR,
        progress.cleanup_cursor_record_id.as_deref(),
    )
}

pub(super) fn discovery_page_plan(
    transaction: &Transaction<'_>,
    source_scope: &str,
    progress: &Progress,
) -> Result<PagePlan<String>, StorageError> {
    if let Some(low) = progress.cleanup_cursor_rowid {
        return row_page_plan(transaction, source_scope, progress, low, REFERENCES);
    }
    streaming_page_plan(
        transaction,
        source_scope,
        progress,
        sql::DISCOVERY_SCAN_FIRST,
        sql::DISCOVERY_SCAN_AFTER,
        sql::DISCOVERY_FETCH_CURSOR,
        progress.discovery_cursor_reference_id.as_deref(),
    )
}

pub(super) fn build_page_plan(
    transaction: &Transaction<'_>,
    source_scope: &str,
    progress: &Progress,
) -> Result<PagePlan<String>, StorageError> {
    if let Some(low) = progress.cleanup_cursor_rowid {
        return row_page_plan(transaction, source_scope, progress, low, REFERENCE_GROUPS);
    }
    streaming_page_plan(
        transaction,
        source_scope,
        progress,
        sql::BUILD_SCAN_FIRST,
        sql::BUILD_SCAN_AFTER,
        sql::BUILD_FETCH_CURSOR,
        progress.build_cursor_group_id.as_deref(),
    )
}

// Discovery and build have different frozen counts and cursor columns.
// Both must verify the previous owner before reading another interval,
// including when the previous page appeared to exhaust the source.
fn row_page_plan(
    transaction: &Transaction<'_>,
    source_scope: &str,
    progress: &Progress,
    low: i64,
    source: Source,
) -> Result<PagePlan<String>, StorageError> {
    let (seen, total, previous, scan, fetch) = if source == REFERENCES {
        (
            progress.discovered_reference_count,
            progress.expected_reference_count,
            progress.discovery_cursor_reference_id.as_deref(),
            sql::DISCOVERY_SCAN_ROWS,
            sql::DISCOVERY_FETCH_CURSOR,
        )
    } else {
        (
            progress.built_count,
            progress.build_total_count,
            progress.build_cursor_group_id.as_deref(),
            sql::BUILD_SCAN_ROWS,
            sql::BUILD_FETCH_CURSOR,
        )
    };
    if let Some(id) = previous {
        order::verify_endpoint(transaction, source_scope, source, low, seen, id)?;
    }
    let remaining = total - seen;
    if remaining == 0 {
        return Ok(PagePlan {
            row_count: 0,
            first_row_bytes: None,
            last_cursor: None,
        });
    }
    let first = order::position(low, seen)?;
    let count = remaining.min(progress.page_document_limit);
    let last = order::position(first, count - 1)?;
    let mut statement = transaction.prepare_cached(scan)?;
    let mut rows = statement.query(params![source_scope, first, last])?;
    admit(
        transaction,
        source_scope,
        progress,
        fetch,
        &mut rows,
        Some((source, first, count)),
    )
}

fn streaming_page_plan(
    transaction: &Transaction<'_>,
    source_scope: &str,
    progress: &Progress,
    first_sql: &str,
    after_sql: &str,
    fetch_cursor_sql: &str,
    previous_cursor: Option<&str>,
) -> Result<PagePlan<String>, StorageError> {
    let mut statement = transaction.prepare(if previous_cursor.is_some() {
        after_sql
    } else {
        first_sql
    })?;
    let mut rows = match previous_cursor {
        Some(cursor) => {
            statement.query(params![source_scope, cursor, progress.page_document_limit])?
        }
        None => statement.query(params![source_scope, progress.page_document_limit])?,
    };
    admit(
        transaction,
        source_scope,
        progress,
        fetch_cursor_sql,
        &mut rows,
        None,
    )
}

fn admit(
    transaction: &Transaction<'_>,
    source_scope: &str,
    progress: &Progress,
    fetch_cursor_sql: &str,
    rows: &mut rusqlite::Rows<'_>,
    window: Option<(Source, i64, usize)>,
) -> Result<PagePlan<String>, StorageError> {
    let control_bytes = grouped_checkpoint_bytes(transaction, source_scope)?
        .checked_add(progress_row_bytes_without_active_cursor(
            source_scope,
            progress,
        ))
        .ok_or_else(|| progress_byte_overflow(source_scope))?;
    require_quantum_bytes(
        source_scope,
        "reference-search",
        progress.page_byte_limit,
        control_bytes,
    )?;
    let mut row_count = 0usize;
    let mut owner_bytes = 0usize;
    let mut first_row_bytes = None;
    let mut last_candidate_key = None;
    loop {
        let Some(row) = rows.next()? else {
            // An exhausted dense scan must fill the promised interval.
            // Hitting the byte limit below can still admit a shorter prefix.
            if let Some((source, _, count)) = window
                && row_count != count
            {
                return Err(source.invalid());
            }
            break;
        };
        let candidate_key = row.get::<_, i64>(0)?;
        if let Some((source, first, _)) = window
            && candidate_key.checked_sub(first) != i64::try_from(row_count).ok()
        {
            return Err(source.invalid());
        }
        let cursor_bytes = row.get::<_, usize>(1)?;
        let row_bytes = row.get::<_, usize>(2)?;
        let quantum_bytes = control_bytes
            .checked_add(owner_bytes)
            .and_then(|bytes| bytes.checked_add(row_bytes))
            .and_then(|bytes| bytes.checked_add(cursor_bytes))
            .ok_or_else(|| progress_byte_overflow(source_scope))?;
        first_row_bytes.get_or_insert(quantum_bytes);
        if quantum_bytes > progress.page_byte_limit {
            break;
        }
        owner_bytes = owner_bytes
            .checked_add(row_bytes)
            .ok_or_else(|| progress_byte_overflow(source_scope))?;
        row_count = checked_add(row_count, 1, "streamed page row count")?;
        last_candidate_key = Some(candidate_key);
    }
    let last_cursor = last_candidate_key
        .map(|candidate_key| {
            transaction.query_row(
                fetch_cursor_sql,
                params![source_scope, candidate_key],
                |row| row.get::<_, String>(0),
            )
        })
        .transpose()?;
    Ok(PagePlan {
        row_count,
        last_cursor,
        first_row_bytes,
    })
}
