//! Compare caller-supplied Git identity and exact files with the publication.
//! Indexing progress and a clean scan alone cannot prove coverage of HEAD.

use serde::{Deserialize, Serialize};

use super::{
    CodeContentIntegrityState, CodeRepositorySelector, CodeRepositoryStatus,
    code_snapshot_scope_matches_identity,
};
use crate::domain::DomainError;

pub(crate) const MAX_REQUIRED_PATHS: usize = 64;
const MAX_REQUIRED_PATH_BYTES: usize = 4_096;

/// A plain status request is observational. An explicit expectation adds a
/// coverage check without resolving local refs or initiating an index update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeRepositoryStatusRequest {
    pub(crate) repository: String,
    pub(crate) expect_commit: Option<String>,
    pub(crate) required_paths: Vec<String>,
}

impl From<CodeRepositorySelector> for CodeRepositoryStatusRequest {
    fn from(selector: CodeRepositorySelector) -> Self {
        Self {
            repository: selector.repository,
            expect_commit: None,
            required_paths: Vec::new(),
        }
    }
}

impl CodeRepositoryStatusRequest {
    /// Validate before doing any storage work. A prefix, glob, or live ref
    /// would make an exact-file or immutable-commit assertion ambiguous.
    pub fn new(
        repository: impl Into<String>,
        expect_commit: Option<String>,
        mut required_paths: Vec<String>,
    ) -> Result<Self, DomainError> {
        let repository = super::super::error::required_text("repository", repository)?;
        let expect_commit = match expect_commit {
            Some(commit)
                if matches!(commit.len(), 40 | 64)
                    && commit.bytes().all(|c| c.is_ascii_hexdigit()) =>
            {
                Some(commit.to_ascii_lowercase())
            }
            Some(_) => {
                return Err(DomainError::invalid(
                    "expect_commit",
                    "expected a full 40- or 64-digit hexadecimal Git commit",
                ));
            }
            None if !required_paths.is_empty() => {
                return Err(DomainError::invalid(
                    "expect_commit",
                    "required when checking exact file paths",
                ));
            }
            None => None,
        };
        if required_paths.len() > MAX_REQUIRED_PATHS {
            return Err(DomainError::invalid(
                "required_paths",
                format!("at most {MAX_REQUIRED_PATHS} paths are supported"),
            ));
        }
        for path in &mut required_paths {
            if path.is_empty()
                || path.len() > MAX_REQUIRED_PATH_BYTES
                || path.chars().any(char::is_control)
                || path.contains([':', '*', '?'])
            {
                return Err(DomainError::invalid(
                    "required_paths",
                    "expected exact repository-relative files up to 4096 bytes",
                ));
            }
            let normalized = path.replace('\\', "/");
            let normalized = normalized.strip_prefix("./").unwrap_or(&normalized);
            if normalized
                .split('/')
                .any(|part| matches!(part, "" | "." | ".."))
            {
                return Err(DomainError::invalid(
                    "required_paths",
                    "expected normalized repository-relative files",
                ));
            }
            *path = normalized.to_owned();
        }
        required_paths.sort();
        required_paths.dedup();
        Ok(Self {
            repository,
            expect_commit,
            required_paths,
        })
    }

    /// Recompute every status-derived condition for a remote response. A
    /// server that ignored all or part of the request cannot authorize an
    /// agent to trust a different revision or a smaller set of files.
    pub(crate) fn matches_response(
        &self,
        status: &CodeRepositoryStatus,
        remote: Option<&CodeSnapshotReadiness>,
    ) -> bool {
        let Some(mut expected) = self.clone().readiness(status) else {
            return remote.is_none();
        };
        let Some(remote) = remote else { return false };
        // Forks and mirrors can publish the very same commit and paths.
        if self.repository != status.alias && self.repository != status.repository_id {
            return false;
        }
        if expected.needs_path_lookup() {
            expected.record_indexed_paths(&remote.indexed_paths);
        }
        expected == *remote
    }

