//! Code search-document persistence, cleanup, and identifier expansion.

use std::sync::OnceLock;

use rusqlite::{limits::Limit, params, params_from_iter, types::Value};

use crate::storage::StorageError;

pub(crate) struct SearchDocumentInserter<'transaction> {
    transaction: &'transaction rusqlite::Transaction<'transaction>,
    document_batch_size: usize,
    documents: Vec<PendingSearchDocument>,
    content: String,
    symbol_terms: IdentifierTerms,
}

struct PendingSearchDocument {
    source_scope: String,
    document_kind: String,
    record_id: String,
    path: String,
    language_id: String,
    content: String,
}

const SEARCH_DOCUMENT_INSERT_BATCH_SIZE: usize = 1_024;
const SEARCH_DOCUMENT_COLUMN_COUNT: usize = 6;
const SEARCH_DOCUMENT_INSERT_BIND_COUNT: usize =
    SEARCH_DOCUMENT_INSERT_BATCH_SIZE * SEARCH_DOCUMENT_COLUMN_COUNT;
const SEARCH_DOCUMENT_INSERT_ROW: &str = "(?, ?, ?, ?, ?, ?)";
const SEARCH_DOCUMENT_ROW_STORAGE_OVERHEAD_BYTES: usize = 32;
static SEARCH_DOCUMENT_INSERT_FULL_SQL: OnceLock<String> = OnceLock::new();
const _: () = assert!(SEARCH_DOCUMENT_INSERT_BIND_COUNT == 6_144);
const SEARCH_DOCUMENT_INTERVAL_COUNT_SQL: &str = "
    SELECT count(*)
    FROM code_repository_search
    WHERE rowid > ?1 AND rowid <= ?2
";
const SEARCH_DOCUMENT_ROWID_HEADROOM_SQL: &str = "
    SELECT EXISTS (
        SELECT 1
        FROM code_repository_search
        WHERE rowid > ?1
    )
";
const SEARCH_DOCUMENT_METADATA_INSERT_SQL: &str = "
    INSERT INTO code_repository_search_metadata (
        source_scope, document_kind, record_id, path, search_rowid
    )
    SELECT source_scope, document_kind, record_id, path, rowid
    FROM code_repository_search
    WHERE rowid > ?1 AND rowid <= ?2
";

/// Requires an FTS row to be owned by the exact indexed metadata identity.
///
/// Every production FTS `MATCH` statement uses the canonical virtual-table name, so one shared
/// correlated predicate keeps legacy or imported unowned rows outside every serving surface.
pub(in crate::storage::sqlite::code) const EXACT_SEARCH_OWNER_PREDICATE_SQL: &str = "
AND EXISTS (
    SELECT 1
    FROM code_repository_search_metadata exact_search_owner
    WHERE exact_search_owner.search_rowid = code_repository_search.rowid
      AND exact_search_owner.source_scope = code_repository_search.source_scope
      AND exact_search_owner.document_kind = code_repository_search.document_kind
      AND exact_search_owner.record_id = code_repository_search.record_id
      AND exact_search_owner.path = code_repository_search.path
)";

impl<'transaction> SearchDocumentInserter<'transaction> {
    pub(crate) fn new(
        transaction: &'transaction rusqlite::Transaction<'_>,
    ) -> Result<Self, StorageError> {
        let variable_limit = usize::try_from(
            transaction.limit(Limit::SQLITE_LIMIT_VARIABLE_NUMBER),
        )
        .map_err(|_| {
            StorageError::Invariant(
                "SQLite reported a negative variable limit for search-document persistence"
                    .to_owned(),
            )
        })?;
        let rows_within_variable_limit = variable_limit / SEARCH_DOCUMENT_COLUMN_COUNT;
        if rows_within_variable_limit == 0 {
            return Err(StorageError::Invariant(format!(
                "SQLite variable limit {variable_limit} cannot admit one {SEARCH_DOCUMENT_COLUMN_COUNT}-column search-document row"
            )));
        }
        let document_batch_size = SEARCH_DOCUMENT_INSERT_BATCH_SIZE.min(rows_within_variable_limit);
        Ok(Self {
            transaction,
            document_batch_size,
            documents: Vec::with_capacity(document_batch_size),
            content: String::new(),
            symbol_terms: IdentifierTerms::default(),
        })
    }

