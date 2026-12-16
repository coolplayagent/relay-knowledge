//! Read a dense, immutable scope in storage order. A bounded walk of the
//! covering scope key proves density before the first payload page. Every
//! step, including a proof-only step, uses the normal fenced checkpoint CAS.

use rusqlite::Transaction;

use super::{
    CloneIdentity, MAX_SOURCE_ROWS_PER_PAGE, PAGE_FIXED_MUTATION_ROWS, clone_capacity_error,
    page_control_bytes,
    progress::{self, CloneProgress},
    require_page_budget, table_at,
};
use crate::{
    domain::CodeIncrementalClonePhase,
    storage::{
        StorageError,
        sqlite::code::{
            scope_rows::{self, Cursor, PROBE_BYTES, SEARCH, Source},
            snapshot::scope_tables::CodeScopeCursor,
        },
    },
};

const MARKER: &str = "rowid-v1:";
// Allow the first proof to grow both durable records (encoded cursor,
// marker, checkpoint digest and page ordinal). Check actual costs on CAS.
const PROBE_CONTROL_RESERVE: usize = 1024;
// Large excerpts and chunk bodies are especially expensive to fetch in
// hashed ID order. Keep symbols in logical order: the enclosing-symbol
// resolver uses insertion order to break otherwise identical ties.
pub(super) const FACT_TABLES: [&str; 5] = [
    scope_rows::REFERENCES.table,
    "code_repository_calls",
    scope_rows::REFERENCE_GROUPS.table,
    "code_repository_feature_flags",
    "code_repository_chunks",
];
const _: () = assert!(scope_rows::PROBE_LIMIT == MAX_SOURCE_ROWS_PER_PAGE);

