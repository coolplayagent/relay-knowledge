//! Bounded proof of a consecutive rowid interval in a frozen scope.
//! The caller persists each probe under its own lease, budget and checkpoint.
//! Only indexed owner keys and integer positions are read before admission.

use rusqlite::{Transaction, params};
use serde::{Deserialize, Serialize};

use crate::{identity::StableHasher64, storage::StorageError};

const MAX_KEY_BYTES: usize = 4096;
// Leave room for a lookahead, the previous anchor and the next anchor.
pub(super) const PROBE_LIMIT: usize = 32_768;
pub(super) const PROBE_ROWS: usize = PROBE_LIMIT - 3;
pub(super) const PROBE_BYTES: usize = (PROBE_ROWS + 1) * 8 + 2 * MAX_KEY_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Source {
    pub(super) table: &'static str,
    pub(super) key: &'static str,
}

pub(super) struct Anchor {
    key: String,
    tie: Option<String>,
    pub(super) digest: u64,
}

pub(super) const SEARCH: Source = Source {
    table: "code_repository_search_metadata",
    key: "document_kind, record_id",
};

pub(super) const REFERENCES: Source = Source {
    table: "code_repository_references",
    key: "reference_id",
};

pub(super) const REFERENCE_GROUPS: Source = Source {
    table: "code_repository_reference_search_groups",
    key: "group_id",
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) enum Cursor {
    Probe {
        low: i64,
        high: i64,
        count: usize,
        after: i64,
        anchor: u64,
    },
    Rows {
        low: i64,
        high: i64,
        anchor: Option<u64>,
    },
    Keys,
}

impl Source {
    pub(super) fn probe(
        self,
        tx: &Transaction<'_>,
        scope: &str,
        cursor: Option<Cursor>,
    ) -> Result<Cursor, StorageError> {
        let (mut low, mut high, mut count, after) = match cursor {
            Some(Cursor::Probe {
                low,
                high,
                count,
                after,
                anchor,
            }) => {
                let position = self.anchor(tx, scope, after)?;
                if count == 0
                    || count % PROBE_ROWS != 0
                    || !(low..=high).contains(&after)
                    || position.digest != anchor
                {
                    return Err(self.invalid());
                }
                (low, high, count, Some(position))
            }
            None => (i64::MAX, i64::MIN, 0, None),
            _ => return Err(self.invalid()),
        };
        // Return only integers from the scope index. Long logical keys or
        // metadata whose search_rowid is not its rowid retain the logical
        // reader, with its original exact byte admission.
        let Self { table, key } = self;
        let eligible = if self == SEARCH {
            "search_rowid = rowid AND octet_length(document_kind) + octet_length(record_id) <= ?3"
                .to_owned()
        } else {
            format!("octet_length({key}) <= ?3")
        };
        // A tuple subquery makes SQLite seek to just the document kind
        // and rescan all preceding IDs of that kind. Bind both parts so the
        // covering index seeks directly to the next composite key.
        let continuation = match &after {
            Some(anchor) if anchor.tie.is_some() => format!("AND ({key}) > (?4, ?5)"),
            Some(_) => format!("AND {key} > ?4"),
            None => String::new(),
        };
        let mut statement = tx.prepare_cached(&format!(
            "SELECT CASE WHEN {eligible} THEN rowid END
             FROM {table} WHERE source_scope = ?1 {continuation} ORDER BY {key} LIMIT ?2"
        ))?;
        let limit = PROBE_ROWS + 1;
        let mut rows = match after {
            Some(Anchor {
                key,
                tie: Some(tie),
                ..
            }) => statement.query(params![scope, limit, MAX_KEY_BYTES, key, tie])?,
            Some(anchor) => statement.query(params![scope, limit, MAX_KEY_BYTES, anchor.key])?,
            None => statement.query(params![scope, limit, MAX_KEY_BYTES])?,
        };
        let mut endpoint = None;
        let mut visited = 0;
        while let Some(row) = rows.next()? {
            let Some(id) = row.get::<_, Option<i64>>(0)? else {
                return Ok(Cursor::Keys);
            };
            if visited == PROBE_ROWS {
                let after = endpoint.ok_or_else(|| self.invalid())?;
                return Ok(Cursor::Probe {
                    low,
                    high,
                    count,
                    after,
                    anchor: self.anchor(tx, scope, after)?.digest,
                });
            }
            count = count.checked_add(1).ok_or_else(|| self.invalid())?;
            low = low.min(id);
            high = high.max(id);
            endpoint = Some(id);
            visited += 1;
        }
        if count > 0
            && high
                .checked_sub(low)
                .is_some_and(|n| usize::try_from(n) == Ok(count - 1))
        {
            Ok(Cursor::Rows {
                low,
                high,
                anchor: None,
            })
        } else {
            Ok(Cursor::Keys)
        }
    }

    pub(super) fn anchor(
        self,
        tx: &Transaction<'_>,
        scope: &str,
        rowid: i64,
    ) -> Result<Anchor, StorageError> {
        let Self { table, key } = self;
        let owner = if self == SEARCH {
            "AND fact.search_rowid = fact.rowid
             AND EXISTS (SELECT 1 FROM code_repository_search s
             WHERE s.rowid = fact.search_rowid AND s.source_scope = fact.source_scope
               AND s.document_kind = fact.document_kind AND s.record_id = fact.record_id
               AND s.path = fact.path)"
        } else {
            ""
        };
        let mut statement = tx.prepare_cached(&format!(
            "SELECT {key} FROM {table} fact WHERE fact.rowid = ?1 AND fact.source_scope = ?2 {owner}"
        ))?;
        let mut rows = statement.query(params![rowid, scope])?;
        let row = rows.next()?.ok_or_else(|| self.invalid())?;
        let mut hash = StableHasher64::new();
        hash.update(&rowid.to_le_bytes());
        let mut bytes = 0;
        let mut read_key = |column: usize| -> Result<String, StorageError> {
            let value = row
                .get_ref(column)?
                .as_str()
                .map_err(rusqlite::Error::from)?;
            bytes += value.len();
            if bytes > MAX_KEY_BYTES {
                return Err(self.invalid());
            }
            hash.update(&(value.len() as u64).to_le_bytes());
            hash.update(value.as_bytes());
            Ok(value.to_owned())
        };
        Ok(Anchor {
            key: read_key(0)?,
            tie: (self == SEARCH).then(|| read_key(1)).transpose()?,
            digest: hash.finish(),
        })
    }

    pub(super) fn invalid(self) -> StorageError {
        StorageError::Invariant(format!(
            "code index {} rowid window lost its exact owner",
            self.table
        ))
    }
}
