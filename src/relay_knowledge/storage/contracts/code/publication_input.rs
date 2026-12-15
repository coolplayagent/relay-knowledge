//! Immutable, attempt-local input shared by the pages of a durable publication.

use std::{
    ops::Deref,
    sync::{Arc, OnceLock},
};

use super::super::StorageError;
use crate::{
    domain::{CodeIndexResourceBudget, CodeIndexSnapshot},
    identity::StableHasher64,
};

/// One frozen snapshot can drive multiple fenced pages without copying its facts.
/// A lease and the durable progress proof are checked separately on every page.
#[derive(Clone)]
pub struct CodeIndexPublicationInput(Arc<PublicationData>);

struct PublicationData {
    snapshot: CodeIndexSnapshot,
    // Cache only data derived from the immutable snapshot. Task, budget, lease
    // and base facts must always come from the current storage transaction.
    delta_digest: OnceLock<Result<String, String>>,
    partition: OnceLock<DeltaPartition>,
}

struct DeltaPartition {
    budget: CodeIndexResourceBudget,
    last_paths: Vec<String>,
    path_ordered: bool,
}

impl From<CodeIndexSnapshot> for CodeIndexPublicationInput {
    fn from(snapshot: CodeIndexSnapshot) -> Self {
        Self(Arc::new(PublicationData {
            snapshot,
            delta_digest: OnceLock::new(),
            partition: OnceLock::new(),
        }))
    }
}

impl Deref for CodeIndexPublicationInput {
    type Target = CodeIndexSnapshot;

    fn deref(&self) -> &Self::Target {
        &self.0.snapshot
    }
}

impl CodeIndexPublicationInput {
    /// Called by the storage worker. Stream the exact durable v1 bytes once
    /// per input, including when a replacement worker reconstructs the input.
    pub(in crate::storage) fn delta_digest(&self) -> Result<&str, StorageError> {
        self.0
            .delta_digest
            .get_or_init(|| {
                let mut identity = StableHasher64::new();
                serde_json::to_writer(&mut identity, &self.0.snapshot).map_err(|error| {
                    format!(
                        "incremental snapshot '{}' could not produce a stable delta digest: {error}",
                        self.source_scope
                    )
                })?;
                Ok(format!("code-incremental-delta:{:016x}", identity.finish()))
            })
            .as_deref()
            .map_err(|message| StorageError::Invariant(message.clone()))
    }

    /// Freeze inclusive per-batch upper paths only after complete admission.
    /// The live budget must still match on every use. The ordering proof lets
    /// the worker binary-search facts without reordering any input vector.
    pub(in crate::storage) fn delta_batch_bounds(
        &self,
        budget: CodeIndexResourceBudget,
        partition: impl FnOnce(&CodeIndexSnapshot) -> Result<Vec<String>, StorageError>,
    ) -> Result<(&[String], bool), StorageError> {
        let plan = match self.0.partition.get() {
            Some(plan) => plan,
            None => {
                let last_paths = partition(self)?;
                self.0.partition.get_or_init(|| DeltaPartition {
                    budget,
                    last_paths,
                    path_ordered: self.facts_are_path_ordered(),
                })
            }
        };
        if plan.budget != budget {
            return Err(StorageError::Invariant(format!(
                "durable delta for scope '{}' changed its resource budget",
                self.source_scope
            )));
        }
        Ok((&plan.last_paths, plan.path_ordered))
    }

    fn facts_are_path_ordered(&self) -> bool {
        self.files.iter().map(|row| &row.path).is_sorted()
            && self.symbols.iter().map(|row| &row.path).is_sorted()
            && self.references.iter().map(|row| &row.path).is_sorted()
            && self.imports.iter().map(|row| &row.path).is_sorted()
            && self.dependencies.iter().map(|row| &row.path).is_sorted()
            && self.feature_flags.iter().map(|row| &row.path).is_sorted()
            && self.framework_nodes.iter().map(|row| &row.path).is_sorted()
            && self.framework_edges.iter().map(|row| &row.path).is_sorted()
            && self.routes.iter().map(|row| &row.path).is_sorted()
            && self.chunks.iter().map(|row| &row.path).is_sorted()
            && self.diagnostics.iter().map(|row| &row.path).is_sorted()
    }

    /// Owned-only adapters can take a unique input. A compatibility copy of
    /// a shared input must run off the async executor.
    pub(crate) async fn into_owned(self) -> Result<CodeIndexSnapshot, StorageError> {
        match Arc::try_unwrap(self.0) {
            Ok(data) => Ok(data.snapshot),
            Err(data) => Ok(tokio::task::spawn_blocking(move || data.snapshot.clone()).await?),
        }
    }
}
