//! Owns stable storage identities and derived evidence source hashes.

use crate::{domain::EvidenceExtractionMetadata, identity::stable_hash64};

use super::indexing;

pub(super) fn source_hash_for_evidence(
    extraction: &EvidenceExtractionMetadata,
    source_scope: &str,
    source_path: Option<&str>,
    content: &str,
) -> String {
    extraction
        .source_hash
        .clone()
        .unwrap_or_else(|| indexing::source_hash(source_scope, source_path, content))
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod mod_tests;

pub(super) fn stable_id(prefix: &str, value: &str) -> String {
    let normalized = value.to_lowercase();

    stable_bytes_id(prefix, normalized.as_bytes())
}

pub(super) fn stable_bytes_id(prefix: &str, value: &[u8]) -> String {
    format!("{prefix}:{:016x}", stable_hash64(value))
}
