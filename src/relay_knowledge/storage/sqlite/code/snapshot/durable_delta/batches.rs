//! Deterministically partitions an in-memory incremental snapshot into file-owned fact batches.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::{
    domain::{CodeIndexBatch, CodeIndexResourceBudget, CodeIndexSnapshot},
    storage::{CodeIndexPublicationInput, StorageError},
};

// Each searchable fact writes one FTS row and one exact-owner metadata row.
const SEARCH_DOCUMENT_ROW_COUNT: usize = 2;
// Reference finalization can own one grouped fact, FTS row, and metadata row
// for each reference; charging that upper bound keeps grouping conservative.
const REFERENCE_SEARCH_ROW_COUNT: usize = 3;
// One logical durable batch owns the staged-manifest insert plus the checkpoint,
// repository-status, and manifest-publication mutations needed to publish its facts.
const DURABLE_BATCH_CONTROL_ROW_COUNT: usize = 4;
const STAGED_STATE: &str = "staged";
const INDEXING_STATE: &str = "indexing";
const PUBLISHED_STATE: &str = "published";

pub(super) struct DeltaBatchPlan<'a> {
    snapshot: &'a CodeIndexSnapshot,
    last_paths: &'a [String],
    path_ordered: bool,
}

impl<'a> DeltaBatchPlan<'a> {
    pub(super) fn new(
        snapshot: &'a CodeIndexPublicationInput,
        budget: CodeIndexResourceBudget,
    ) -> Result<Self, StorageError> {
        let (last_paths, path_ordered) = snapshot.delta_batch_bounds(budget, |snapshot| {
            // Batch count is the replay cursor. Keep the existing partition
            // if admissible, otherwise no legacy batch could have committed.
            match Self::partition(snapshot, budget, file_surfaces(snapshot, true)?) {
                Err(StorageError::ResourceBudgetExceeded(_)) => {
                    Self::partition(snapshot, budget, file_surfaces(snapshot, false)?)
                }
                result => result,
            }
        })?;
        Ok(Self {
            snapshot,
            last_paths,
            path_ordered,
        })
    }

    fn partition(
        snapshot: &CodeIndexSnapshot,
        budget: CodeIndexResourceBudget,
        surfaces: BTreeMap<&str, FileSurface>,
    ) -> Result<Vec<String>, StorageError> {
        let control_bytes = batch_control_bytes(snapshot)?;
        let mut last_paths = Vec::new();
        let mut previous_path = "";
        let mut files = 0usize;
        let mut bytes = control_bytes;
        let mut rows = DURABLE_BATCH_CONTROL_ROW_COUNT;
        for (path, surface) in surfaces {
            let file_bytes = surface.bytes;
            let file_rows = surface.rows;
            if file_bytes
                .checked_add(control_bytes)
                .ok_or_else(|| capacity(snapshot))?
                > budget.max_bytes_per_batch
                || file_rows
                    .checked_add(DURABLE_BATCH_CONTROL_ROW_COUNT)
                    .ok_or_else(|| capacity(snapshot))?
                    > budget.max_rows_per_batch
            {
                return Err(StorageError::ResourceBudgetExceeded(format!(
                    "durable delta file '{}' owned fact surface cannot fit one frozen writer quantum for scope '{}': {} fact bytes plus {} control bytes (limit {}), {} fact rows plus {} control rows (limit {})",
                    path,
                    snapshot.source_scope,
                    file_bytes,
                    control_bytes,
                    budget.max_bytes_per_batch,
                    file_rows,
                    DURABLE_BATCH_CONTROL_ROW_COUNT,
                    budget.max_rows_per_batch
                )));
            }
            let next_files = files.checked_add(1).ok_or_else(|| capacity(snapshot))?;
            let next_bytes = bytes
                .checked_add(file_bytes)
                .ok_or_else(|| capacity(snapshot))?;
            let next_rows = rows
                .checked_add(file_rows)
                .ok_or_else(|| capacity(snapshot))?;
            if files > 0
                && (next_files > budget.max_files_per_batch
                    || next_bytes > budget.max_bytes_per_batch
                    || next_rows > budget.max_rows_per_batch)
            {
                last_paths.push(previous_path.to_owned());
                files = 1;
                bytes = control_bytes
                    .checked_add(file_bytes)
                    .ok_or_else(|| capacity(snapshot))?;
                rows = DURABLE_BATCH_CONTROL_ROW_COUNT
                    .checked_add(file_rows)
                    .ok_or_else(|| capacity(snapshot))?;
            } else {
                files = next_files;
                bytes = next_bytes;
                rows = next_rows;
            }
            previous_path = path;
        }
        if files > 0 {
            last_paths.push(previous_path.to_owned());
        }
        Ok(last_paths)
    }