    pub(crate) fn insert<'a>(
        &mut self,
        source_scope: &str,
        document_kind: &str,
        record_id: &str,
        path: &str,
        language_id: &str,
        fields: impl IntoIterator<Item = &'a str>,
    ) -> Result<(), StorageError> {
        search_document_content_into(
            &mut self.content,
            &mut self.symbol_terms,
            document_kind,
            fields,
        );
        self.documents.push(PendingSearchDocument {
            source_scope: source_scope.to_owned(),
            document_kind: document_kind.to_owned(),
            record_id: record_id.to_owned(),
            path: path.to_owned(),
            language_id: language_id.to_owned(),
            content: std::mem::take(&mut self.content),
        });
        if self.documents.len() == self.document_batch_size {
            self.flush()?;
        }

        Ok(())
    }

    pub(crate) fn finish(mut self) -> Result<(), StorageError> {
        self.flush()
    }

    fn flush(&mut self) -> Result<(), StorageError> {
        if self.documents.is_empty() {
            return Ok(());
        }
        let pending_document_count = self.documents.len();
        require_consecutive_search_rowids(self.transaction, pending_document_count)?;
        let mut values = Vec::with_capacity(self.documents.len() * SEARCH_DOCUMENT_COLUMN_COUNT);
        for document in &self.documents {
            values.extend([
                document.source_scope.as_str(),
                document.document_kind.as_str(),
                document.record_id.as_str(),
                document.path.as_str(),
                document.language_id.as_str(),
                document.content.as_str(),
            ]);
        }
        let inserted_search_document_count = if pending_document_count == self.document_batch_size {
            if self.document_batch_size == SEARCH_DOCUMENT_INSERT_BATCH_SIZE {
                let sql = SEARCH_DOCUMENT_INSERT_FULL_SQL
                    .get_or_init(|| search_document_insert_sql(SEARCH_DOCUMENT_INSERT_BATCH_SIZE));
                let mut statement = self.transaction.prepare_cached(sql)?;
                statement.execute(params_from_iter(values))?
            } else {
                let sql = search_document_insert_sql(self.document_batch_size);
                let mut statement = self.transaction.prepare_cached(&sql)?;
                statement.execute(params_from_iter(values))?
            }
        } else {
            let sql = search_document_insert_sql(pending_document_count);
            let mut statement = self.transaction.prepare(&sql)?;
            statement.execute(params_from_iter(values))?
        };
        persist_search_metadata(
            self.transaction,
            pending_document_count,
            inserted_search_document_count,
        )?;
        self.documents.clear();

        Ok(())
    }
}

