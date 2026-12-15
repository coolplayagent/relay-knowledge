//! Builds bounded graph-aware code context packs and provenance.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    time::Instant,
};

use futures_util::{StreamExt, stream};

mod budget;
use budget::pack_to_budget;

#[cfg(test)]
#[path = "scope_tests.rs"]
mod scope_tests;

use crate::{
    api::{
        ApiError, CodeGraphContextResponse, CodeRepositoryFreshnessDiagnostics,
        CodeRepositoryFreshnessState, CodeRepositoryQueryResponse, CodeRepositoryScopeMetadata,
        RequestContext,
    },
    application::RelayKnowledgeService,
    domain::{
        BusinessKnowledgeQueryKind, BusinessKnowledgeQueryRequest, CodeGraphCodeExcerpt,
        CodeGraphContextBudget, CodeGraphContextPack, CodeGraphContextProvenance,
        CodeGraphContextRequest, CodeGraphImpactHint, CodeQueryKind, CodeRetrievalHit,
        CodeRetrievalLayer, CodeRetrievalRequest,
    },
};

const ENTRY_QUERY_KINDS: [CodeQueryKind; 2] = [CodeQueryKind::Definition, CodeQueryKind::Symbol];
const EXPANSION_QUERY_KINDS: [CodeQueryKind; 4] = [
    CodeQueryKind::References,
    CodeQueryKind::Callers,
    CodeQueryKind::Callees,
    CodeQueryKind::Imports,
];
// At most two independent projections per pack. Buffered streams preserve
// the request order even when SQLite read workers finish out of order.
const MAX_CONCURRENT_PROJECTIONS: usize = 2;
const MAX_CONTEXT_SEEDS: usize = 3;
const MAX_EXPANSION_LIMIT: usize = 4;

