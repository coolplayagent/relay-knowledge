//! Scope-local input windows for resolving, materializing and searching calls.
//!
//! Consecutive scopes can follow file insertion order without a sort. A single
//! hole switches to the scope's primary key, never a scan across other scopes.
//! These cursors are valid only in the transaction that proved the bounds.

use rusqlite::{Statement, Transaction, params, types::Value};

use crate::storage::StorageError;

#[cfg(test)]
#[path = "call_pages_tests.rs"]
mod tests;

#[derive(Clone, Copy)]
pub(super) enum CallInput {
    References,
    Calls,
}

enum Cursor {
    Consecutive { next: i64, last: i64 },
    Indexed { after: Option<String> },
    Done,
}

pub(super) struct CallPages<'a> {
    transaction: &'a Transaction<'a>,
    source_scope: &'a str,
    table: &'static str,
    key: &'static str,
    cursor: Cursor,
    limit: usize,
}

pub(super) struct CallPage {
    pub(super) first: Value,
    pub(super) last: Value,
    pub(super) count: usize,
}

impl<'a> CallPages<'a> {
    pub(super) fn new(
        transaction: &'a Transaction<'_>,
        source_scope: &'a str,
        input: CallInput,
        limit: usize,
    ) -> Result<Self, StorageError> {
        let (table, key) = match input {
            CallInput::References => ("code_repository_references", "reference_id"),
            CallInput::Calls => ("code_repository_calls", "call_id"),
        };
        // Count *all* rows in the scope, including non-call references. The
        // covering scope index carries rowid, so no payload needs to be read.
        let cursor = transaction.query_row(
            &format!(
                "SELECT count(*), min(rowid), max(rowid) FROM {table} WHERE source_scope = ?1"
            ),
            [source_scope],
            |row| {
                let count: i64 = row.get(0)?;
                if count == 0 {
                    return Ok(Cursor::Done);
                }
                let next: i64 = row.get(1)?;
                let last: i64 = row.get(2)?;
                Ok(if last.checked_sub(next) == Some(count - 1) {
                    Cursor::Consecutive { next, last }
                } else {
                    Cursor::Indexed { after: None }
                })
            },
        )?;
        if limit == 0 && !matches!(cursor, Cursor::Done) {
            return Err(StorageError::CapacityExceeded(format!(
                "call finalization for scope '{source_scope}' cannot admit one {table} input within its row budget"
            )));
        }
        Ok(Self {
            transaction,
            source_scope,
            table,
            // Keep the plan stable after handing out the last page. Its
            // endpoints can still be bound even when the cursor is done.
            key: if matches!(cursor, Cursor::Consecutive { .. }) {
                "rowid"
            } else {
                key
            },
            cursor,
            limit: limit.min(super::pages::FINALIZATION_PAGE_DOCUMENT_HARD_LIMIT),
        })
    }

    /// Both plans bind the scope and inclusive endpoints in the same order.
    /// Only the fixed projection, joins and filters belonging to this stage
    /// are interpolated. All data, including cursors, stays in parameters.
    pub(super) fn prepare(
        &self,
        projection: &'static str,
        joins: &'static str,
        filter: &'static str,
    ) -> Result<Statement<'a>, StorageError> {
        let (table, key) = (self.table, self.key);
        let index = if key == "rowid" { "NOT INDEXED" } else { "" };
        Ok(self.transaction.prepare(&format!(
            "{projection} FROM {table} fact {index} {joins}
             WHERE fact.source_scope = ?1 AND fact.{key} BETWEEN ?2 AND ?3
             {filter} ORDER BY fact.{key}"
        ))?)
    }

    pub(super) fn next_page(&mut self) -> Result<Option<CallPage>, StorageError> {
        let page = match &self.cursor {
            Cursor::Done => return Ok(None),
            Cursor::Consecutive { next, last } => {
                let first = *next;
                let end = first.saturating_add(self.limit as i64 - 1).min(*last);
                self.cursor = if end == *last {
                    Cursor::Done
                } else {
                    Cursor::Consecutive {
                        next: end + 1,
                        last: *last,
                    }
                };
                CallPage {
                    first: first.into(),
                    last: end.into(),
                    count: (end - first + 1) as usize,
                }
            }
            Cursor::Indexed { after } => {
                let (table, key) = (self.table, self.key);
                let continuation = if after.is_some() {
                    format!("AND {key} > ?3")
                } else {
                    String::new()
                };
                let mut statement = self.transaction.prepare_cached(&format!(
                    "SELECT count(*), min({key}), max({key}) FROM (
                         SELECT {key} FROM {table}
                         WHERE source_scope = ?1 {continuation} ORDER BY {key} LIMIT ?2
                     )"
                ))?;
                let mut rows = match after {
                    Some(previous) => {
                        statement.query(params![self.source_scope, self.limit, previous])?
                    }
                    None => statement.query(params![self.source_scope, self.limit])?,
                };
                let row = rows.next()?.ok_or(rusqlite::Error::QueryReturnedNoRows)?;
                let count: usize = row.get(0)?;
                if count == 0 {
                    self.cursor = Cursor::Done;
                    return Ok(None);
                }
                let last: String = row.get(2)?;
                self.cursor = if count == self.limit {
                    Cursor::Indexed {
                        after: Some(last.clone()),
                    }
                } else {
                    Cursor::Done
                };
                CallPage {
                    first: row.get(1)?,
                    last: last.into(),
                    count,
                }
            }
        };
        Ok(Some(page))
    }
}