/// Own exactly the rows produced by the immediately preceding FTS insert.
/// The caller must check consecutive rowid allocation before the insert and
/// must not run another insert before this reads the last allocated rowid.
pub(in crate::storage::sqlite::code) fn persist_search_metadata(
    transaction: &rusqlite::Transaction<'_>,
    pending_document_count: usize,
    inserted_search_document_count: usize,
) -> Result<(), StorageError> {
    let pending_document_count_i64 = i64::try_from(pending_document_count).map_err(|_| {
        StorageError::Invariant(format!(
            "search-document batch size {pending_document_count} does not fit in a SQLite row count"
        ))
    })?;
    if inserted_search_document_count != pending_document_count {
        return Err(StorageError::Invariant(format!(
            "search-document FTS insert affected {inserted_search_document_count} rows for {pending_document_count} pending documents"
        )));
    }
    let last_search_rowid = transaction.last_insert_rowid();
    let first_exclusive_search_rowid = last_search_rowid
            .checked_sub(pending_document_count_i64)
            .ok_or_else(|| {
                StorageError::Invariant(format!(
                    "search-document rowid interval underflows before {last_search_rowid} for {pending_document_count} pending documents"
                ))
            })?;
    let interval_document_count = {
        let mut statement = transaction.prepare_cached(SEARCH_DOCUMENT_INTERVAL_COUNT_SQL)?;
        statement.query_row(
            params![first_exclusive_search_rowid, last_search_rowid],
            |row| row.get::<_, i64>(0),
        )?
    };
    if interval_document_count != pending_document_count_i64 {
        return Err(StorageError::Invariant(format!(
            "search-document FTS rowid interval ({first_exclusive_search_rowid}, {last_search_rowid}] contains {interval_document_count} rows for {pending_document_count} pending documents"
        )));
    }
    let inserted_metadata_count = {
        let mut statement = transaction.prepare_cached(SEARCH_DOCUMENT_METADATA_INSERT_SQL)?;
        statement.execute(params![first_exclusive_search_rowid, last_search_rowid])?
    };
    if inserted_metadata_count != pending_document_count {
        return Err(StorageError::Invariant(format!(
            "search-document metadata insert affected {inserted_metadata_count} rows for {pending_document_count} pending documents"
        )));
    }

    Ok(())
}

/// Reserve enough consecutive rowids for the entire bounded insert.
///
/// Normal-content FTS5 allocates through its content table. If an early row of
/// this batch reaches i64::MAX, SQLite can allocate a random rowid for the
/// next one. Probe the upper range once in the same transaction as the insert.
pub(in crate::storage::sqlite::code) fn require_consecutive_search_rowids(
    transaction: &rusqlite::Transaction<'_>,
    count: usize,
) -> Result<(), StorageError> {
    let needed = i64::try_from(count).map_err(|_| {
        StorageError::Invariant(format!(
            "search-document batch size {count} exceeds SQLite rowid capacity"
        ))
    })?;
    let mut probe = transaction.prepare_cached(SEARCH_DOCUMENT_ROWID_HEADROOM_SQL)?;
    if probe.query_row([i64::MAX - needed], |row| row.get::<_, bool>(0))? {
        return Err(StorageError::Invariant(format!(
            "code search FTS has insufficient space for {count} consecutive rows through the maximum SQLite rowid"
        )));
    }
    Ok(())
}

fn search_document_insert_sql(row_count: usize) -> String {
    let placeholders = std::iter::repeat_n(SEARCH_DOCUMENT_INSERT_ROW, row_count)
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "
        INSERT INTO code_repository_search (
            source_scope, document_kind, record_id, path, language_id, content
        )
        VALUES {placeholders}
        "
    )
}

pub(super) fn delete_search_documents_for_scope(
    transaction: &rusqlite::Transaction<'_>,
    source_scope: &str,
) -> Result<(), StorageError> {
    transaction.execute(
        "
        DELETE FROM code_repository_search
        WHERE rowid IN (
            SELECT search_rowid
            FROM code_repository_search_metadata
            WHERE source_scope = ?1
        )
        ",
        params![source_scope],
    )?;
    transaction.execute(
        "DELETE FROM code_repository_search_metadata WHERE source_scope = ?1",
        params![source_scope],
    )?;
    transaction.execute(
        "DELETE FROM code_repository_search WHERE source_scope = ?1",
        params![source_scope],
    )?;

    Ok(())
}

pub(super) fn delete_search_documents_for_kind(
    transaction: &rusqlite::Transaction<'_>,
    source_scope: &str,
    document_kind: &str,
) -> Result<(), StorageError> {
    transaction.execute(
        "
        DELETE FROM code_repository_search
        WHERE rowid IN (
            SELECT search_rowid
            FROM code_repository_search_metadata
            WHERE source_scope = ?1 AND document_kind = ?2
        )
        ",
        params![source_scope, document_kind],
    )?;
    transaction.execute(
        "
        DELETE FROM code_repository_search_metadata
        WHERE source_scope = ?1 AND document_kind = ?2
        ",
        params![source_scope, document_kind],
    )?;

    Ok(())
}