    pub(super) fn len(&self) -> usize {
        self.last_paths.len()
    }

    pub(super) fn batch(
        &self,
        ordinal: usize,
        batch_index: usize,
    ) -> Result<CodeIndexBatch, StorageError> {
        let upper = self.last_paths.get(ordinal).ok_or_else(|| {
            StorageError::Invariant(format!(
                "durable delta batch ordinal {ordinal} exceeds its {}-batch plan",
                self.len()
            ))
        })?;
        let owners = BatchOwners {
            lower: ordinal
                .checked_sub(1)
                .map(|index| self.last_paths[index].as_str()),
            upper,
            path_ordered: self.path_ordered,
        };
        let files = owners.select(&self.snapshot.files, |row| &row.path);
        let parsed_byte_count = files.iter().try_fold(0usize, |total, file| {
            total
                .checked_add(file.byte_len)
                .ok_or_else(|| capacity(self.snapshot))
        })?;
        Ok(CodeIndexBatch {
            repository_id: self.snapshot.repository_id.clone(),
            source_scope: self.snapshot.source_scope.clone(),
            batch_index,
            parsed_byte_count,
            files,
            symbols: owners.select(&self.snapshot.symbols, |row| &row.path),
            references: owners.select(&self.snapshot.references, |row| &row.path),
            imports: owners.select(&self.snapshot.imports, |row| &row.path),
            dependencies: owners.select(&self.snapshot.dependencies, |row| &row.path),
            feature_flags: owners.select(&self.snapshot.feature_flags, |row| &row.path),
            framework_nodes: owners.select(&self.snapshot.framework_nodes, |row| &row.path),
            framework_edges: owners.select(&self.snapshot.framework_edges, |row| &row.path),
            routes: owners.select(&self.snapshot.routes, |row| &row.path),
            chunks: owners.select(&self.snapshot.chunks, |row| &row.path),
            diagnostics: owners.select(&self.snapshot.diagnostics, |row| &row.path),
        })
    }
}

// Every fact has a validated owner. Consecutive groups of sorted unique
// owners therefore define the same (lower, upper] interval in every vector.
struct BatchOwners<'a> {
    lower: Option<&'a str>,
    upper: &'a str,
    path_ordered: bool,
}

impl BatchOwners<'_> {
    fn select<T: Clone>(&self, records: &[T], path: impl Fn(&T) -> &str) -> Vec<T> {
        if self.path_ordered {
            let start = self
                .lower
                .map_or(0, |lower| records.partition_point(|row| path(row) <= lower));
            let end = records.partition_point(|row| path(row) <= self.upper);
            return records[start..end].to_vec();
        }
        // Owned or imported snapshots can interleave paths. Keep input order.
        records
            .iter()
            .filter(|row| {
                let key = path(row);
                self.lower.is_none_or(|lower| key > lower) && key <= self.upper
            })
            .cloned()
            .collect()
    }
}

#[derive(Default)]
struct FileSurface {
    rows: usize,
    bytes: usize,
}

