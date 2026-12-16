//! Select the discovery and build orders while the target has no reference owners.
//!
//! The cleanup allowance normally covers at most one page per reference.
//! Only a genuinely empty cleanup may spend this allowance on proof pages.
//! Version two otherwise leaves cleanup_cursor_rowid empty, so an older
//! worker cannot mistake an in-flight interval for a logical keyset.

use rusqlite::{OptionalExtension, Transaction, params};

use super::{
    Progress, ReferenceSearchAdvance, checked_add, grouped_checkpoint_bytes,
    initial_progress_row_bytes, manifest_row_bytes, pending, progress_byte_overflow,
    progress_count_error, progress_row_bytes_without_active_cursor, require_cleanup_complete,
    require_quantum_bytes, require_single_progress_update,
};
use crate::{
    domain::CodeReferenceSearchRebuildStage,
    storage::{
        StorageError,
        sqlite::code::scope_rows::{
            Cursor, PROBE_BYTES, PROBE_LIMIT, PROBE_ROWS, REFERENCE_GROUPS, REFERENCES, Source,
        },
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
        .ok_or_else(|| {
            StorageError::Invariant(
                "reference-search rowid exceeds the SQLite integer range".into(),
            )
        })
}

pub(super) fn verify_endpoint(
    transaction: &Transaction<'_>,
    source_scope: &str,
    source: Source,
    low: i64,
    completed: usize,
    id: &str,
) -> Result<(), StorageError> {
    let anchor = position(
        low,
        completed.checked_sub(1).ok_or_else(|| source.invalid())?,
    )?;
    let sql = format!(
        "SELECT EXISTS (SELECT 1 FROM {} WHERE rowid = ?1 AND source_scope = ?2 AND {} = ?3)",
        source.table, source.key,
    );
    let matches = transaction
        .prepare_cached(&sql)?
        .query_row(params![anchor, source_scope, id], |row| {
            row.get::<_, bool>(0)
        })?;
    if !matches {
        return Err(source.invalid());
    }
    Ok(())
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
        (None, None) => progress.build_cursor_group_id.is_none(),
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

// A group can be split between reference pages, and other scopes can write
// between commits. Prove the *final* group interval independently. Only use
// spare discovery ordinals; one remaining step transitions to Build.
fn group_order(
    transaction: &Transaction<'_>,
    source_scope: &str,
    progress: &Progress,
) -> Result<Cursor, StorageError> {
    let total = progress.discovered_group_count;
    let saved = progress.build_cursor_group_id.as_deref();
    let (cursor, seen) = match saved {
        None => (None, 0),
        Some(value) => {
            if value.len() > MARKER_BYTES {
                return Err(REFERENCE_GROUPS.invalid());
            }
            let cursor =
                serde_json::from_str::<Cursor>(value).map_err(|_| REFERENCE_GROUPS.invalid())?;
            let Cursor::Probe { count, .. } = cursor else {
                return Err(REFERENCE_GROUPS.invalid());
            };
            // Proof-only commits follow the last discovery payload page.
            let min_pages = progress
                .discovered_reference_count
                .div_ceil(progress.page_document_limit);
            if count >= total
                || count / PROBE_ROWS > progress.completed_page_ordinal.saturating_sub(min_pages)
            {
                return Err(REFERENCE_GROUPS.invalid());
            }
            (Some(cursor), count)
        }
    };
    let extra_pages = (total - seen).saturating_sub(1) / PROBE_ROWS;
    if progress.cleanup_cursor_rowid.is_none()
        || total < PROBE_LIMIT
        || extra_pages
            > progress
                .expected_reference_count
                .saturating_sub(progress.completed_page_ordinal)
    {
        return if saved.is_some() {
            Err(REFERENCE_GROUPS.invalid())
        } else {
            Ok(Cursor::Keys)
        };
    }

    // The discovery cursor must survive the probe. The unused build cursor
    // stores the short probe state until the last page, then becomes a real
    // group ID again. PROBE_BYTES covers read-ahead and both anchors.
    let cleanup = progress
        .cleanup_cursor_record_id
        .as_deref()
        .map_or(0, str::len);
    let discovery = progress
        .discovery_cursor_reference_id
        .as_deref()
        .map_or(0, str::len);
    let bytes = grouped_checkpoint_bytes(transaction, source_scope)?
        .checked_add(initial_progress_row_bytes(source_scope))
        .and_then(|n| n.checked_add(cleanup))
        .and_then(|n| n.checked_add(discovery))
        .and_then(|n| n.checked_add(PROBE_BYTES + MARKER_BYTES))
        .ok_or_else(|| progress_byte_overflow(source_scope))?;
    if saved.is_none() && bytes > progress.page_byte_limit {
        return Ok(Cursor::Keys);
    }
    require_quantum_bytes(
        source_scope,
        "reference-search",
        progress.page_byte_limit,
        bytes,
    )?;
    REFERENCE_GROUPS.probe(transaction, source_scope, cursor)
}

pub(super) fn finish_discovery(
    transaction: &Transaction<'_>,
    source_scope: &str,
    progress: &Progress,
) -> Result<ReferenceSearchAdvance, StorageError> {
    if progress.discovered_reference_count != progress.expected_reference_count {
        return Err(progress_count_error(source_scope, "discovery"));
    }
    let order = group_order(transaction, source_scope, progress)?;
    let low = match order {
        Cursor::Probe { count, .. } => {
            let next = checked_add(progress.completed_page_ordinal, 1, "group proof ordinal")?;
            let encoded = serde_json::to_string(&order).map_err(|_| REFERENCE_GROUPS.invalid())?;
            if count >= progress.discovered_group_count || encoded.len() > MARKER_BYTES {
                return Err(REFERENCE_GROUPS.invalid());
            }
            let changed = transaction.execute(
                "UPDATE code_repository_reference_search_progress
                 SET completed_page_ordinal=?3, build_cursor_group_id=?4
                 WHERE source_scope=?1 AND stage='discover' AND completed_page_ordinal=?2
                   AND discovered_reference_count=expected_reference_count
                   AND discovered_group_count=?5 AND build_cursor_group_id IS ?6
                   AND cleanup_cursor_rowid IS ?7 AND cleanup_cursor_record_id IS ?8
                   AND discovery_cursor_reference_id IS ?9",
                params![
                    source_scope,
                    progress.completed_page_ordinal,
                    next,
                    encoded,
                    progress.discovered_group_count,
                    progress.build_cursor_group_id,
                    progress.cleanup_cursor_rowid,
                    progress.cleanup_cursor_record_id,
                    progress.discovery_cursor_reference_id
                ],
            )?;
            require_single_progress_update(source_scope, changed)?;
            return Ok(pending(CodeReferenceSearchRebuildStage::Discover, next));
        }
        Cursor::Rows { low, high, .. } => {
            if position(low, progress.discovered_group_count - 1)? != high {
                return Err(REFERENCE_GROUPS.invalid());
            }
            Some(low)
        }
        Cursor::Keys => None,
    };
    // On the first attempt the discovery planner checked the final
    // reference. After a saved probe, check it again before dropping the
    // discovery cursor. A terminal probe has no next anchor to charge.
    if let (Some(_), Some(first), Some(id)) = (
        &progress.build_cursor_group_id,
        progress.cleanup_cursor_rowid,
        progress.discovery_cursor_reference_id.as_deref(),
    ) {
        verify_endpoint(
            transaction,
            source_scope,
            REFERENCES,
            first,
            progress.discovered_reference_count,
            id,
        )?;
    }
    // The integer is already covered by the fixed progress row allowance.
    // Keep the exact last group ID in build_cursor_group_id on every page.
    let changed = transaction.execute(
        "UPDATE code_repository_reference_search_progress
         SET stage = 'build', completed_page_ordinal = 0,
             cleanup_cursor_rowid = ?6, cleanup_cursor_record_id = NULL,
             discovery_cursor_reference_id = NULL, build_cursor_group_id = NULL, build_total_count = ?3
         WHERE source_scope = ?1 AND stage = 'discover'
           AND completed_page_ordinal = ?2 AND discovered_group_count = ?3
           AND discovered_reference_count = expected_reference_count
           AND cleanup_cursor_rowid IS ?4 AND cleanup_cursor_record_id IS ?5
           AND build_cursor_group_id IS ?7 AND discovery_cursor_reference_id IS ?8",
        params![source_scope, progress.completed_page_ordinal, progress.discovered_group_count,
            progress.cleanup_cursor_rowid, progress.cleanup_cursor_record_id, low,
            progress.build_cursor_group_id, progress.discovery_cursor_reference_id],
    )?;
    require_single_progress_update(source_scope, changed)?;
    Ok(pending(CodeReferenceSearchRebuildStage::Build, 0))
}

pub(super) fn valid_build(progress: &Progress) -> bool {
    progress.cleanup_cursor_record_id.is_none()
        && progress.cleanup_cursor_rowid.is_none_or(|low| {
            eligible(progress)
                && progress.build_total_count >= PROBE_LIMIT
                && progress.build_total_count == progress.discovered_group_count
                && progress.build_total_count <= progress.expected_reference_count
                && position(low, progress.build_total_count - 1).is_ok()
        })
}

#[cfg(test)]
#[path = "order_tests.rs"]
mod tests;