impl RelayKnowledgeService {
    /// Builds an agent-oriented codegraph context pack with bounded graph expansion.
    pub async fn codegraph_context(
        &self,
        request: CodeGraphContextRequest,
        context: RequestContext,
    ) -> Result<CodeGraphContextResponse, ApiError> {
        let started = Instant::now();
        let mut initial = CodeRetrievalRequest::new(
            request.query.clone(),
            request.repository.clone(),
            CodeQueryKind::Hybrid,
            request.limit,
            request.freshness_policy,
        )
        .map_err(|error| ApiError::invalid_argument(error.to_string()))?;
        initial.exclude_generated = request.exclude_generated;
        let mut primary = self.query_code_repository(initial, context.clone()).await?;
        let concurrency = projection_concurrency(&primary.results, primary.request.limit);
        let mut candidate_count = primary.results.len();
        let mut entry_points = Vec::new();
        push_unique_hits(&mut entry_points, std::mem::take(&mut primary.results));
        let context_request = pinned_context_request(&request, &primary.scope);
        let mut freshness_parts = Vec::new();
        let followup = ContextExpansion {
            service: self,
            primary: &primary,
            context: &context,
        };
        {
            let mut entries =
                stream::iter(ENTRY_QUERY_KINDS.map(|kind| followup.query(kind, None)))
                    .buffered(concurrency);
            while let Some(result) = entries.next().await {
                let response = result?;
                candidate_count = candidate_count.saturating_add(response.results.len());
                push_unique_hits(&mut entry_points, response.results);
                freshness_parts.push(response.freshness);
            }
        }
        let business_response = self
            .business_knowledge_query(
                BusinessKnowledgeQueryRequest::new(
                    context_request.repository.clone(),
                    None,
                    Some(primary.request.query.clone()),
                    BusinessKnowledgeQueryKind::All,
                    request.freshness_policy,
                    request.limit,
                )
                .map_err(|error| ApiError::invalid_argument(error.to_string()))?,
                context.clone(),
            )
            .await?;
        if business_response.scope.scope_id != primary.scope.scope_id
            || business_response.scope.resolved_commit_sha != primary.scope.resolved_commit_sha
        {
            return Err(ApiError::internal(
                "business and code context projections resolved to different repository snapshots",
            ));
        }
        let mut business_context = business_response.terms;
        candidate_count = candidate_count.saturating_add(business_context.len());
        for seed in business_mapping_seeds(&business_context) {
            let response = followup.query(CodeQueryKind::Hybrid, Some(&seed)).await?;
            candidate_count = candidate_count.saturating_add(response.results.len());
            push_unique_hits(&mut entry_points, response.results);
            freshness_parts.push(response.freshness);
        }
        let seeds = context_seeds(&entry_points, &primary.request.query);
        let mut related_symbols = Vec::new();
        let mut graph_paths = Vec::new();
        let mut context_roles = HashMap::new();

        {
            let mut queries = Vec::with_capacity(seeds.len() * EXPANSION_QUERY_KINDS.len());
            for seed in &seeds {
                for kind in EXPANSION_QUERY_KINDS {
                    queries.push(followup.query(kind, Some(seed)));
                }
            }
            let mut expansions = stream::iter(queries).buffered(concurrency).enumerate();
            while let Some((projection, result)) = expansions.next().await {
                let response = result?;
                candidate_count = candidate_count.saturating_add(response.results.len());
                let kind = response.request.code_query_kind;
                remember_context_roles(&mut context_roles, kind, projection, &response.results);
                if kind == CodeQueryKind::References {
                    push_unique_hits(&mut related_symbols, response.results);
                } else {
                    push_unique_hits(&mut graph_paths, response.results);
                }
                freshness_parts.push(response.freshness);
            }
        }
        let ambiguous_seeds = ambiguous_seed_count(&entry_points);
        CodeRetrievalHit::prioritize_call_windows(&mut related_symbols, CodeQueryKind::References);
        prioritize_graph_roles(&mut graph_paths, &context_roles);
        let count_truncated = select_entry_points(&mut entry_points, request.limit)
            | truncate_hits(&mut related_symbols, request.limit)
            | truncate_hits(&mut graph_paths, request.limit);
        let business_truncated =
            business_response.result.truncated || business_context.len() > request.limit;
        business_context.truncate(request.limit);
        apply_code_visibility(&mut entry_points, request.include_code);
        apply_code_visibility(&mut related_symbols, request.include_code);
        apply_code_visibility(&mut graph_paths, request.include_code);

        let mut pack = CodeGraphContextPack {
            business_context,
            code_excerpts: code_excerpts(
                request.include_code,
                &entry_points,
                &related_symbols,
                &graph_paths,
                &context_roles,
            ),
            impact_hints: impact_hints(&graph_paths, &context_roles),
            entry_points,
            related_symbols,
            graph_paths,
        };
        let (context_bytes, byte_truncated) = pack_to_budget(&mut pack, request.max_context_bytes);
        let truncated = count_truncated | business_truncated | byte_truncated;
        let retrieval_layers = retrieval_layers(&pack);
        let mut freshness = merge_context_freshness(primary.freshness, freshness_parts);
        freshness.merge_direct_source_read_paths(context_paths(&pack));
        let returned_count = pack.entry_points.len()
            + pack.related_symbols.len()
            + pack.graph_paths.len()
            + pack.code_excerpts.len()
            + pack.business_context.len();
        let mut diagnostics = vec![format!(
            "Expanded {} distinct seed(s) through references, callers, callees, and imports with bounded limits.",
            seeds.len()
        )];
        if ambiguous_seeds > 0 {
            diagnostics.push(format!(
                "{ambiguous_seeds} expansion name(s) match multiple canonical symbols. Verify the owner and path before attributing a call."
            ));
        }
        if concurrency == 1 {
            diagnostics.push(
                "Ambiguous symbols filled the primary result window. Follow-up queries ran sequentially to limit concurrent reads.".to_owned(),
            );
        }
        if count_truncated || business_truncated {
            diagnostics.push("Context pack was truncated to fit the requested limit.".to_owned());
        }
        if byte_truncated {
            diagnostics.push("Context pack was truncated to fit max_context_bytes.".to_owned());
        }

        Ok(CodeGraphContextResponse {
            metadata: primary.metadata,
            query: request.query.clone(),
            repository_scope: primary.scope,
            freshness,
            budget: CodeGraphContextBudget {
                limit: request.limit,
                max_context_bytes: request.max_context_bytes,
                candidate_count,
                returned_count,
                context_bytes,
                elapsed_ms: started.elapsed().as_millis().try_into().unwrap_or(u64::MAX),
            },
            truncated,
            retrieval_layers,
            request,
            pack,
            diagnostics,
        })
    }
}

struct ContextExpansion<'a> {
    service: &'a RelayKnowledgeService,
    primary: &'a CodeRepositoryQueryResponse,
    context: &'a RequestContext,
}

