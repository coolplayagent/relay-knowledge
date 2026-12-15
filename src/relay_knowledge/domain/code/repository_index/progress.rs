//! Counts and wall-clock observations returned by a repository indexing attempt.

use serde::{Deserialize, Serialize};

use super::CodeIndexResourceBudget;

/// Coarse phase timing and counts reported by repository indexing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeIndexProgressSummary {
    #[serde(default)]
    pub io_skipped_file_count: usize,
    #[serde(default)]
    pub io_skipped_directory_count: usize,
    pub git_file_count: usize,
    pub blob_read_count: usize,
    pub parsed_file_count: usize,
    pub sqlite_write_count: usize,
    pub skipped_file_count: usize,
    pub degraded_file_count: usize,
    pub batch_count: usize,
    pub checkpoint_file_count: usize,
    pub resource_budget: CodeIndexResourceBudget,
    /// Absent on reuse, stored receipts and responses from earlier releases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_timings_ms: Option<Box<CodeIndexPhaseTimings>>,
}

/// Elapsed milliseconds within a single worker attempt. Each stage is part of
/// `workflow`. Setup, lease maintenance and catalog checks can leave a remainder.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CodeIndexPhaseTimings {
    /// After task claim through post-publication maintenance, excluding queue time.
    pub workflow: u64,
    /// Full-plan preparation or incremental change detection and parsing.
    pub snapshot: u64,
    /// The overlapping full-index parser and batch writer, counted once.
    pub parse_and_write: u64,
    /// Applying the incremental snapshot, including durable baseline clone pages.
    pub incremental_apply: u64,
    /// Paged reference-search cleanup, group discovery and document construction.
    pub reference_groups: u64,
    /// Materializing call edges and their full-text documents.
    pub calls_and_search: u64,
    /// The remaining code finalization steps, including target resolution.
    pub other_finalization: u64,
    pub business_projection: u64,
    pub software_projection: u64,
    /// Post-index SQLite maintenance and bounded scope retention.
    pub maintenance: u64,
}
