//! Snapshot-consistent reads for source fingerprints, required paths and graph inputs.

use crate::{
    domain::{CodeFileFingerprint, IndexedRepositoryDocument, IndexedRepositoryGraphInput},
    storage::{CodeIndexSourceStore, StorageFuture, sqlite::SqliteGraphStore},
};

use super::{documents, ensure_queryable_code_scope, snapshot};

impl CodeIndexSourceStore for SqliteGraphStore {
    fn indexed_code_paths_for_scope(
        &self,
        source_scope: String,
        paths: Vec<String>,
    ) -> StorageFuture<'_, Vec<String>> {
        self.run_read_snapshot(move |connection| {
            ensure_queryable_code_scope(connection, &source_scope)?;
            snapshot::indexed_paths(connection, &source_scope, &paths)
        })
    }

    fn code_file_fingerprints(
        &self,
        repository_id: String,
    ) -> StorageFuture<'_, Vec<CodeFileFingerprint>> {
        self.run_read(move |connection| snapshot::file_fingerprints(connection, &repository_id))
    }

    fn code_file_fingerprints_for_scope(
        &self,
        source_scope: String,
    ) -> StorageFuture<'_, Vec<CodeFileFingerprint>> {
        self.run_read_snapshot(move |connection| {
            ensure_queryable_code_scope(connection, &source_scope)?;
            snapshot::file_fingerprints_for_scope(connection, &source_scope)
        })
    }

    fn code_file_fingerprints_for_paths(
        &self,
        source_scope: String,
        paths: Vec<String>,
    ) -> StorageFuture<'_, Vec<CodeFileFingerprint>> {
        self.run_read_snapshot(move |connection| {
            ensure_queryable_code_scope(connection, &source_scope)?;
            snapshot::file_fingerprints_for_paths(connection, &source_scope, &paths)
        })
    }

    fn code_file_candidate_paths_for_scope(
        &self,
        source_scope: String,
        path_filters: Vec<String>,
        language_filters: Vec<String>,
        exclude_generated: bool,
        limit: usize,
    ) -> StorageFuture<'_, Vec<String>> {
        self.run_read_snapshot(move |connection| {
            ensure_queryable_code_scope(connection, &source_scope)?;
            snapshot::file_candidate_paths_for_scope(
                connection,
                &source_scope,
                &path_filters,
                &language_filters,
                exclude_generated,
                limit,
            )
        })
    }

    fn code_file_candidate_paths_for_query_scope(
        &self,
        source_scope: String,
        query: String,
        path_filters: Vec<String>,
        language_filters: Vec<String>,
        exclude_generated: bool,
        limit: usize,
    ) -> StorageFuture<'_, Vec<String>> {
        self.run_read_snapshot(move |connection| {
            ensure_queryable_code_scope(connection, &source_scope)?;
            snapshot::file_candidate_paths_for_query_scope(
                connection,
                &source_scope,
                &query,
                &path_filters,
                &language_filters,
                exclude_generated,
                limit,
            )
        })
    }

    fn repository_graph_input_for_scope(
        &self,
        source_scope: String,
        bundle_root: String,
    ) -> StorageFuture<'_, IndexedRepositoryGraphInput> {
        self.run_read_snapshot(move |connection| {
            ensure_queryable_code_scope(connection, &source_scope)?;
            documents::read_graph_input_in_snapshot(connection, &source_scope, &bundle_root)
        })
    }

    fn repository_documents_for_scope(
        &self,
        source_scope: String,
        path_filters: Vec<String>,
        max_files: usize,
        max_bytes: usize,
    ) -> StorageFuture<'_, Vec<IndexedRepositoryDocument>> {
        self.run_read_snapshot(move |connection| {
            ensure_queryable_code_scope(connection, &source_scope)?;
            documents::read_indexed_markdown_in_snapshot(
                connection,
                &source_scope,
                &path_filters,
                max_files,
                max_bytes,
            )
        })
    }
}