impl ContextExpansion<'_> {
    async fn query(
        &self,
        kind: CodeQueryKind,
        seed: Option<&str>,
    ) -> Result<CodeRepositoryQueryResponse, ApiError> {
        // Vary only the projection and seed. The primary request already contains
        // the served commit, narrowed selector and parsed inline qualifiers.
        let retrieval = expansion_request(&self.primary.request, kind, seed);
        self.service
            .query_pinned_code(retrieval, self.context.clone(), &self.primary.scope)
            .await
    }
}

fn expansion_request(
    primary: &CodeRetrievalRequest,
    kind: CodeQueryKind,
    seed: Option<&str>,
) -> CodeRetrievalRequest {
    let mut retrieval = primary.clone();
    retrieval.code_query_kind = kind;
    if let Some(seed) = seed {
        retrieval.query = seed.to_owned();
        retrieval.limit = retrieval.limit.min(MAX_EXPANSION_LIMIT);
        retrieval.query_kind_filters.clear();
        retrieval.query_name_substrings.clear();
    }
    retrieval
}

fn pinned_context_request(
    original: &CodeGraphContextRequest,
    primary_scope: &CodeRepositoryScopeMetadata,
) -> CodeGraphContextRequest {
    let mut pinned = original.clone();
    if !primary_scope.resolved_commit_sha.is_empty() {
        pinned.repository.ref_selector = primary_scope.resolved_commit_sha.clone();
    }
    pinned
}

fn context_seeds(entry_points: &[CodeRetrievalHit], fallback: &str) -> Vec<String> {
    // The hits are already score ordered. Different locations (including
    // overloads) can produce the same query for all four expansion kinds.
    let mut seeds = Vec::with_capacity(MAX_CONTEXT_SEEDS);
    for hit in entry_points.iter().take(MAX_CONTEXT_SEEDS) {
        let seed = seed_query(hit, fallback);
        if !seeds.contains(&seed) {
            seeds.push(seed);
        }
    }
    seeds
}

/// A full result window with multiple owners of the same search name can
/// cause overlapping broad reads on separate SQLite connections. Apply
/// backpressure before scheduling follow-ups, without changing their inputs
/// or limits. A repeated location of one symbol is not evidence of fan-out.
fn projection_concurrency(primary: &[CodeRetrievalHit], limit: usize) -> usize {
    if primary.len() >= limit && ambiguous_seed_count(primary) > 0 {
        1
    } else {
        MAX_CONCURRENT_PROJECTIONS
    }
}

