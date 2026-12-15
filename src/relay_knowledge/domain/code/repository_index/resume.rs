//! Shared admission policy for full-snapshot plans and durable session startup.

use super::{
    CodeQueryIndexRepairResumePhase, code_query_index_repair, code_query_index_subphase,
    code_reference_resolution, code_reference_resolution_query_index_repair,
    code_reference_search_query_index_repair, code_reference_search_rebuild,
    code_software_projection_phase,
};

/// Only the caller can decide to restart a missing or completed alias scope.
/// A persisted token must decode to one of the three resumable stages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CodeIndexResumeStage {
    Restart,
    Batches,
    Finalization,
    Publication,
}

impl CodeIndexResumeStage {
    pub(crate) fn decode(state: &str) -> Option<Self> {
        if state == "indexing" {
            return Some(Self::Batches);
        }
        if state == "completed"
            || state == CodeQueryIndexRepairResumePhase::PartitionedPublish.checkpoint_state()
            || code_software_projection_phase(state).is_some()
        {
            return Some(Self::Publication);
        }
        if CodeQueryIndexRepairResumePhase::from_checkpoint_state(state).is_some()
            || code_query_index_subphase(state).is_some()
            || code_query_index_repair(state).is_some()
            || code_reference_resolution(state).is_some()
            || code_reference_resolution_query_index_repair(state).is_some()
            || code_reference_search_query_index_repair(state).is_some()
            || code_reference_search_rebuild(state).is_some()
        {
            return Some(Self::Finalization);
        }
        None
    }
}