fn file_surfaces(
    snapshot: &CodeIndexSnapshot,
    include_deferred_edges: bool,
) -> Result<BTreeMap<&str, FileSurface>, StorageError> {
    let mut surfaces = BTreeMap::new();
    for file in &snapshot.files {
        let serialized = serialized_bytes(file, snapshot)?;
        let bytes = persisted_bytes(serialized, 0, snapshot)?
            .checked_add(file.byte_len)
            .ok_or_else(|| capacity(snapshot))?;
        if surfaces
            .insert(file.path.as_str(), FileSurface { rows: 1, bytes })
            .is_some()
        {
            return Err(StorageError::Invariant(format!(
                "durable delta contains duplicate file path '{}'",
                file.path
            )));
        }
    }

    add_records(
        &mut surfaces,
        snapshot
            .symbols
            .iter()
            .map(|record| (record.path.as_str(), record)),
        SEARCH_DOCUMENT_ROW_COUNT,
        (!include_deferred_edges).then_some(symbol_search_bytes),
        snapshot,
    )?;
    add_records(
        &mut surfaces,
        snapshot
            .references
            .iter()
            .map(|record| (record.path.as_str(), record)),
        if include_deferred_edges {
            REFERENCE_SEARCH_ROW_COUNT
        } else {
            0
        },
        None,
        snapshot,
    )?;
    add_records(
        &mut surfaces,
        snapshot
            .imports
            .iter()
            .map(|record| (record.path.as_str(), record)),
        if include_deferred_edges {
            SEARCH_DOCUMENT_ROW_COUNT
        } else {
            0
        },
        None,
        snapshot,
    )?;
    add_records(
        &mut surfaces,
        snapshot
            .dependencies
            .iter()
            .map(|record| (record.path.as_str(), record)),
        SEARCH_DOCUMENT_ROW_COUNT,
        None,
        snapshot,
    )?;
    add_records(
        &mut surfaces,
        snapshot
            .feature_flags
            .iter()
            .map(|record| (record.path.as_str(), record)),
        SEARCH_DOCUMENT_ROW_COUNT,
        None,
        snapshot,
    )?;
    add_records(
        &mut surfaces,
        snapshot
            .framework_nodes
            .iter()
            .map(|record| (record.path.as_str(), record)),
        SEARCH_DOCUMENT_ROW_COUNT,
        None,
        snapshot,
    )?;
    add_records(
        &mut surfaces,
        snapshot
            .framework_edges
            .iter()
            .map(|record| (record.path.as_str(), record)),
        SEARCH_DOCUMENT_ROW_COUNT,
        None,
        snapshot,
    )?;
    add_records(
        &mut surfaces,
        snapshot
            .routes
            .iter()
            .map(|record| (record.path.as_str(), record)),
        SEARCH_DOCUMENT_ROW_COUNT,
        None,
        snapshot,
    )?;
    add_records(
        &mut surfaces,
        snapshot
            .chunks
            .iter()
            .map(|record| (record.path.as_str(), record)),
        SEARCH_DOCUMENT_ROW_COUNT,
        (!include_deferred_edges).then_some(chunk_search_bytes),
        snapshot,
    )?;
    for diagnostic in snapshot
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.io.is_some())
    {
        surfaces.entry(diagnostic.path.as_str()).or_default();
    }
    add_records(
        &mut surfaces,
        snapshot
            .diagnostics
            .iter()
            .map(|record| (record.path.as_str(), record)),
        0,
        None,
        snapshot,
    )?;
    // The clone protocol validates that the target is unpublished. Its batch
    // writer stores reference/import facts, but no edge search or call rows.
    // Those are built by separately budgeted finalization pages, before the
    // scope can become queryable. Keep legacy reservations when they fit.
    if include_deferred_edges {
        add_records(
            &mut surfaces,
            snapshot
                .calls
                .iter()
                .map(|record| (record.path.as_str(), record)),
            SEARCH_DOCUMENT_ROW_COUNT,
            None,
            snapshot,
        )?;
    } else {
        for record in &snapshot.calls {
            if !surfaces.contains_key(record.path.as_str()) {
                return Err(orphan(&record.path, snapshot));
            }
        }
    }
    Ok(surfaces)
}

fn add_records<'path, 'record, T: Serialize + 'record>(
    surfaces: &mut BTreeMap<&'path str, FileSurface>,
    records: impl IntoIterator<Item = (&'path str, &'record T)>,
    derived_row_count: usize,
    measured_search: Option<fn(&T) -> Option<usize>>,
    snapshot: &CodeIndexSnapshot,
) -> Result<(), StorageError> {
    for (path, record) in records {
        let surface = surfaces
            .get_mut(path)
            .ok_or_else(|| orphan(path, snapshot))?;
        let serialized = serialized_bytes(record, snapshot)?;
        surface.rows = surface
            .rows
            .checked_add(1)
            .and_then(|rows| rows.checked_add(derived_row_count))
            .ok_or_else(|| capacity(snapshot))?;
        let bytes = if let Some(measure) = measured_search {
            let overhead = super::super::admission::ROW_STORAGE_OVERHEAD_BYTES
                .checked_mul(derived_row_count + 1)
                .ok_or_else(|| capacity(snapshot))?;
            serialized
                .checked_add(measure(record).ok_or_else(|| capacity(snapshot))?)
                .and_then(|bytes| bytes.checked_add(overhead))
                .ok_or_else(|| capacity(snapshot))?
        } else {
            persisted_bytes(serialized, derived_row_count, snapshot)?
        };
        surface.bytes = surface
            .bytes
            .checked_add(bytes)
            .ok_or_else(|| capacity(snapshot))?;
    }
    Ok(())
}