pub(super) struct Input {
    pub(super) progress: CloneProgress,
    pub(super) window: Option<Window>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Window {
    source: Source,
    low: i64,
    pub(super) first: i64,
    last: i64,
}

/// None means that this step committed a proof page. For a sparse source,
/// only the read position is reset. The CAS still compares the original row.
pub(super) fn prepare(
    tx: &Transaction<'_>,
    current: &CloneProgress,
    identity: &CloneIdentity,
    now_ms: u64,
) -> Result<Option<Input>, StorageError> {
    let mut input = Input {
        progress: current.clone(),
        window: None,
    };
    let source = if current.typed_phase()? == CodeIncrementalClonePhase::Search {
        SEARCH
    } else {
        let Some(table) = table_at(current.table_ordinal) else {
            return Err(StorageError::Invariant(
                "invalid incremental clone table".to_owned(),
            ));
        };
        let CodeScopeCursor::Key(key) = table.cursor else {
            return Ok(Some(input));
        };
        if !FACT_TABLES.contains(&table.table) {
            return Ok(Some(input));
        }
        Source {
            table: table.table,
            key,
        }
    };
    let value = match (
        current.cursor_key.as_deref(),
        current.cursor_tiebreaker.as_deref(),
    ) {
        (None, None) if current.scanned_table_rows == 0 => {
            if current.page_row_limit < MAX_SOURCE_ROWS_PER_PAGE + PAGE_FIXED_MUTATION_ROWS
                || current.base_source_fact_row_upper_bound < MAX_SOURCE_ROWS_PER_PAGE
                || current
                    .page_byte_limit
                    .saturating_sub(page_control_bytes(current, identity)?)
                    < PROBE_BYTES + PROBE_CONTROL_RESERVE
            {
                return Ok(Some(input));
            }
            None
        }
        (Some(_), Some(_)) if source == SEARCH => return Ok(Some(input)),
        (Some(_), None) if source != SEARCH => return Ok(Some(input)),
        (Some(key), None) if source == SEARCH => {
            Some(key.strip_prefix(MARKER).ok_or_else(|| source.invalid())?)
        }
        (Some(key), Some(MARKER)) if source != SEARCH => Some(key),
        _ => return Err(source.invalid()),
    };
    let cursor = value
        .map(serde_json::from_str::<Cursor>)
        .transpose()
        .map_err(|_| source.invalid())?;
    match cursor {
        Some(Cursor::Rows { low, high, anchor }) => {
            let seen = i64::try_from(current.scanned_table_rows).map_err(|_| source.invalid())?;
            let first = low.checked_add(seen).ok_or_else(|| source.invalid())?;
            if first > high || anchor.is_some() != (seen > 0) {
                return Err(source.invalid());
            }
            if let Some(expected) = anchor {
                if source.anchor(tx, &current.base_scope, first - 1)?.digest != expected {
                    return Err(source.invalid());
                }
            }
            input.window = Some(Window {
                source,
                low,
                first,
                last: high,
            });
        }
        _ if current.scanned_table_rows != 0 => return Err(source.invalid()),
        Some(Cursor::Keys) => {
            input.progress.cursor_key = None;
            input.progress.cursor_tiebreaker = None;
        }
        probe => {
            let next_cursor = source.probe(tx, &current.base_scope, probe)?;
            let mut next = input.progress;
            next.completed_page_ordinal = next
                .completed_page_ordinal
                .checked_add(1)
                .ok_or_else(|| clone_capacity_error(&current.source_scope))?;
            store(source, &mut next, next_cursor)?;
            require_page_budget(&next, identity, MAX_SOURCE_ROWS_PER_PAGE, PROBE_BYTES, 1, 1)?;
            progress::compare_and_store(tx, current, &next, now_ms)?;
            return Ok(None);
        }
    }
    Ok(Some(input))
}

// Deliberately use the opposite cursor arity: a pair for single-key facts
// and a single key for search. Older workers must reject a rowid cursor.
// The checkpoint digest covers the marker, bounds and exact owner digest.
fn store(source: Source, next: &mut CloneProgress, cursor: Cursor) -> Result<(), StorageError> {
    let mut key = serde_json::to_string(&cursor).map_err(|_| source.invalid())?;
    if source == SEARCH {
        key.insert_str(0, MARKER);
        next.cursor_tiebreaker = None;
    } else {
        next.cursor_tiebreaker = Some(MARKER.to_owned());
    }
    next.cursor_key = Some(key);
    Ok(())
}

impl Window {
    /// Bound even a damaged interval before SQLite can walk unrelated rows.
    pub(super) fn end(self, limit: i64) -> i64 {
        self.first.saturating_add(limit - 1).min(self.last)
    }

    fn continuation(
        self,
        tx: &Transaction<'_>,
        current: &CloneProgress,
        last: i64,
    ) -> Result<Cursor, StorageError> {
        Ok(Cursor::Rows {
            low: self.low,
            high: self.last,
            anchor: Some(self.source.anchor(tx, &current.base_scope, last)?.digest),
        })
    }

    pub(super) fn cursor_bytes(
        self,
        tx: &Transaction<'_>,
        current: &CloneProgress,
        rowid: i64,
    ) -> Result<usize, StorageError> {
        let cursor = self.continuation(tx, current, rowid)?;
        let encoded = serde_json::to_string(&cursor).map_err(|_| self.source.invalid())?;
        Ok(encoded.len() + MARKER.len())
    }

    pub(super) fn finish(
        self,
        tx: &Transaction<'_>,
        next: &mut CloneProgress,
        count: usize,
        last_rowid: Option<i64>,
        more: bool,
    ) -> Result<(), StorageError> {
        let last = last_rowid.ok_or_else(|| self.source.invalid())?;
        let expected = i64::try_from(count).map_err(|_| self.source.invalid())?;
        if expected == 0
            || last.checked_sub(self.first) != Some(expected - 1)
            || last > self.last
            || more != (last < self.last)
        {
            return Err(self.source.invalid());
        }
        if more {
            store(self.source, next, self.continuation(tx, next, last)?)?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "row_order_tests.rs"]
mod tests;
