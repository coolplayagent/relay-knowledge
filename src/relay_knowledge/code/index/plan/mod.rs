//! Plans bounded index batches, row budgets, and workspace metadata.

use std::{
    collections::{BTreeMap, VecDeque},
    path::PathBuf,
};

use crate::domain::{
    CodeIndexBatch, CodeIndexCheckpoint, CodeIndexResourceBudget, CodeIndexResumeStage,
    CodeIndexSession, CodeMonorepoWorkspace, CodeRepositoryRegistration, CodeRepositorySelector,
    CodeWorkspaceDetectionConfig,
};

use super::{
    CodeIndexError,
    changes::GitTreeEntry,
    identity,
    parse_workers::parse_files,
    scope::scoped_source_snapshot,
    snapshot::{SnapshotBuild, SnapshotScopeFilters, detect_workspaces_for_source_snapshot},
    source::{
        RepositorySourceKind, ensure_filesystem_blobs_match_content_hashes,
        source_snapshot_batch_bytes,
    },
};

mod local_source;

const GIT_BLOB_FETCH_GROUP: usize = CodeIndexResourceBudget::DEFAULT_MAX_FILES_PER_BATCH;
#[derive(Debug, Clone)]
struct PendingParsedFile {
    parsed_byte_count: usize,
    build: SnapshotBuild,
}

/// Blocking plan for a checkpointed full repository index.
#[derive(Debug, Clone)]
pub struct CodeIndexPlan {
    registration: CodeRepositoryRegistration,
    root: PathBuf,
    commit: String,
    tree_hash: String,
    source_scope: String,
    path_filters: Vec<String>,
    language_filters: Vec<String>,
    source_kind: RepositorySourceKind,
    filesystem_path_hashes: BTreeMap<String, String>,
    filesystem_ref_pin: Option<String>,
    skipped_paths: BTreeMap<String, crate::code::source::path_io::SkippedSourcePath>,
    pub(crate) needs_source_replan: bool,
    source_replan_count: usize,
    workspace_detection: CodeWorkspaceDetectionConfig,
    paths: Vec<GitTreeEntry>,
    workspaces: Vec<CodeMonorepoWorkspace>,
    cursor: usize,
    parsed_overflow: VecDeque<PendingParsedFile>,
    next_batch_index: usize,
    resource_budget: CodeIndexResourceBudget,
}

#[derive(Debug)]
pub(crate) enum CodeIndexPlanRecovery {
    Resume(CodeIndexPlan),
    ContentEquivalentRestart(CodeIndexPlan),
}

impl CodeIndexPlan {
    /// Returns the durable session metadata that storage checkpoints.
    pub fn session(&self) -> CodeIndexSession {
        CodeIndexSession {
            repository_id: self.registration.repository_id.clone(),
            source_scope: self.source_scope.clone(),
            base_resolved_commit_sha: None,
            resolved_commit_sha: self.commit.clone(),
            tree_hash: self.tree_hash.clone(),
            path_filters: self.path_filters.clone(),
            language_filters: self.language_filters.clone(),
            full_replace: true,
            total_path_count: self.paths.len(),
            changed_path_count: self.paths.len(),
            skipped_unchanged_count: 0,
            deleted_paths: Vec::new(),
            changed_paths: Vec::new(),
            tombstones: Vec::new(),
            workspaces: self.workspaces.clone(),
            resource_budget: self.resource_budget,
        }
    }

    /// Restores the parser cursor from a fully committed durable checkpoint.
    /// Fresh plans still begin at zero; this path is only valid before any
    /// in-memory parse work has started.
    pub fn resume_from_checkpoint(
        self,
        checkpoint: &CodeIndexCheckpoint,
    ) -> Result<Self, CodeIndexError> {
        match self.recover_from_checkpoint(checkpoint)? {
            CodeIndexPlanRecovery::Resume(plan) => Ok(plan),
            CodeIndexPlanRecovery::ContentEquivalentRestart(_) => Err(invalid_checkpoint(
                "a completed content-equivalent checkpoint with a different resolved commit must restart instead of resuming its cursor",
            )),
        }
    }

    pub(crate) fn recover_from_checkpoint(
        mut self,
        checkpoint: &CodeIndexCheckpoint,
    ) -> Result<CodeIndexPlanRecovery, CodeIndexError> {
        self.validate_pristine_resume_target()?;
        self.validate_checkpoint_content_identity(checkpoint)?;
        self.validate_checkpoint_progress(checkpoint)?;

        if checkpoint.resolved_commit_sha != self.commit {
            if checkpoint.state == "completed" {
                return Ok(CodeIndexPlanRecovery::ContentEquivalentRestart(self));
            }
            return Err(invalid_checkpoint(
                "resolved commit does not match the plan and only a completed content-equivalent checkpoint may restart",
            ));
        }

        self.cursor = checkpoint.processed_path_count();
        self.next_batch_index = checkpoint.batch_count.checked_add(1).ok_or_else(|| {
            invalid_checkpoint("batch count cannot advance to the next batch index")
        })?;

        Ok(CodeIndexPlanRecovery::Resume(self))
    }