fn symbol_search_bytes(record: &crate::domain::RepositoryCodeSymbolRecord) -> Option<usize> {
    crate::storage::sqlite::code::symbols::with_search_fields(record, |fields| {
        crate::storage::sqlite::code::search::search_document_text_bytes(
            &record.source_scope,
            "symbol",
            &record.symbol_snapshot_id,
            &record.path,
            &record.language_id,
            fields,
        )
    })
}

fn chunk_search_bytes(record: &crate::domain::RepositoryCodeChunkRecord) -> Option<usize> {
    crate::storage::sqlite::code::search::search_document_text_bytes(
        &record.source_scope,
        "chunk",
        &record.chunk_id,
        &record.path,
        &record.language_id,
        crate::storage::sqlite::code::batch::chunk_search_fields(record),
    )
}

fn serialized_bytes<T: Serialize>(
    value: &T,
    snapshot: &CodeIndexSnapshot,
) -> Result<usize, StorageError> {
    // Measure only. The complete size feeds the existing admission error
    // and staged-edge fallback, including for an oversized single owner.
    super::super::admission::serialized_size(value, usize::MAX).map_err(|error| {
        StorageError::Invariant(format!(
            "durable delta surface for scope '{}' could not be serialized: {error}",
            snapshot.source_scope
        ))
    })
}

fn persisted_bytes(
    serialized: usize,
    derived_row_count: usize,
    snapshot: &CodeIndexSnapshot,
) -> Result<usize, StorageError> {
    let fact_bytes = serialized
        .checked_add(super::super::admission::ROW_STORAGE_OVERHEAD_BYTES)
        .ok_or_else(|| capacity(snapshot))?;
    let derived_bytes = serialized
        .checked_mul(super::super::admission::SNAPSHOT_SEARCH_EXPANSION)
        .and_then(|bytes| bytes.checked_add(super::super::admission::ROW_STORAGE_OVERHEAD_BYTES))
        .ok_or_else(|| capacity(snapshot))?;
    fact_bytes
        .checked_add(
            derived_bytes
                .checked_mul(derived_row_count)
                .ok_or_else(|| capacity(snapshot))?,
        )
        .ok_or_else(|| capacity(snapshot))
}

fn batch_control_bytes(snapshot: &CodeIndexSnapshot) -> Result<usize, StorageError> {
    let longest_last_path = snapshot
        .files
        .iter()
        .map(|file| file.path.len())
        .max()
        .unwrap_or_default();
    let identity_bytes = snapshot
        .source_scope
        .len()
        .checked_mul(DURABLE_BATCH_CONTROL_ROW_COUNT)
        .and_then(|bytes| bytes.checked_add(snapshot.repository_id.len()))
        .and_then(|bytes| bytes.checked_add(longest_last_path))
        .ok_or_else(|| capacity(snapshot))?;
    let state_bytes = [STAGED_STATE, INDEXING_STATE, PUBLISHED_STATE]
        .iter()
        .try_fold(0usize, |total, state| {
            total
                .checked_add(state.len())
                .ok_or_else(|| capacity(snapshot))
        })?;
    super::super::admission::ROW_STORAGE_OVERHEAD_BYTES
        .checked_mul(DURABLE_BATCH_CONTROL_ROW_COUNT)
        .and_then(|bytes| bytes.checked_add(identity_bytes))
        .and_then(|bytes| bytes.checked_add(state_bytes))
        .ok_or_else(|| capacity(snapshot))
}

fn orphan(path: &str, snapshot: &CodeIndexSnapshot) -> StorageError {
    StorageError::Invariant(format!(
        "durable delta fact path '{path}' has no file owner in scope '{}'",
        snapshot.source_scope
    ))
}

fn capacity(snapshot: &CodeIndexSnapshot) -> StorageError {
    StorageError::ResourceBudgetExceeded(format!(
        "durable delta batch plan for scope '{}' exceeds platform capacity",
        snapshot.source_scope
    ))
}

#[cfg(test)]
#[path = "batches_tests.rs"]
mod tests;
