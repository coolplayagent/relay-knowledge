use serde::{Deserialize, Serialize};

use super::super::staleness::StalenessHint;
use super::{CodeQueryKind, CodeRetrievalLayer, RepositoryCodeRange};

/// Diff paths split by the effective repository selector.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeImpactPathGroups {
    pub in_scope_changed_paths: Vec<String>,
    pub out_of_scope_changed_paths: Vec<String>,
}

/// Code retrieval hit with source location, layers, and freshness metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CodeRetrievalHit {
    pub repository_id: String,
    pub scope_id: String,
    pub resolved_commit_sha: String,
    pub tree_hash: String,
    pub path: String,
    pub language_id: String,
    pub byte_range: RepositoryCodeRange,
    pub line_range: RepositoryCodeRange,
    pub symbol_snapshot_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub canonical_symbol_id: Option<String>,
    pub file_id: Option<String>,
    pub retrieval_layers: Vec<CodeRetrievalLayer>,
    pub index_versions: Vec<String>,
    pub stale: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub staleness_hint: Option<StalenessHint>,
    /// A query layer was unavailable; independent of file parsing diagnostics.
    #[serde(default)]
    pub query_degraded: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub degraded_reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edge_kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edge_resolution_state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edge_target_hint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edge_confidence_basis_points: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edge_confidence_tier: Option<String>,
    pub score: f64,
    pub excerpt: String,
}

impl CodeRetrievalHit {
    /// A precise call selector can occur more than once within one display
    /// window. Inferred definition hits describe the candidate declaration,
    /// so their byte range cannot identify a call site.
    pub(crate) fn call_site_bytes(&self, kind: CodeQueryKind) -> Option<(u32, u32)> {
        let layer = match kind {
            CodeQueryKind::Callers | CodeQueryKind::Callees => CodeRetrievalLayer::CallGraph,
            CodeQueryKind::References => CodeRetrievalLayer::Reference,
            _ => return None,
        };
        (self.edge_kind.as_deref() == Some("call")
            && self.byte_range.start < self.byte_range.end
            && self.retrieval_layers.contains(&layer)
            && !(self.edge_resolution_state.as_deref() == Some("inferred")
                && self
                    .retrieval_layers
                    .contains(&CodeRetrievalLayer::Definition)))
        .then_some((self.byte_range.start, self.byte_range.end))
    }

    /// Sort within one repository before applying the result cap. The
    /// source fallback pass shares the same ordering as the indexed read.
    pub(crate) fn rank_locations(hits: &mut Vec<Self>, kind: CodeQueryKind, limit: usize) {
        hits.sort_by(|left, right| {
            right
                .score
                .total_cmp(&left.score)
                .then_with(|| left.path.cmp(&right.path))
                .then_with(|| left.line_range.start.cmp(&right.line_range.start))
        });
        Self::prioritize_call_windows(hits, kind);
        Self::truncate_ranked(hits, kind, limit);
    }

    /// Keep the top site. If a caller would show only unbound calls, use
    /// the last slot for its first better-supported target. Scan the ranked
    /// candidates once, without changing their scores or fetching more rows.
    pub(crate) fn truncate_ranked(hits: &mut Vec<Self>, kind: CodeQueryKind, limit: usize) {
        if kind == CodeQueryKind::Callees
            && limit > 1
            && hits.len() > limit
            && let Some(index) =
                (limit..hits.len()).find(|&i| hits[i].is_stronger_callee_than(&hits[0]))
            && hits[1..limit]
                .iter()
                .all(|hit| hits[index].is_stronger_callee_than(hit))
        {
            hits.swap(limit - 1, index);
        }
        hits.truncate(limit);
    }