    pub(crate) fn resume_from_content_equivalent_restart_checkpoint(
        self,
        checkpoint: &CodeIndexCheckpoint,
    ) -> Result<Self, CodeIndexError> {
        if checkpoint.state != "indexing"
            || checkpoint.parsed_file_count != 0
            || checkpoint.committed_file_count != 0
            || checkpoint.committed_symbol_count != 0
            || checkpoint.committed_reference_count != 0
            || checkpoint.committed_chunk_count != 0
            || checkpoint.batch_count != 0
            || checkpoint.last_path.is_some()
        {
            return Err(invalid_checkpoint(
                "a content-equivalent restart must return a zero-progress indexing checkpoint",
            ));
        }
        self.resume_from_checkpoint(checkpoint)
    }

    fn validate_pristine_resume_target(&self) -> Result<(), CodeIndexError> {
        if !self.parsed_overflow.is_empty() {
            return Err(invalid_checkpoint(
                "uncommitted parsed overflow must be empty before durable resume",
            ));
        }
        if self.cursor != 0 || self.next_batch_index != 1 {
            return Err(invalid_checkpoint(
                "resume requires a newly prepared plan before any parse batch",
            ));
        }

        Ok(())
    }

    fn validate_checkpoint_content_identity(
        &self,
        checkpoint: &CodeIndexCheckpoint,
    ) -> Result<(), CodeIndexError> {
        let identity_matches = checkpoint.repository_id == self.registration.repository_id
            && checkpoint.source_scope == self.source_scope
            && checkpoint.tree_hash == self.tree_hash
            && checkpoint.path_filters == self.path_filters
            && checkpoint.language_filters == self.language_filters
            && checkpoint.total_path_count == self.paths.len();
        if !identity_matches {
            return Err(invalid_checkpoint(
                "repository, scope, source, filters, or path count does not match the plan",
            ));
        }
        if checkpoint.resource_budget != self.resource_budget {
            return Err(invalid_checkpoint(
                "resource budget does not match the plan that will resume",
            ));
        }

        Ok(())
    }

    fn validate_checkpoint_progress(
        &self,
        checkpoint: &CodeIndexCheckpoint,
    ) -> Result<(), CodeIndexError> {
        let stage = CodeIndexResumeStage::decode(&checkpoint.state)
            .ok_or_else(|| invalid_checkpoint("state is not resumable"))?;
        if checkpoint.parsed_file_count != checkpoint.committed_file_count {
            return Err(invalid_checkpoint(
                "parsed and committed file counts must be equal",
            ));
        }
        let committed = checkpoint.processed_path_count();
        let parsed_prefix = self
            .paths
            .iter()
            .take(committed)
            .filter(|entry| !self.skipped_paths.contains_key(&entry.path))
            .count();
        if parsed_prefix != checkpoint.committed_file_count {
            return Err(invalid_checkpoint(
                "processed prefix does not match parsed files and skipped paths",
            ));
        }
        if committed > self.paths.len() {
            return Err(invalid_checkpoint(
                "committed file count exceeds the planned path count",
            ));
        }
        if stage != CodeIndexResumeStage::Batches && committed != self.paths.len() {
            return Err(invalid_checkpoint(
                "finalizing or completed state requires every planned path to be committed",
            ));
        }
        if committed == 0 {
            if checkpoint.batch_count != 0 || checkpoint.last_path.is_some() {
                return Err(invalid_checkpoint(
                    "an empty committed prefix requires zero batches and no last path",
                ));
            }
            return Ok(());
        }
        if checkpoint.batch_count == 0 || checkpoint.batch_count > committed {
            return Err(invalid_checkpoint(
                "batch count must describe one or more bounded committed batches",
            ));
        }
        let expected_last_path = self.paths[committed - 1].path.as_str();
        if checkpoint.last_path.as_deref() != Some(expected_last_path) {
            return Err(invalid_checkpoint(
                "last path does not identify the committed plan prefix",
            ));
        }

        Ok(())
    }