pub(super) fn delete_search_documents_for_paths<'path>(
    transaction: &rusqlite::Transaction<'_>,
    source_scope: &str,
    paths: impl IntoIterator<Item = &'path str>,
) -> Result<(), StorageError> {
    let mut paths = paths.into_iter().collect::<Vec<_>>();
    paths.sort_unstable();
    paths.dedup();
    if paths.is_empty() {
        return Ok(());
    }
    for path_chunk in paths.chunks(500) {
        let placeholders = std::iter::repeat_n("?", path_chunk.len())
            .collect::<Vec<_>>()
            .join(", ");
        let mut values = Vec::with_capacity(path_chunk.len() + 1);
        values.push(Value::Text(source_scope.to_owned()));
        values.extend(
            path_chunk
                .iter()
                .map(|path| Value::Text((*path).to_owned())),
        );
        transaction.execute(
            &format!(
                "
                DELETE FROM code_repository_search
                WHERE rowid IN (
                    SELECT search_rowid
                    FROM code_repository_search_metadata
                    WHERE source_scope = ? AND path IN ({placeholders})
                )
                "
            ),
            params_from_iter(values.clone()),
        )?;
        transaction.execute(
            &format!(
                "
                DELETE FROM code_repository_search_metadata
                WHERE source_scope = ? AND path IN ({placeholders})
                "
            ),
            params_from_iter(values),
        )?;
    }

    Ok(())
}

pub(super) fn insert_search_document<'a>(
    transaction: &rusqlite::Transaction<'_>,
    source_scope: &str,
    document_kind: &str,
    record_id: &str,
    path: &str,
    language_id: &str,
    fields: impl IntoIterator<Item = &'a str>,
) -> Result<(), StorageError> {
    let mut inserter = SearchDocumentInserter::new(transaction)?;
    inserter.insert(
        source_scope,
        document_kind,
        record_id,
        path,
        language_id,
        fields,
    )?;
    inserter.finish()
}

pub(in crate::storage::sqlite::code) fn search_document_content<'a>(
    document_kind: &str,
    fields: impl IntoIterator<Item = &'a str>,
) -> String {
    let mut content = String::new();
    let mut symbol_terms = IdentifierTerms::default();
    search_document_content_into(&mut content, &mut symbol_terms, document_kind, fields);

    content
}

/// Exact UTF-8 text bytes across one FTS row and its metadata owner.
/// Callers separately reserve row/control overhead and numeric columns.
pub(in crate::storage::sqlite::code) fn search_document_text_bytes<'a>(
    source_scope: &str,
    document_kind: &str,
    record_id: &str,
    path: &str,
    language_id: &str,
    fields: impl IntoIterator<Item = &'a str>,
) -> Option<usize> {
    let content = search_document_content(document_kind, fields);
    [
        source_scope.len().checked_mul(2)?,
        document_kind.len().checked_mul(2)?,
        record_id.len().checked_mul(2)?,
        path.len().checked_mul(2)?,
        language_id.len(),
        content.len(),
    ]
    .into_iter()
    .try_fold(0usize, usize::checked_add)
}

/// Text fields persisted by one grouped reference owner across its group, FTS, and metadata rows.
pub(in crate::storage::sqlite::code) struct ReferenceSearchGroupStorage<'value> {
    pub source_scope: &'value str,
    pub group_id: &'value str,
    pub name: &'value str,
    pub reference_kind: &'value str,
    pub path: &'value str,
    pub target_hint: &'value str,
    pub language_id: &'value str,
}

