//! Stream byte costs first. Only the admitted endpoint becomes a cursor.

use rusqlite::{Transaction, params};

use super::{
    PagePlan, Progress, checked_add, grouped_checkpoint_bytes, order, progress_byte_overflow,
    progress_row_bytes_without_active_cursor, require_quantum_bytes, sql,
};
use crate::storage::{StorageError, sqlite::code::scope_rows::REFERENCES};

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
        let seen = progress.discovered_reference_count;
        if let Some(id) = progress.discovery_cursor_reference_id.as_deref() {
            let previous = order::position(low, seen - 1)?;
            let matches = transaction.query_row(
                "SELECT EXISTS (SELECT 1 FROM code_repository_references
                 WHERE rowid = ?1 AND source_scope = ?2 AND reference_id = ?3)",
                params![previous, source_scope, id],
                |row| row.get::<_, bool>(0),
            )?;
            if !matches {
                return Err(REFERENCES.invalid());
            }
        }
        let remaining = progress.expected_reference_count - seen;
        if remaining == 0 {
            return Ok(PagePlan {
                row_count: 0,
                first_row_bytes: None,
                last_cursor: None,
            });
        }
        let first = order::position(low, seen)?;
        let last = order::position(first, remaining.min(progress.page_document_limit) - 1)?;
        let mut statement = transaction.prepare_cached(sql::DISCOVERY_SCAN_ROWS)?;
        let mut rows = statement.query(params![source_scope, first, last])?;
        let plan = admit(
            transaction,
            source_scope,
            progress,
            sql::DISCOVERY_FETCH_CURSOR,
            &mut rows,
            Some(first),
        )?;
        if plan.row_count == 0 && plan.first_row_bytes.is_none() {
            return Err(REFERENCES.invalid());
        }
        return Ok(plan);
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
    first_rowid: Option<i64>,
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
    while let Some(row) = rows.next()? {
        let candidate_key = row.get::<_, i64>(0)?;
        if first_rowid
            .is_some_and(|first| candidate_key.checked_sub(first) != i64::try_from(row_count).ok())
        {
            return Err(REFERENCES.invalid());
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