    /// Parses the next bounded file batch while retaining at most one fetched
    /// group's uncommitted row-budget overflow.
    pub fn parse_next_batch(mut self) -> Result<(Self, Option<CodeIndexBatch>), CodeIndexError> {
        if self.cursor >= self.paths.len() && self.parsed_overflow.is_empty() {
            return Ok((self, None));
        }

        let mut build = self.empty_build()?;
        let mut parsed_bytes = 0usize;
        loop {
            self.append_parsed_overflow(&mut build, &mut parsed_bytes);
            if batch_budget_reached(&build, parsed_bytes, self.resource_budget) {
                break;
            }
            if !self.fetch_and_parse_next_group(handled_path_count(&build), parsed_bytes)? {
                break;
            }
        }
        identity::enrich_symbol_identities(&build.repository_id, &mut build.symbols);

        let batch = CodeIndexBatch {
            repository_id: build.repository_id,
            source_scope: build.source_scope,
            batch_index: self.next_batch_index,
            parsed_byte_count: parsed_bytes,
            files: build.files,
            symbols: build.symbols,
            references: build.references,
            imports: build.imports,
            dependencies: build.dependencies,
            feature_flags: build.feature_flags,
            framework_nodes: build.framework_nodes,
            framework_edges: build.framework_edges,
            routes: build.routes,
            chunks: build.chunks,
            diagnostics: build.diagnostics,
        };
        self.next_batch_index += 1;

        Ok((self, Some(batch)))
    }

    fn empty_build(&self) -> Result<SnapshotBuild, CodeIndexError> {
        let mut build = SnapshotBuild::new_with_scope_filters(
            &self.registration,
            self.commit.clone(),
            self.tree_hash.clone(),
            SnapshotScopeFilters {
                path_filters: self.path_filters.clone(),
                language_filters: self.language_filters.clone(),
            },
            true,
            self.paths.len(),
            0,
        );
        build.bind_verified_source_scope(&self.source_scope)?;
        Ok(build)
    }

    fn append_parsed_overflow(&mut self, build: &mut SnapshotBuild, parsed_bytes: &mut usize) {
        while let Some(parsed_file) = self.parsed_overflow.pop_front() {
            *parsed_bytes = (*parsed_bytes).saturating_add(parsed_file.parsed_byte_count);
            build.append_file_records(parsed_file.build);
            if batch_budget_reached(build, *parsed_bytes, self.resource_budget) {
                break;
            }
        }
    }

    fn fetch_and_parse_next_group(
        &mut self,
        batch_file_count: usize,
        parsed_bytes: usize,
    ) -> Result<bool, CodeIndexError> {
        debug_assert!(self.parsed_overflow.is_empty());
        if self.cursor >= self.paths.len() {
            return Ok(false);
        }
        let fetch_end = next_fetch_end(self, batch_file_count, parsed_bytes);
        if fetch_end == self.cursor {
            return Ok(false);
        }
        if self.source_kind.is_filesystem() {
            let pending = self.parse_local_group(self.cursor..fetch_end)?;
            self.parsed_overflow.extend(pending);
            self.cursor = fetch_end;
            return Ok(true);
        }
        let fetched_paths = self.paths[self.cursor..fetch_end]
            .iter()
            .map(|entry| entry.path.clone())
            .collect::<Vec<_>>();
        let blobs = source_snapshot_batch_bytes(
            &self.root,
            self.source_kind,
            &self.commit,
            &fetched_paths,
        )?;
        if blobs.len() != fetched_paths.len() {
            return Err(CodeIndexError::InvalidInput(format!(
                "source batch returned {} blobs for {} paths",
                blobs.len(),
                fetched_paths.len()
            )));
        }
        ensure_filesystem_blobs_match_content_hashes(
            &self.commit,
            &fetched_paths,
            &blobs,
            &self.filesystem_path_hashes,
        )?;
        let parsed_files = parse_fetched_files(self, &fetched_paths, &blobs)?;
        if parsed_files.len() != fetched_paths.len() {
            return Err(CodeIndexError::InvalidInput(format!(
                "parser batch returned {} files for {} paths",
                parsed_files.len(),
                fetched_paths.len()
            )));
        }
        self.parsed_overflow
            .extend(
                blobs
                    .iter()
                    .zip(parsed_files)
                    .map(|(bytes, build)| PendingParsedFile {
                        parsed_byte_count: bytes.len(),
                        build,
                    }),
            );
        self.cursor = fetch_end;

        Ok(true)
    }
}

fn invalid_checkpoint(message: &str) -> CodeIndexError {
    CodeIndexError::Invariant(format!("invalid code index resume checkpoint: {message}"))
}

fn parse_fetched_files(
    plan: &CodeIndexPlan,
    paths: &[String],
    blobs: &[Vec<u8>],
) -> Result<Vec<SnapshotBuild>, CodeIndexError> {
    if paths.len() != blobs.len() {
        return Err(CodeIndexError::InvalidInput(format!(
            "parser received {} blobs for {} paths",
            blobs.len(),
            paths.len()
        )));
    }
    let files = paths
        .iter()
        .zip(blobs)
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect::<Vec<_>>();
    parse_files(&plan.empty_build()?, &files)
}