impl ReferenceSearchGroupStorage<'_> {
    /// Returns a conservative byte upper bound for the three authoritative owner rows.
    pub(in crate::storage::sqlite::code) fn persisted_byte_upper_bound(&self) -> Option<usize> {
        let document_kind = "reference";
        let content = search_document_content(
            document_kind,
            [self.name, self.reference_kind, self.target_hint, self.path],
        );
        [
            self.source_scope.len().checked_mul(3)?,
            document_kind.len().checked_mul(2)?,
            self.group_id.len().checked_mul(3)?,
            self.path.len().checked_mul(3)?,
            self.language_id.len().checked_mul(2)?,
            self.name.len(),
            self.reference_kind.len(),
            self.target_hint.len(),
            content.len(),
            SEARCH_DOCUMENT_ROW_STORAGE_OVERHEAD_BYTES.checked_mul(3)?,
            16,
        ]
        .into_iter()
        .try_fold(0usize, usize::checked_add)
    }
}

fn search_document_content_into<'a>(
    content: &mut String,
    symbol_terms: &mut IdentifierTerms,
    document_kind: &str,
    fields: impl IntoIterator<Item = &'a str>,
) {
    content.clear();
    symbol_terms.folded.clear();
    symbol_terms.spans.clear();
    let mut symbol_search_fields = 0usize;
    for field in fields {
        if field.trim().is_empty() {
            continue;
        }
        append_search_field(content, field);
        if search_field_expands_identifier_terms(document_kind, symbol_search_fields) {
            symbol_terms.collect(field);
        }
        symbol_search_fields += 1;
    }

    let IdentifierTerms { folded, spans } = symbol_terms;
    if spans.is_empty() {
        return;
    }
    spans.sort_unstable_by(|a, b| folded[a.clone()].cmp(&folded[b.clone()]));
    spans.dedup_by(|a, b| folded[a.clone()] == folded[b.clone()]);
    for span in spans {
        append_search_field(content, &folded[span.clone()]);
    }
}

fn search_field_expands_identifier_terms(document_kind: &str, field_index: usize) -> bool {
    match document_kind {
        "symbol" => field_index < 2,
        "route" => field_index == 3,
        _ => false,
    }
}

fn append_search_field(content: &mut String, field: &str) {
    let separator_bytes = usize::from(!content.is_empty());
    content.reserve(separator_bytes.saturating_add(field.len()));
    if separator_bytes > 0 {
        content.push(' ');
    }
    content.push_str(field);
}

// The underscore and CamelCase forms can overlap. Store each ASCII token
// once and sort ranges into this per-writer buffer, never owned substrings.
// The original UTF-8 fields above remain unchanged.
#[derive(Default)]
struct IdentifierTerms {
    folded: String,
    spans: Vec<std::ops::Range<usize>>,
}

impl IdentifierTerms {
    fn collect(&mut self, field: &str) {
        for token in field.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
            if token.is_empty() {
                continue;
            }
            // The split guarantees one byte per character. Every offset
            // below is a UTF-8 boundary, even for a mixed-script field.
            let offset = self.folded.len();
            self.folded.push_str(token);
            self.folded[offset..].make_ascii_lowercase();

            let bytes = token.as_bytes();
            let mut segment = 0;
            let mut camel = 0;
            for (i, &byte) in bytes.iter().enumerate() {
                if byte == b'_' {
                    if i > segment {
                        self.spans.push(offset + segment..offset + i);
                    }
                    segment = i + 1;
                } else if byte.is_ascii_uppercase()
                    && i > 0
                    && (bytes[i - 1].is_ascii_lowercase()
                        || bytes[i - 1].is_ascii_digit()
                        || bytes.get(i + 1).is_some_and(u8::is_ascii_lowercase))
                {
                    self.spans.push(offset + camel..offset + i);
                    camel = i;
                }
            }
            let end = self.folded.len();
            // An unsplit token, or a suffix starting at the same boundary,
            // already contributes the final CamelCase term.
            if segment < bytes.len() && segment != camel {
                self.spans.push(offset + segment..end);
            }
            self.spans.push(offset + camel..end);
        }
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod mod_tests;
