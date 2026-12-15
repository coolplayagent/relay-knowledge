//! Resolve callers only on paths that actually contain calls. A full cache
//! can be dropped at any time because the symbol snapshot is frozen.

use std::collections::HashMap;

use rusqlite::{OptionalExtension, Statement, Transaction, params};

use crate::{domain::CodeIndexResourceBudget, storage::StorageError};

const MAX_FILES: usize = 512;
const MAX_SYMBOLS: usize = 8_192;
const MAX_BYTES: usize = 4 * 1024 * 1024;

pub(super) struct Caller {
    pub(super) symbol_snapshot_id: String,
    pub(super) name: String,
    start: u32,
    end: u32,
}

impl Caller {
    fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            symbol_snapshot_id: row.get(0)?,
            name: row.get(1)?,
            start: row.get(2)?,
            end: row.get(3)?,
        })
    }
}

struct Window {
    first: u32,
    // The first omitted start is exclusive. Even if a tie straddles the
    // limit we never select from an incomplete set of enclosing symbols.
    until: Option<u32>,
    symbols: Vec<Caller>,
    bytes: usize,
}

impl Window {
    fn contains(&self, byte: u32) -> bool {
        byte >= self.first && self.until.is_none_or(|until| byte < until)
    }
}

pub(super) struct Callers<'a> {
    scope: &'a str,
    list: Statement<'a>,
    enclosing: Statement<'a>,
    by_path: HashMap<String, Window>,
    one: Option<Caller>,
    rows: usize,
    bytes: usize,
    limit: CodeIndexResourceBudget,
}

impl<'a> Callers<'a> {
    pub(super) fn new(
        transaction: &'a Transaction<'_>,
        scope: &'a str,
        budget: CodeIndexResourceBudget,
    ) -> Result<Self, StorageError> {
        let list = transaction.prepare(
            "SELECT symbol_snapshot_id, name, byte_start, byte_end
             FROM code_repository_symbols WHERE source_scope = ?1 AND path = ?2
             AND byte_end > ?3
             ORDER BY byte_start, byte_end DESC, name, rowid LIMIT ?4",
        )?;
        // Use the same tie order as the reverse walk through a cached file.
        // A partial prefix could identify the wrong enclosing declaration.
        let enclosing = transaction.prepare(
            "SELECT symbol_snapshot_id, name, byte_start, byte_end
             FROM code_repository_symbols WHERE source_scope = ?1 AND path = ?2
             AND byte_start <= ?3 AND byte_end > ?3
             ORDER BY byte_start DESC, byte_end ASC, name DESC, rowid DESC LIMIT 1",
        )?;
        Ok(Self {
            scope,
            list,
            enclosing,
            by_path: HashMap::new(),
            one: None,
            rows: 0,
            bytes: 0,
            limit: CodeIndexResourceBudget {
                max_files_per_batch: budget.max_files_per_batch.min(MAX_FILES),
                max_rows_per_batch: budget.max_rows_per_batch.min(MAX_SYMBOLS),
                max_bytes_per_batch: budget.max_bytes_per_batch.min(MAX_BYTES),
            },
        })
    }

    pub(super) fn at(&mut self, path: &str, byte: u32) -> Result<Option<&Caller>, StorageError> {
        if path.len() <= self.limit.max_bytes_per_batch {
            if !self
                .by_path
                .get(path)
                .is_some_and(|window| window.contains(byte))
            {
                self.load(path, byte)?;
            }
            if let Some(window) = self.by_path.get(path) {
                let symbols = &window.symbols;
                let end = symbols.partition_point(|symbol| symbol.start <= byte);
                return Ok(symbols[..end].iter().rev().find(|symbol| symbol.end > byte));
            }
        }
        // A path or the set enclosing this single position exceeds the
        // cache budget. Resolve one exact owner instead of truncating it.
        self.one = self
            .enclosing
            .query_row(params![self.scope, path, byte], Caller::read)
            .optional()?;
        Ok(self.one.as_ref())
    }

    fn load(&mut self, path: &str, byte: u32) -> Result<(), StorageError> {
        let window = if let Some(previous) = self.by_path.remove(path) {
            self.rows -= previous.symbols.len();
            self.bytes -= previous.bytes;
            self.read_window(path, byte)?
        } else {
            // Cache the whole file when it fits, even on out-of-order input.
            let head = self.read_window(path, 0)?;
            if head.contains(byte) || byte == 0 {
                head
            } else {
                drop(head);
                self.read_window(path, byte)?
            }
        };
        if !window.contains(byte) {
            return Ok(());
        }
        if self.by_path.len() >= self.limit.max_files_per_batch
            || self.rows + window.symbols.len() > self.limit.max_rows_per_batch
            || self.bytes.saturating_add(window.bytes) > self.limit.max_bytes_per_batch
        {
            self.by_path.clear();
            self.rows = 0;
            self.bytes = 0;
        }
        self.rows += window.symbols.len();
        self.bytes += window.bytes;
        self.by_path.insert(path.to_owned(), window);
        Ok(())
    }

    fn read_window(&mut self, path: &str, first: u32) -> Result<Window, StorageError> {
        let mut window = Window {
            first,
            until: None,
            symbols: Vec::new(),
            bytes: path.len(),
        };
        let mut rows = self.list.query(params![
            self.scope,
            path,
            first,
            self.limit.max_rows_per_batch + 1,
        ])?;
        while let Some(row) = rows.next()? {
            let bytes = window
                .bytes
                .saturating_add(size_of::<Caller>())
                .saturating_add(
                    row.get_ref(0)?
                        .as_bytes()
                        .map_err(rusqlite::Error::from)?
                        .len(),
                )
                .saturating_add(
                    row.get_ref(1)?
                        .as_bytes()
                        .map_err(rusqlite::Error::from)?
                        .len(),
                );
            if window.symbols.len() == self.limit.max_rows_per_batch
                || bytes > self.limit.max_bytes_per_batch
            {
                window.until = Some(row.get(2)?);
                break;
            }
            window.bytes = bytes;
            window.symbols.push(Caller::read(row)?);
        }
        Ok(window)
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