/// Prepares a full repository index as a bounded, checkpointable batch plan.
pub fn prepare_full_index_plan(
    registration: CodeRepositoryRegistration,
    selector: CodeRepositorySelector,
    resource_budget: CodeIndexResourceBudget,
) -> Result<CodeIndexPlan, CodeIndexError> {
    prepare_full_index_plan_with_workspace_detection(
        registration,
        selector,
        resource_budget,
        &CodeWorkspaceDetectionConfig::default(),
    )
}

/// Prepares a full repository index plan with caller-controlled workspace
/// detection metadata for finalization.
pub fn prepare_full_index_plan_with_workspace_detection(
    registration: CodeRepositoryRegistration,
    selector: CodeRepositorySelector,
    resource_budget: CodeIndexResourceBudget,
    workspace_detection: &CodeWorkspaceDetectionConfig,
) -> Result<CodeIndexPlan, CodeIndexError> {
    let root = PathBuf::from(&registration.root_path);
    let snapshot = scoped_source_snapshot(&registration, &selector, &root, &selector.ref_selector)?;
    let filesystem_path_hashes = snapshot.content_hashes.clone();
    let source_scope = crate::domain::code_snapshot_scope_id_with_workspace_detection(
        &registration.repository_id,
        &snapshot.tree_hash,
        &snapshot.path_filters,
        &snapshot.language_filters,
        workspace_detection,
    );
    let workspaces = detect_workspaces_for_source_snapshot(
        &snapshot.root,
        snapshot.kind,
        &snapshot.resolved_commit_sha,
        &snapshot.entries,
        &snapshot.path_filters,
        workspace_detection,
    );

    let skipped_paths = snapshot
        .skipped_paths
        .into_iter()
        .map(|path| (path.path.clone(), path))
        .collect::<BTreeMap<_, _>>();
    let mut paths = snapshot.entries;
    paths.extend(skipped_paths.keys().map(|path| GitTreeEntry {
        path: path.clone(),
        byte_count: 0,
    }));
    paths.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(CodeIndexPlan {
        filesystem_ref_pin: snapshot.filesystem_ref_pin,
        needs_source_replan: false,
        source_replan_count: 0,
        workspace_detection: workspace_detection.clone(),
        skipped_paths,
        registration,
        root: snapshot.root,
        commit: snapshot.resolved_commit_sha,
        tree_hash: snapshot.tree_hash,
        source_scope,
        path_filters: snapshot.path_filters,
        language_filters: snapshot.language_filters,
        source_kind: snapshot.kind,
        filesystem_path_hashes,
        paths,
        workspaces,
        cursor: 0,
        parsed_overflow: VecDeque::new(),
        next_batch_index: 1,
        resource_budget,
    })
}

fn next_fetch_end(plan: &CodeIndexPlan, batch_file_count: usize, parsed_bytes: usize) -> usize {
    let remaining_files = plan
        .resource_budget
        .max_files_per_batch
        .saturating_sub(batch_file_count)
        .max(1);
    let file_limited_end = plan.paths.len().min(
        plan.cursor
            .saturating_add(GIT_BLOB_FETCH_GROUP.min(remaining_files)),
    );
    let remaining_bytes = plan
        .resource_budget
        .max_bytes_per_batch
        .saturating_sub(parsed_bytes);
    let mut byte_count = 0usize;
    let mut end = plan.cursor;
    while end < file_limited_end {
        let entry_bytes = plan.paths[end].byte_count;
        if end > plan.cursor && byte_count.saturating_add(entry_bytes) > remaining_bytes {
            break;
        }
        byte_count = byte_count.saturating_add(entry_bytes);
        end += 1;
    }

    if end == plan.cursor && batch_file_count == 0 {
        return (plan.cursor + 1).min(plan.paths.len());
    }

    end
}

fn batch_row_count(build: &SnapshotBuild) -> usize {
    build
        .files
        .len()
        .saturating_add(build.symbols.len())
        .saturating_add(build.references.len())
        .saturating_add(build.imports.len())
        .saturating_add(build.dependencies.len())
        .saturating_add(build.feature_flags.len())
        .saturating_add(build.routes.len())
        .saturating_add(build.chunks.len())
        .saturating_add(build.diagnostics.len())
}

fn handled_path_count(build: &SnapshotBuild) -> usize {
    build.files.len()
        + build
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.io.is_some())
            .count()
}

fn batch_budget_reached(
    build: &SnapshotBuild,
    parsed_bytes: usize,
    resource_budget: CodeIndexResourceBudget,
) -> bool {
    handled_path_count(build) > 0
        && (handled_path_count(build) >= resource_budget.max_files_per_batch
            || parsed_bytes >= resource_budget.max_bytes_per_batch
            || batch_row_count(build) >= resource_budget.max_rows_per_batch)
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
