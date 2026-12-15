use crate::domain::{CodeFileFingerprint, IndexedRepositoryDocument, IndexedRepositoryGraphInput};

use super::super::{StorageError, StorageFuture};

/// Bounded indexed-source reads used by incremental planning and fallbacks.
pub trait CodeIndexSourceStore: Send + Sync {
    /// Exact published paths with usable content. Never infer a file's
    /// presence from a matching prefix or from excluded path bookkeeping.
    fn indexed_code_paths_for_scope(
        &self,
        _source_scope: String,
        _paths: Vec<String>,
    ) -> StorageFuture<'_, Vec<String>> {
        Box::pin(async {
            Err(StorageError::InvalidInput(
                "exact indexed path checks are unavailable".into(),
            ))
        })
    }

    fn code_file_fingerprints(
        &self,
        repository_id: String,
    ) -> StorageFuture<'_, Vec<CodeFileFingerprint>>;

    fn code_file_fingerprints_for_scope(
        &self,
        source_scope: String,
    ) -> StorageFuture<'_, Vec<CodeFileFingerprint>> {
        Box::pin(async move {
            Err(StorageError::InvalidInput(format!(
                "code file fingerprints for scope '{source_scope}' are unavailable"
            )))
        })
    }

    fn code_file_fingerprints_for_paths(
        &self,
        source_scope: String,
        paths: Vec<String>,
    ) -> StorageFuture<'_, Vec<CodeFileFingerprint>> {
        Box::pin(async move {
            let mut fingerprints = self.code_file_fingerprints_for_scope(source_scope).await?;
            fingerprints.retain(|fingerprint| paths.iter().any(|path| path == &fingerprint.path));
            Ok(fingerprints)
        })
    }

    fn code_file_candidate_paths_for_scope(
        &self,
        source_scope: String,
        _path_filters: Vec<String>,
        _language_filters: Vec<String>,
        _exclude_generated: bool,
        _limit: usize,
    ) -> StorageFuture<'_, Vec<String>> {
        Box::pin(async move {
            Err(StorageError::InvalidInput(format!(
                "bounded code file candidate paths for scope '{source_scope}' are unavailable"
            )))
        })
    }

    fn code_file_candidate_paths_for_query_scope(
        &self,
        source_scope: String,
        _query: String,
        path_filters: Vec<String>,
        language_filters: Vec<String>,
        exclude_generated: bool,
        limit: usize,
    ) -> StorageFuture<'_, Vec<String>> {
        self.code_file_candidate_paths_for_scope(
            source_scope,
            path_filters,
            language_filters,
            exclude_generated,
            limit,
        )
    }

    /// One authorized bundle in one published snapshot. Adapters without
    /// indexed OKF facts retain the bounded, lossless Markdown read.
    fn repository_graph_input_for_scope(
        &self,
        source_scope: String,
        bundle_root: String,
    ) -> StorageFuture<'_, IndexedRepositoryGraphInput> {
        Box::pin(async move {
            self.repository_documents_for_scope(
                source_scope,
                vec![bundle_root],
                IndexedRepositoryGraphInput::MAX_DOCUMENT_FILES,
                IndexedRepositoryGraphInput::MAX_DOCUMENT_BYTES,
            )
            .await
            .map(IndexedRepositoryGraphInput::Documents)
        })
    }

    fn repository_documents_for_scope(
        &self,
        source_scope: String,
        _path_filters: Vec<String>,
        _max_files: usize,
        _max_bytes: usize,
    ) -> StorageFuture<'_, Vec<IndexedRepositoryDocument>> {
        Box::pin(async move {
            Err(StorageError::InvalidInput(format!(
                "repository documents for source scope '{source_scope}' are unavailable"
            )))
        })
    }
}