fn ambiguous_seed_count(hits: &[CodeRetrievalHit]) -> usize {
    let mut owners = HashMap::<&str, HashSet<&str>>::new();
    for hit in hits.iter().take(MAX_CONTEXT_SEEDS) {
        if let Some(id) = hit.canonical_symbol_id.as_deref()
            && let Some(tail) = extract_searchable_symbol_tail(id)
        {
            owners.entry(tail).or_default().insert(id);
        }
    }
    owners.values().filter(|ids| ids.len() > 1).count()
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct ContextRole {
    kind: CodeQueryKind,
    projection: usize,
}

/// Reserve a representative of each direction before admitting extra sites.
/// Only a better-supported target of the same callee query and caller range
/// may take that direction's first slot. Keep all scores and remaining order.
fn prioritize_graph_roles(
    hits: &mut Vec<CodeRetrievalHit>,
    roles: &HashMap<HitIdentity, ContextRole>,
) {
    // Per-projection diversity can be lost when multiple scored lists merge.
    // Both directions share the call-graph layer and the same site identity.
    CodeRetrievalHit::prioritize_call_windows(hits, CodeQueryKind::Callees);
    let mut classified = hits
        .drain(..)
        .map(|hit| (roles.get(&hit_key(&hit)).copied(), hit))
        .collect::<Vec<_>>();
    if let Some(first) = classified
        .iter()
        .position(|(role, _)| role.is_some_and(|r| r.kind == CodeQueryKind::Callees))
    {
        let (role, leading) = &classified[first];
        if let Some(offset) = classified[first + 1..]
            .iter()
            .position(|(other, hit)| other == role && hit.is_stronger_callee_than(leading))
        {
            classified[first..=first + 1 + offset].rotate_right(1);
        }
    }
    let mut represented = HashSet::new();
    let mut remainder = Vec::new();
    for (role, hit) in classified {
        if represented.insert(role.as_ref().map(context_role_relationship)) {
            hits.push(hit);
        } else {
            remainder.push(hit);
        }
    }
    hits.extend(remainder);
}

fn push_unique_hits(target: &mut Vec<CodeRetrievalHit>, hits: Vec<CodeRetrievalHit>) {
    let mut keys = target.iter().map(hit_key).collect::<HashSet<_>>();
    for hit in hits {
        if keys.insert(hit_key(&hit)) {
            target.push(hit);
        }
    }
    target.sort_by(|left, right| right.score.total_cmp(&left.score));
}

/// A boosted text occurrence can refer to a symbol without locating its
/// declaration. Keep the symbol's rank and change only which of its own
/// locations comes first. The entry limit is 20 and upstream projections
/// contribute at most 3 * 20 + 3 * 4 candidates before deduplication.
fn select_entry_points(hits: &mut Vec<CodeRetrievalHit>, limit: usize) -> bool {
    use CodeRetrievalLayer::{Definition, Symbol, TextFallback};
    for index in 0..hits.len().min(limit) {
        let occurrence = &hits[index];
        if !occurrence.retrieval_layers.contains(&TextFallback)
            || occurrence.retrieval_layers.contains(&Symbol)
            || occurrence
                .symbol_snapshot_id
                .as_deref()
                .is_none_or(str::is_empty)
            || occurrence
                .canonical_symbol_id
                .as_deref()
                .is_none_or(str::is_empty)
            || occurrence.edge_kind.is_some()
        {
            continue;
        }
        if let Some(offset) = hits[index + 1..].iter().position(|candidate| {
            candidate.symbol_snapshot_id == occurrence.symbol_snapshot_id
                && candidate.canonical_symbol_id == occurrence.canonical_symbol_id
                && candidate.same_undegraded_file(occurrence)
                && candidate.edge_kind.is_none()
                && (candidate.retrieval_layers.contains(&Definition)
                    || candidate.retrieval_layers.contains(&Symbol))
                && !candidate.retrieval_layers.contains(&TextFallback)
                && candidate.byte_range.start < candidate.byte_range.end
        }) {
            hits.swap(index, index + 1 + offset);
        }
    }
    truncate_hits(hits, limit)
}

fn truncate_hits(hits: &mut Vec<CodeRetrievalHit>, limit: usize) -> bool {
    if hits.len() > limit {
        hits.truncate(limit);
        true
    } else {
        false
    }
}

fn remember_context_roles(
    roles: &mut HashMap<HitIdentity, ContextRole>,
    kind: CodeQueryKind,
    projection: usize,
    hits: &[CodeRetrievalHit],
) {
    for hit in hits {
        roles
            .entry(hit_key(hit))
            .or_insert(ContextRole { kind, projection });
    }
}

#[derive(Debug, Eq, Hash, PartialEq)]
struct HitIdentity {
    path: String,
    lines: (u32, u32),
    bytes: (u32, u32),
    symbol: Option<String>,
    edge: Option<String>,
    target: Option<String>,
}

fn hit_key(hit: &CodeRetrievalHit) -> HitIdentity {
    HitIdentity {
        path: hit.path.clone(),
        lines: (hit.line_range.start, hit.line_range.end),
        bytes: (hit.byte_range.start, hit.byte_range.end),
        symbol: hit.symbol_snapshot_id.clone(),
        edge: hit.edge_kind.clone(),
        target: hit.edge_target_hint.clone(),
    }
}

fn seed_query(hit: &CodeRetrievalHit, fallback: &str) -> String {
    hit.canonical_symbol_id
        .as_deref()
        .and_then(extract_searchable_symbol_tail)
        .unwrap_or(fallback)
        .to_owned()
}

fn extract_searchable_symbol_tail(value: &str) -> Option<&str> {
    value
        .rsplit([':', '/', '#', '.', '@', '[', ']'])
        .find(|part| part.chars().any(|character| character.is_alphanumeric()))
}

fn apply_code_visibility(hits: &mut [CodeRetrievalHit], include_code: bool) {
    if include_code {
        return;
    }
    for hit in hits {
        hit.excerpt.clear();
    }
}

fn code_excerpts(
    include_code: bool,
    entry_points: &[CodeRetrievalHit],
    related_symbols: &[CodeRetrievalHit],
    graph_paths: &[CodeRetrievalHit],
    context_roles: &HashMap<HitIdentity, ContextRole>,
) -> Vec<CodeGraphCodeExcerpt> {
    if !include_code {
        return Vec::new();
    }
    entry_points
        .iter()
        .chain(related_symbols)
        .chain(graph_paths)
        .filter(|hit| !hit.excerpt.trim().is_empty())
        .map(|hit| CodeGraphCodeExcerpt {
            path: hit.path.clone(),
            language_id: hit.language_id.clone(),
            line_range: hit.line_range.clone(),
            symbol_snapshot_id: hit.symbol_snapshot_id.clone(),
            provenance: CodeGraphContextProvenance {
                query_kind: provenance_kind(hit, context_roles),
                retrieval_layers: hit.retrieval_layers.clone(),
                score: hit.score,
            },
            excerpt: hit.excerpt.clone(),
        })
        .collect()
}

fn impact_hints(
    graph_paths: &[CodeRetrievalHit],
    context_roles: &HashMap<HitIdentity, ContextRole>,
) -> Vec<CodeGraphImpactHint> {
    graph_paths
        .iter()
        .map(|hit| CodeGraphImpactHint {
            path: hit.path.clone(),
            line_range: hit.line_range.clone(),
            call_site_line_range: None,
            relationship: context_roles
                .get(&hit_key(hit))
                .map(context_role_relationship)
                .or(hit.edge_kind.as_deref())
                .unwrap_or_else(|| relationship_from_layers(&hit.retrieval_layers))
                .to_owned(),
            symbol_snapshot_id: hit.symbol_snapshot_id.clone(),
            retrieval_layers: hit.retrieval_layers.clone(),
            score: hit.score,
        })
        .collect()
}

fn provenance_kind(
    hit: &CodeRetrievalHit,
    context_roles: &HashMap<HitIdentity, ContextRole>,
) -> CodeQueryKind {
    if let Some(role) = context_roles.get(&hit_key(hit)) {
        role.kind
    } else if hit
        .retrieval_layers
        .contains(&CodeRetrievalLayer::Reference)
    {
        CodeQueryKind::References
    } else if hit
        .retrieval_layers
        .contains(&CodeRetrievalLayer::CallGraph)
    {
        CodeQueryKind::Callers
    } else if hit
        .retrieval_layers
        .contains(&CodeRetrievalLayer::ImportGraph)
    {
        CodeQueryKind::Imports
    } else if hit
        .retrieval_layers
        .contains(&CodeRetrievalLayer::Definition)
    {
        CodeQueryKind::Definition
    } else if hit.retrieval_layers.contains(&CodeRetrievalLayer::Symbol) {
        CodeQueryKind::Symbol
    } else {
        CodeQueryKind::Hybrid
    }
}

fn context_role_relationship(role: &ContextRole) -> &'static str {
    match role.kind {
        CodeQueryKind::References => "reference",
        CodeQueryKind::Callers => "caller",
        CodeQueryKind::Callees => "callee",
        CodeQueryKind::Imports => "import",
        _ => "context",
    }
}

