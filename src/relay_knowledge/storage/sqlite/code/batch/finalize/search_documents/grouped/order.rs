//! Select the discovery order while the target has no reference owners.
//!
//! The cleanup allowance normally covers at most one page per reference.
//! Only a genuinely empty cleanup may spend this allowance on proof pages.
//! Version two otherwise leaves cleanup_cursor_rowid empty, so an older
//! worker cannot mistake an in-flight interval for a logical keyset.

use rusqlite::{OptionalExtension, Transaction, params};

use super::{
    Progress, ReferenceSearchAdvance, checked_add, grouped_checkpoint_bytes, manifest_row_bytes,
    pending, progress_byte_overflow, progress_row_bytes_without_active_cursor,
    require_cleanup_complete, require_quantum_bytes, require_single_progress_update,
};
use crate::{
    domain::CodeReferenceSearchRebuildStage,
    storage::{
        StorageError,
        sqlite::code::scope_rows::{Cursor, PROBE_BYTES, PROBE_LIMIT, PROBE_ROWS, REFERENCES},
    },
};

const MARKER_BYTES: usize = 256;

fn eligible(progress: &Progress) -> bool {
    progress.cleanup_total_count == 0
        && progress.cleaned_count == 0
        && progress.expected_reference_count >= PROBE_LIMIT
        && progress.page_document_limit >= PROBE_LIMIT
        && progress.page_byte_limit >= PROBE_BYTES + MARKER_BYTES
}

pub(super) fn position(low: i64, offset: usize) -> Result<i64, StorageError> {
    i64::try_from(offset)
        .ok()
        .and_then(|delta| low.checked_add(delta))
        .ok_or_else(|| REFERENCES.invalid())
}

pub(super) fn group_ceiling(transaction: &Transaction<'_>) -> Result<i64, StorageError> {
    Ok(transaction
        .query_row(
            "SELECT rowid FROM code_repository_reference_search_groups ORDER BY rowid DESC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or(0))
}

pub(super) fn probe_cursor(progress: &Progress) -> Result<(Cursor, usize), StorageError> {
    let cursor = progress
        .cleanup_cursor_record_id
        .as_deref()
        .filter(|value| value.len() <= MARKER_BYTES)
        .and_then(|value| serde_json::from_str::<Cursor>(value).ok())
        .ok_or_else(|| REFERENCES.invalid())?;
    match cursor {
        Cursor::Probe { count, after, .. }
            if eligible(progress)
                && Some(after) == progress.cleanup_cursor_rowid
                && count > 0
                && count < progress.expected_reference_count
                && progress.completed_page_ordinal.checked_mul(PROBE_ROWS) == Some(count) =>
        {
            Ok((cursor, count))
        }
        _ => Err(REFERENCES.invalid()),
    }
}

pub(super) fn valid_discovery(progress: &Progress) -> bool {
    match (
        progress.cleanup_cursor_rowid,
        progress.cleanup_cursor_record_id.as_deref(),
    ) {
        (None, None) => true,
        (Some(low), Some(marker)) if eligible(progress) => {
            progress.discovered_group_count <= progress.discovered_reference_count
                && position(low, progress.expected_reference_count - 1)
                    .is_ok_and(|high| marker == format!("rowid-v1:{high}"))
        }
        _ => false,
    }
}

pub(super) fn finish_cleanup(
    transaction: &Transaction<'_>,
    source_scope: &str,
    progress: &Progress,
) -> Result<ReferenceSearchAdvance, StorageError> {
    require_cleanup_complete(transaction, source_scope, progress)?;
    let transition_bytes = grouped_checkpoint_bytes(transaction, source_scope)?
        .checked_add(progress_row_bytes_without_active_cursor(
            source_scope,
            progress,
        ))
        .and_then(|bytes| manifest_row_bytes(source_scope).ok()?.checked_add(bytes))
        .ok_or_else(|| progress_byte_overflow(source_scope))?;
    let resuming = progress.cleanup_cursor_rowid.is_some();
    let probe = resuming
        || (eligible(progress)
            && progress.page_byte_limit.saturating_sub(transition_bytes)
                >= PROBE_BYTES + MARKER_BYTES
            && position(
                group_ceiling(transaction)?,
                progress.expected_reference_count,
            )
            .is_ok());
    let bytes = if probe {
        transition_bytes
            .checked_add(PROBE_BYTES + MARKER_BYTES)
            .ok_or_else(|| progress_byte_overflow(source_scope))?
    } else {
        transition_bytes
    };
    require_quantum_bytes(
        source_scope,
        "reference-search",
        progress.page_byte_limit,
        bytes,
    )?;
    let order = if probe {
        let cursor = if resuming {
            Some(probe_cursor(progress)?.0)
        } else {
            None
        };
        REFERENCES.probe(transaction, source_scope, cursor)?
    } else {
        Cursor::Keys
    };
    let (start, marker) = match order {
        Cursor::Probe { after, count, .. } => {
            if count >= progress.expected_reference_count {
                return Err(REFERENCES.invalid());
            }
            let next_page =
                checked_add(progress.completed_page_ordinal, 1, "cleanup proof ordinal")?;
            let encoded = serde_json::to_string(&order).map_err(|_| REFERENCES.invalid())?;
            if encoded.len() > MARKER_BYTES {
                return Err(REFERENCES.invalid());
            }
            let changed = transaction.execute(
                "UPDATE code_repository_reference_search_progress
                 SET completed_page_ordinal = ?3, cleanup_cursor_rowid = ?4, cleanup_cursor_record_id = ?5
                 WHERE source_scope = ?1 AND stage = 'cleanup' AND completed_page_ordinal = ?2
                   AND cleanup_total_count = 0 AND cleaned_count = 0
                   AND cleanup_cursor_rowid IS ?6 AND cleanup_cursor_record_id IS ?7",
                params![source_scope, progress.completed_page_ordinal, next_page, after, encoded,
                    progress.cleanup_cursor_rowid, progress.cleanup_cursor_record_id],
            )?;
            require_single_progress_update(source_scope, changed)?;
            return Ok(pending(CodeReferenceSearchRebuildStage::Cleanup, next_page));
        }
        Cursor::Rows { low, high, .. } => {
            if position(low, progress.expected_reference_count - 1)? != high {
                return Err(REFERENCES.invalid());
            }
            (Some(low), Some(format!("rowid-v1:{high}")))
        }
        Cursor::Keys => (None, None),
    };
    transaction.execute(
        "DELETE FROM code_repository_reference_search_manifests WHERE source_scope = ?1",
        params![source_scope],
    )?;
    let changed = transaction.execute(
        "UPDATE code_repository_reference_search_progress
         SET stage = 'discover', completed_page_ordinal = 0,
             cleanup_cursor_rowid = ?3, cleanup_cursor_record_id = ?4
         WHERE source_scope = ?1 AND stage = 'cleanup'
           AND completed_page_ordinal = ?2 AND cleaned_count = cleanup_total_count
           AND cleanup_cursor_rowid IS ?5 AND cleanup_cursor_record_id IS ?6",
        params![
            source_scope,
            progress.completed_page_ordinal,
            start,
            marker,
            progress.cleanup_cursor_rowid,
            progress.cleanup_cursor_record_id
        ],
    )?;
    require_single_progress_update(source_scope, changed)?;
    Ok(pending(CodeReferenceSearchRebuildStage::Discover, 0))
}

#[cfg(test)]
#[path = "order_tests.rs"]
mod tests;