    /// A target may represent this caller only when it has a stronger binding
    /// in the same multi-line caller range and published source file.
    pub(crate) fn is_stronger_callee_than(&self, leading: &Self) -> bool {
        matches!(
            leading.edge_resolution_state.as_deref(),
            Some("unresolved" | "ambiguous")
        ) && leading.symbol_snapshot_id.is_none()
            && !leading.stale
            && self.edge_resolution_state.as_deref() == Some("resolved")
            && leading.call_site_bytes(CodeQueryKind::Callees).is_some()
            && self.call_site_bytes(CodeQueryKind::Callees).is_some()
            && self.byte_range != leading.byte_range
            && leading.retrieval_layers == [CodeRetrievalLayer::CallGraph]
            && self.retrieval_layers == leading.retrieval_layers
            && self
                .symbol_snapshot_id
                .as_deref()
                .is_some_and(|id| !id.is_empty())
            && self
                .canonical_symbol_id
                .as_deref()
                .is_some_and(|id| !id.is_empty())
            && matches!(
                (leading.edge_confidence_basis_points, self.edge_confidence_basis_points),
                (Some(weak), Some(strong)) if strong > weak
            )
            && leading.file_id.as_deref().is_some_and(|id| !id.is_empty())
            && leading.language_id == self.language_id
            && leading.line_range.start > 0
            && leading.line_range.start < leading.line_range.end
            && leading.line_range == self.line_range
            && leading.index_versions == self.index_versions
            && leading.staleness_hint == self.staleness_hint
            && !leading
                .staleness_hint
                .as_ref()
                .is_some_and(StalenessHint::requires_source_verification)
            && leading.same_undegraded_file(self)
    }

    /// Never trade evidence across a snapshot, file, freshness or diagnostic boundary.
    pub(crate) fn same_undegraded_file(&self, other: &Self) -> bool {
        self.path == other.path
            && self.file_id == other.file_id
            && self.same_undegraded_snapshot(other)
    }

    pub(crate) fn same_undegraded_snapshot(&self, other: &Self) -> bool {
        !self.query_degraded
            && !other.query_degraded
            && self.degraded_reason.is_none()
            && other.degraded_reason.is_none()
            && self.stale == other.stale
            && self.repository_id == other.repository_id
            && self.scope_id == other.scope_id
            && self.tree_hash == other.tree_hash
            && self.resolved_commit_sha == other.resolved_commit_sha
    }

    /// Keep the first site for every displayed target before repeated calls
    /// in the same window. Preserve the input rank within each group. A larger
    /// limit can trigger lexical completion, which must not evict precise sites.
    pub(crate) fn prioritize_call_windows(hits: &mut Vec<Self>, kind: CodeQueryKind) {
        if hits.len() < 2
            || !matches!(
                kind,
                CodeQueryKind::Callers | CodeQueryKind::Callees | CodeQueryKind::References
            )
        {
            return;
        }
        let mut seen = std::collections::HashSet::new();
        let repeats = hits
            .iter()
            .map(|hit| {
                hit.call_site_bytes(kind).is_some()
                    && !seen.insert((
                        hit.path.as_str(),
                        hit.line_range.start,
                        hit.excerpt.as_str(),
                        hit.edge_target_hint.as_deref(),
                    ))
            })
            .collect::<Vec<_>>();
        if !repeats.contains(&true) {
            return;
        }
        let mut ranked = Vec::with_capacity(hits.len());
        let mut further_sites = Vec::new();
        let mut text = Vec::new();
        for (hit, repeated) in hits.drain(..).zip(repeats) {
            if repeated {
                further_sites.push(hit);
            } else if hit.edge_kind.is_none()
                && hit
                    .retrieval_layers
                    .contains(&CodeRetrievalLayer::TextFallback)
            {
                text.push(hit);
            } else {
                ranked.push(hit);
            }
        }
        ranked.append(&mut further_sites);
        ranked.append(&mut text);
        *hits = ranked;
    }
}

/// One code location where a feature flag is defined, read, or guards code.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CodeFeatureFlagUsage {
    #[serde(default)]
    pub metadata: super::CodeConfigMetadata,
    pub usage_id: String,
    pub path: String,
    pub language_id: String,
    pub file_id: String,
    pub byte_range: RepositoryCodeRange,
    pub line_range: RepositoryCodeRange,
    pub edge_kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub related_symbol_snapshot_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub related_symbol_name: Option<String>,
    pub confidence_basis_points: u16,
    pub confidence_tier: String,
    pub excerpt: String,
}

/// Feature flag graph grouped by stable configuration source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CodeFeatureFlagGraph {
    /// Located evidence for each conflicting default, populated by consistency checks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conflicting_default_sources: Vec<CodeFeatureFlagUsage>,
    #[serde(default)]
    pub consistency_diagnostics: Vec<String>,
    #[serde(default)]
    pub analysis_complete: bool,
    pub feature_flag_id: String,
    pub name: String,
    pub source_kind: String,
    pub source_key: String,
    pub score: f64,
    pub usages: Vec<CodeFeatureFlagUsage>,
}