fn relationship_from_layers(layers: &[CodeRetrievalLayer]) -> &'static str {
    if layers.contains(&CodeRetrievalLayer::CallGraph) {
        "call_graph"
    } else if layers.contains(&CodeRetrievalLayer::ImportGraph) {
        "import_graph"
    } else if layers.contains(&CodeRetrievalLayer::Reference) {
        "reference"
    } else {
        "related"
    }
}

fn merge_context_freshness(
    mut primary: CodeRepositoryFreshnessDiagnostics,
    parts: Vec<CodeRepositoryFreshnessDiagnostics>,
) -> CodeRepositoryFreshnessDiagnostics {
    for freshness in parts {
        primary
            .content_integrity
            .merge(&freshness.content_integrity);
        primary.state = worse_freshness_state(primary.state, freshness.state);
        primary.scope_stale |= freshness.scope_stale;
        primary.direct_source_read_required |= freshness.direct_source_read_required;
        primary.index_lag.requested_ref_indexed &= freshness.index_lag.requested_ref_indexed;
        primary.index_lag.pending_task_count = primary
            .index_lag
            .pending_task_count
            .max(freshness.index_lag.pending_task_count);
        primary.index_lag.pending_file_count = max_optional_usize(
            primary.index_lag.pending_file_count,
            freshness.index_lag.pending_file_count,
        );
        primary.pending.active_for_repository |= freshness.pending.active_for_repository;
        primary.pending.active_matches_request |= freshness.pending.active_matches_request;
        primary.pending.queue_depth = primary
            .pending
            .queue_depth
            .max(freshness.pending.queue_depth);
        primary.pending.queued_task_count = primary
            .pending
            .queued_task_count
            .max(freshness.pending.queued_task_count);
        primary.pending.running_task_count = primary
            .pending
            .running_task_count
            .max(freshness.pending.running_task_count);
        primary.pending.retrying_task_count = primary
            .pending
            .retrying_task_count
            .max(freshness.pending.retrying_task_count);
        primary.pending.dead_letter_task_count = primary
            .pending
            .dead_letter_task_count
            .max(freshness.pending.dead_letter_task_count);
        primary.pending.running_lease_count = primary
            .pending
            .running_lease_count
            .max(freshness.pending.running_lease_count);
        primary.stale_reason = merge_reason(primary.stale_reason.take(), freshness.stale_reason);
        primary.degraded_reason =
            merge_reason(primary.degraded_reason.take(), freshness.degraded_reason);
        primary.merge_direct_source_read_paths(freshness.direct_source_read_paths);
    }
    primary
}