    /// Only probe rows when the published scope matches the current fact
    /// version, repository, tree, filters and workspace configuration.
    pub(crate) fn readiness(self, status: &CodeRepositoryStatus) -> Option<CodeSnapshotReadiness> {
        let expected_commit = self.expect_commit?;
        let mut reasons = Vec::new();
        if status.state != "fresh" || status.stale {
            reasons.push(CodeSnapshotIssue::NotFresh);
        }
        if status.last_indexed_commit.as_deref() != Some(expected_commit.as_str()) {
            reasons.push(CodeSnapshotIssue::CommitMismatch);
        }
        let scope = status.last_indexed_scope_id.as_deref();
        if !scope
            .zip(status.tree_hash.as_deref())
            .is_some_and(|(scope, tree)| {
                !tree.is_empty()
                    && code_snapshot_scope_matches_identity(
                        &status.repository_id,
                        tree,
                        &status.path_filters,
                        &status.language_filters,
                        scope,
                    )
            })
        {
            reasons.push(CodeSnapshotIssue::InvalidScope);
        }
        let integrity = &status.content_integrity;
        if scope.is_none() || integrity.source_scope.as_deref() != scope {
            reasons.push(CodeSnapshotIssue::IntegrityScopeMismatch);
        }
        if integrity.state != CodeContentIntegrityState::Complete
            || integrity.degraded_file_count != Some(0)
            || integrity.io_skipped_directory_count.unwrap_or_default() != 0
            || integrity.io_skipped_file_count.unwrap_or_default() != 0
        {
            reasons.push(CodeSnapshotIssue::IncompleteContent);
        }
        if status
            .degraded_reason
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
        {
            reasons.push(CodeSnapshotIssue::Degraded);
        }
        let (unverified_paths, outside_scope_paths): (Vec<_>, Vec<_>) =
            self.required_paths.into_iter().partition(|path| {
                status.path_filters.is_empty()
                    || status
                        .path_filters
                        .iter()
                        .any(|root| path_matches_filter(path, root))
            });
        if !outside_scope_paths.is_empty() {
            reasons.push(CodeSnapshotIssue::OutsideScope);
        }
        Some(CodeSnapshotReadiness {
            expected_commit,
            ready: reasons.is_empty() && unverified_paths.is_empty(),
            reasons,
            indexed_paths: Vec::new(),
            missing_paths: Vec::new(),
            outside_scope_paths,
            unverified_paths,
        })
    }
}

/// Independent issues are reported together, in deterministic order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodeSnapshotIssue {
    NotFresh,
    CommitMismatch,
    InvalidScope,
    IntegrityScopeMismatch,
    IncompleteContent,
    Degraded,
    OutsideScope,
    MissingPath,
}

/// Files are classified against the published scope. Even a positive result
/// is limited to that snapshot, the named files and the recorded coverage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeSnapshotReadiness {
    pub expected_commit: String,
    pub ready: bool,
    pub reasons: Vec<CodeSnapshotIssue>,
    pub indexed_paths: Vec<String>,
    pub missing_paths: Vec<String>,
    pub outside_scope_paths: Vec<String>,
    pub unverified_paths: Vec<String>,
}

impl CodeSnapshotReadiness {
    pub(crate) fn needs_path_lookup(&self) -> bool {
        !self.unverified_paths.is_empty()
            && !self.reasons.contains(&CodeSnapshotIssue::InvalidScope)
    }

    pub(crate) fn record_indexed_paths(&mut self, paths: &[String]) {
        (self.indexed_paths, self.missing_paths) = std::mem::take(&mut self.unverified_paths)
            .into_iter()
            .partition(|path| paths.contains(path));
        if !self.missing_paths.is_empty() {
            self.reasons.push(CodeSnapshotIssue::MissingPath);
        }
        self.ready = self.reasons.is_empty();
    }
}

pub(crate) fn path_matches_filter(path: &str, filter: &str) -> bool {
    let filter = normalize_path_filter(filter);
    filter == "."
        || (!filter.is_empty()
            && (path == filter
                || path
                    .strip_prefix(filter)
                    .is_some_and(|rest| rest.starts_with('/'))))
}

pub(crate) fn normalize_path_filter(filter: &str) -> &str {
    let mut filter = filter.trim_end_matches(['/', '\\']);
    while let Some(stripped) = filter.strip_prefix("./") {
        filter = stripped;
    }
    filter
}

#[cfg(test)]
#[path = "readiness_tests.rs"]
mod tests;
