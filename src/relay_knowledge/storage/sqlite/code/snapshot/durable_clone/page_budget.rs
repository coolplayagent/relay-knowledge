//! Select the longest prefix whose data and next checkpoint fit together.

use crate::storage::StorageError;

use super::{
    CloneIdentity, MAX_SOURCE_ROWS_PER_PAGE, PAGE_FIXED_MUTATION_ROWS, clone_capacity_error,
    page_control_bytes, progress::CloneProgress,
};

pub(super) struct PageBudget<'a> {
    pub(super) row_limit: usize,
    scope: &'a str,
    scanned_before: usize,
    byte_multiplier: usize,
    continuation: usize,
    terminal: usize,
}

pub(super) struct MeasuredRow {
    pub(super) rowid: i64,
    pub(super) bytes: usize,
    pub(super) excluded: bool,
    /// Occurrences for a group, or one for a reference search owner.
    pub(super) references: usize,
}

#[derive(Default, Clone, Copy)]
pub(super) struct Prefix {
    pub(super) row_count: usize,
    pub(super) bytes: usize,
    pub(super) last_rowid: Option<i64>,
    pub(super) excluded_count: usize,
    pub(super) references: usize,
    pub(super) reference_bounds: Option<(i64, i64)>,
    pub(super) has_more: bool,
}

impl<'a> PageBudget<'a> {
    pub(super) fn new(
        current: &'a CloneProgress,
        identity: &CloneIdentity,
        row_multiplier: usize,
        byte_multiplier: usize,
    ) -> Result<Self, StorageError> {
        let row_limit = (current
            .page_row_limit
            .saturating_sub(PAGE_FIXED_MUTATION_ROWS)
            / row_multiplier)
            .min(MAX_SOURCE_ROWS_PER_PAGE);
        // A continuation always has a fixed-width cursor digest. Measure
        // the new page ordinal, one decimal digit for the scanned count and
        // an empty key. Add the actual key bytes and extra digits below.
        let mut next = current.clone();
        next.completed_page_ordinal = current
            .completed_page_ordinal
            .checked_add(1)
            .ok_or_else(|| clone_capacity_error(&current.source_scope))?;
        next.scanned_total_rows = 0;
        next.cursor_key = Some(String::new());
        next.cursor_tiebreaker = None;
        let continuation = current
            .page_byte_limit
            .saturating_sub(page_control_bytes(&next, identity)?);
        next.finish_source()?;
        let terminal = current
            .page_byte_limit
            .saturating_sub(page_control_bytes(&next, identity)?);
        if row_limit == 0 || continuation.max(terminal) < byte_multiplier {
            return Err(clone_capacity_error(&current.source_scope));
        }
        Ok(Self {
            row_limit,
            scope: &current.source_scope,
            scanned_before: current.scanned_total_rows,
            byte_multiplier,
            continuation,
            terminal,
        })
    }

    /// Keep two constant-size summaries. A long last key can preclude a
    /// continuation even when the following key or the cursorless end fits.
    /// Only look up exact keys near the limit. Both source queries charge
    /// every cursor column in the measured row, including both parts of pairs.
    pub(super) fn select(
        &self,
        rows: &mut rusqlite::Rows<'_>,
        measure: impl Fn(&rusqlite::Row<'_>) -> Result<MeasuredRow, StorageError>,
        cursor_bytes: impl Fn(i64) -> Result<usize, StorageError>,
    ) -> Result<Prefix, StorageError> {
        let overflow = || clone_capacity_error(self.scope);
        let mut seen = Prefix::default();
        let mut admitted = Prefix::default();
        let mut fits_end = true;
        loop {
            let Some(source) = rows.next()? else {
                if fits_end {
                    return Ok(seen);
                }
                break;
            };
            let row = measure(source)?;
            if seen.row_count == self.row_limit {
                break;
            }
            let count = seen.row_count + 1;
            let total = self
                .scanned_before
                .checked_add(count)
                .ok_or_else(overflow)?;
            let bytes = seen.bytes.checked_add(row.bytes).ok_or_else(overflow)?;
            let cost = bytes
                .checked_mul(self.byte_multiplier)
                .and_then(|n| n.checked_add(total.ilog10() as usize))
                .ok_or_else(overflow)?;
            if cost > self.continuation.max(self.terminal) {
                break;
            }
            seen.row_count = count;
            seen.bytes = bytes;
            seen.last_rowid = Some(row.rowid);
            seen.excluded_count += usize::from(row.excluded);
            if row.references != 0 {
                seen.references = seen
                    .references
                    .checked_add(row.references)
                    .ok_or_else(overflow)?;
                let bounds = seen.reference_bounds.get_or_insert((row.rowid, row.rowid));
                bounds.1 = row.rowid;
            }
            fits_end = cost <= self.terminal;
            let Some(room) = self.continuation.checked_sub(cost) else {
                continue;
            };
            if room >= row.bytes || room >= cursor_bytes(row.rowid)? {
                admitted = seen;
            }
        }
        if admitted.row_count == 0 {
            return Err(overflow());
        }
        admitted.has_more = true;
        Ok(admitted)
    }
}