fn worse_freshness_state(
    left: CodeRepositoryFreshnessState,
    right: CodeRepositoryFreshnessState,
) -> CodeRepositoryFreshnessState {
    if freshness_state_rank(left) >= freshness_state_rank(right) {
        left
    } else {
        right
    }
}

fn freshness_state_rank(state: CodeRepositoryFreshnessState) -> u8 {
    match state {
        CodeRepositoryFreshnessState::Fresh => 0,
        CodeRepositoryFreshnessState::Degraded => 1,
        CodeRepositoryFreshnessState::Stale => 2,
        CodeRepositoryFreshnessState::Pending => 3,
    }
}

fn max_optional_usize(left: Option<usize>, right: Option<usize>) -> Option<usize> {
    match (left, right) {
        (Some(left), Some(right)) => Some(left.max(right)),
        (Some(value), None) | (None, Some(value)) => Some(value),
        (None, None) => None,
    }
}

fn merge_reason(left: Option<String>, right: Option<String>) -> Option<String> {
    match (left, right) {
        (Some(left), Some(right)) if left == right => Some(left),
        (Some(left), Some(right)) => Some(format!("{left}; {right}")),
        (Some(reason), None) | (None, Some(reason)) => Some(reason),
        (None, None) => None,
    }
}

fn business_mapping_seeds(terms: &[crate::domain::BusinessTerm]) -> Vec<String> {
    let mut seeds = BTreeSet::new();
    for mapping in terms.iter().flat_map(|term| &term.mappings) {
        if let Some(resolved_id) = mapping.resolved_id.as_ref() {
            seeds.insert(resolved_id.clone());
        }
        seeds.insert(mapping.target_hint.clone());
        if seeds.len() >= MAX_CONTEXT_SEEDS {
            break;
        }
    }
    seeds.into_iter().take(MAX_CONTEXT_SEEDS).collect()
}

fn retrieval_layers(pack: &CodeGraphContextPack) -> Vec<CodeRetrievalLayer> {
    let mut layers = BTreeSet::new();
    for hit in pack
        .entry_points
        .iter()
        .chain(&pack.related_symbols)
        .chain(&pack.graph_paths)
    {
        for layer in &hit.retrieval_layers {
            layers.insert(layer.as_str());
        }
    }

    layers
        .into_iter()
        .filter_map(layer_from_str)
        .collect::<Vec<_>>()
}

fn layer_from_str(value: &str) -> Option<CodeRetrievalLayer> {
    match value {
        "lexical" => Some(CodeRetrievalLayer::Lexical),
        "symbol" => Some(CodeRetrievalLayer::Symbol),
        "definition" => Some(CodeRetrievalLayer::Definition),
        "reference" => Some(CodeRetrievalLayer::Reference),
        "call_graph" => Some(CodeRetrievalLayer::CallGraph),
        "import_graph" => Some(CodeRetrievalLayer::ImportGraph),
        "sbom" => Some(CodeRetrievalLayer::Sbom),
        "impact" => Some(CodeRetrievalLayer::Impact),
        "text_fallback" => Some(CodeRetrievalLayer::TextFallback),
        _ => None,
    }
}

fn context_paths(pack: &CodeGraphContextPack) -> Vec<String> {
    let mut paths = pack
        .entry_points
        .iter()
        .chain(&pack.related_symbols)
        .chain(&pack.graph_paths)
        .map(|hit| hit.path.clone())
        .collect::<BTreeSet<_>>();
    for mapping in pack.business_context.iter().flat_map(|term| &term.mappings) {
        if mapping.target_kind() == crate::domain::TechnicalTargetKind::File {
            paths.insert(mapping.target_hint.clone());
        }
        if let Some(path) = mapping.definition.path.as_ref() {
            paths.insert(path.clone());
        }
    }
    paths.into_iter().collect()
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
