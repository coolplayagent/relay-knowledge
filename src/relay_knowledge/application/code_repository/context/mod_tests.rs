// Direct tests for context expansion, budgeting, and provenance.

use super::*;
use crate::{
    api::{CodeRepositoryIndexLag, CodeRepositoryPendingIndexWork, CodeRepositoryScopeMetadata},
    domain::{CodeRepositorySelector, FreshnessPolicy, RepositoryCodeRange},
};

#[test]
fn context_roles_preserve_edge_kind_and_drive_provenance_and_hints() {
    let mut hit = call_graph_hit();
    hit.edge_kind = Some("call".to_owned());
    let mut roles = HashMap::new();
    remember_context_roles(&mut roles, CodeQueryKind::Callees, 0, &[hit.clone()]);
    let excerpts = code_excerpts(true, &[], &[], &[hit.clone()], &roles);
    let hints = impact_hints(&[hit.clone()], &roles);

    assert_eq!(hit.edge_kind.as_deref(), Some("call"));
    assert_eq!(provenance_kind(&hit, &roles), CodeQueryKind::Callees);
    assert_eq!(excerpts[0].provenance.query_kind, CodeQueryKind::Callees);
    assert_eq!(hints[0].relationship, "callee");
}

#[test]
fn count_truncation_reports_when_unique_hits_exceed_limit() {
    let mut hits = vec![call_graph_hit(), call_graph_hit_at("src/main.rs")];

    assert!(truncate_hits(&mut hits, 1));
    assert_eq!(hits.len(), 1);
}

#[test]
fn pinned_context_request_uses_primary_served_commit_for_followups() {
    let request = CodeGraphContextRequest::new(
        CodeRepositorySelector::new("repo", "HEAD", Vec::new(), Vec::new()).unwrap(),
        "retry policy",
        3,
        FreshnessPolicy::AllowStale,
        1024,
        true,
        false,
    )
    .unwrap();

    let pinned = pinned_context_request(&request, &scope_metadata("commit-a"));

    assert_eq!(pinned.repository.ref_selector, "commit-a");
    assert_eq!(request.repository.ref_selector, "HEAD");
}

#[test]
fn context_freshness_merges_degraded_expansion_state_and_reason() {
    let primary = freshness(CodeRepositoryFreshnessState::Fresh, None, Vec::new());
    let degraded = freshness(
        CodeRepositoryFreshnessState::Degraded,
        Some("parser degraded"),
        vec!["src/lib.rs".to_owned()],
    );

    let merged = merge_context_freshness(primary, vec![degraded]);

    assert_eq!(merged.state, CodeRepositoryFreshnessState::Degraded);
    assert_eq!(merged.degraded_reason.as_deref(), Some("parser degraded"));
    assert_eq!(merged.direct_source_read_paths, ["src/lib.rs"]);
}

#[test]
fn budget_truncation_keeps_impact_hints_aligned_with_graph_paths() {
    let graph_paths = (0..12)
        .map(|index| call_graph_hit_at(&format!("src/path_{index}.rs")))
        .collect::<Vec<_>>();
    let mut pack = CodeGraphContextPack {
        business_context: Vec::new(),
        entry_points: Vec::new(),
        related_symbols: Vec::new(),
        impact_hints: impact_hints(&graph_paths, &HashMap::new()),
        code_excerpts: Vec::new(),
        graph_paths,
    };

    assert!(pack_to_budget(&mut pack, 1024).1);
    assert!(serde_json::to_vec(&pack).unwrap().len() <= 1024);
    assert_eq!(pack.impact_hints.len(), pack.graph_paths.len());
    for hint in &pack.impact_hints {
        assert!(pack.graph_paths.iter().any(|hit| hit.path == hint.path));
    }
}

#[test]
fn budget_truncation_clears_hit_excerpts_before_dropping_evidence() {
    let mut hit = call_graph_hit();
    hit.excerpt = "x".repeat(5000);
    let mut pack = CodeGraphContextPack {
        business_context: Vec::new(),
        entry_points: vec![hit],
        related_symbols: Vec::new(),
        graph_paths: Vec::new(),
        impact_hints: Vec::new(),
        code_excerpts: code_excerpts(true, &[call_graph_hit()], &[], &[], &HashMap::new()),
    };

    assert!(pack_to_budget(&mut pack, 1024).1);
    assert_eq!(pack.entry_points.len(), 1);
    assert!(pack.entry_points[0].excerpt.is_empty());
    assert!(serde_json::to_vec(&pack).unwrap().len() <= 1024);
}

#[test]
fn budget_truncation_preserves_entry_excerpt_before_expansion_evidence() {
    let mut entry = call_graph_hit_at("src/context.rs");
    entry.excerpt = "pub struct AgentContextPackBuilder;".to_owned();
    let graph_paths = (0..8)
        .map(|index| {
            let mut hit = call_graph_hit_at(&format!("src/expansion_{index}.rs"));
            hit.excerpt = "x".repeat(3000);
            hit
        })
        .collect::<Vec<_>>();
    let mut pack = CodeGraphContextPack {
        business_context: Vec::new(),
        entry_points: vec![entry],
        related_symbols: Vec::new(),
        impact_hints: impact_hints(&graph_paths, &HashMap::new()),
        code_excerpts: Vec::new(),
        graph_paths,
    };

    assert!(pack_to_budget(&mut pack, 2048).1);
    assert_eq!(pack.entry_points.len(), 1);
    assert!(
        pack.entry_points[0]
            .excerpt
            .contains("AgentContextPackBuilder")
    );
    assert!(serde_json::to_vec(&pack).unwrap().len() <= 2048);
}

#[test]
fn expansion_queries_carry_inline_scope_filters_without_kind_or_name_terms() {
    let source = CodeRetrievalRequest::new(
        "path:src lang:rust name:Retry kind:function retry policy",
        CodeRepositorySelector::new("repo", "HEAD", Vec::new(), Vec::new()).unwrap(),
        CodeQueryKind::Hybrid,
        3,
        crate::domain::FreshnessPolicy::AllowStale,
    )
    .unwrap();
    let entry = expansion_request(&source, CodeQueryKind::Definition, None);
    assert_eq!(entry.query_kind_filters, ["function"]);
    assert_eq!(entry.query_name_substrings, ["Retry"]);
    let target = expansion_request(&source, CodeQueryKind::References, Some("RetryPolicy"));
    assert_eq!(target.query, "RetryPolicy");
    assert_eq!(target.query_path_substrings, ["src"]);
    assert_eq!(target.query_language_filters, ["rust"]);
    assert!(target.query_kind_filters.is_empty());
    assert!(target.query_name_substrings.is_empty());
}

fn call_graph_hit() -> CodeRetrievalHit {
    call_graph_hit_at("src/lib.rs")
}

pub(super) fn call_graph_hit_at(path: &str) -> CodeRetrievalHit {
    CodeRetrievalHit {
        query_degraded: false,
        repository_id: "repo".to_owned(),
        scope_id: "scope".to_owned(),
        resolved_commit_sha: "commit".to_owned(),
        tree_hash: "tree".to_owned(),
        path: path.to_owned(),
        language_id: "rust".to_owned(),
        byte_range: RepositoryCodeRange { start: 0, end: 1 },
        line_range: RepositoryCodeRange { start: 1, end: 1 },
        symbol_snapshot_id: None,
        canonical_symbol_id: None,
        file_id: None,
        retrieval_layers: vec![CodeRetrievalLayer::CallGraph],
        index_versions: Vec::new(),
        stale: false,
        staleness_hint: None,
        degraded_reason: None,
        edge_kind: None,
        edge_resolution_state: None,
        edge_target_hint: None,
        edge_confidence_basis_points: None,
        edge_confidence_tier: None,
        score: 1.0,
        excerpt: "call();".to_owned(),
    }
}

fn scope_metadata(resolved_commit_sha: &str) -> CodeRepositoryScopeMetadata {
    CodeRepositoryScopeMetadata {
        scope_id: "scope".to_owned(),
        repository_id: "repo".to_owned(),
        alias: "repo".to_owned(),
        requested_ref: "HEAD".to_owned(),
        resolved_commit_sha: resolved_commit_sha.to_owned(),
        tree_hash: "tree".to_owned(),
        path_filters: Vec::new(),
        language_filters: Vec::new(),
        indexed_file_count: 1,
        index_versions: Vec::new(),
        stale: false,
    }
}

fn freshness(
    state: CodeRepositoryFreshnessState,
    degraded_reason: Option<&str>,
    direct_source_read_paths: Vec<String>,
) -> CodeRepositoryFreshnessDiagnostics {
    CodeRepositoryFreshnessDiagnostics {
        content_integrity: Default::default(),
        state,
        freshness_policy: FreshnessPolicy::AllowStale,
        graph_version: 1,
        source_scope: Some("scope".to_owned()),
        scope_stale: matches!(
            state,
            CodeRepositoryFreshnessState::Stale | CodeRepositoryFreshnessState::Pending
        ),
        stale_reason: None,
        degraded_reason: degraded_reason.map(str::to_owned),
        index_lag: CodeRepositoryIndexLag {
            requested_ref: "HEAD".to_owned(),
            requested_resolved_ref: "commit".to_owned(),
            served_ref: "commit".to_owned(),
            requested_ref_indexed: true,
            pending_file_count: None,
            pending_task_count: 0,
        },
        pending: CodeRepositoryPendingIndexWork::default(),
        cursor: None,
        direct_source_read_required: false,
        direct_source_read_paths,
        agent_instructions: Vec::new(),
    }
}

#[test]
fn expansion_deduplicates_effective_queries_in_rank_order_without_broadening_the_seed_window() {
    let mut hits = (0..4)
        .map(|i| call_graph_hit_at(&format!("src/{i}.rs")))
        .collect::<Vec<_>>();
    hits[0].canonical_symbol_id = Some("net::transport::retry".into());
    hits[1].canonical_symbol_id = Some("lib::retry".into());
    hits[3].canonical_symbol_id = Some("unrelated".into());
    assert_eq!(context_seeds(&hits, "fallback"), ["retry", "fallback"]);
    hits[2].canonical_symbol_id = Some("scope::Retry".into());
    assert_eq!(context_seeds(&hits, "fallback"), ["retry", "Retry"]);
    assert!(context_seeds(&[], "missing").is_empty());
}

#[test]
fn distinct_calls_on_one_line_keep_their_locations_targets_and_provenance() {
    let mut first = call_graph_hit();
    first.edge_kind = Some("call".into());
    first.edge_target_hint = Some("left".into());
    let mut second = first.clone();
    second.edge_target_hint = Some("right".into());
    let mut third = first.clone();
    third.byte_range = RepositoryCodeRange { start: 14, end: 19 };
    let mut roles = HashMap::new();
    remember_context_roles(
        &mut roles,
        CodeQueryKind::Callers,
        0,
        std::slice::from_ref(&first),
    );
    remember_context_roles(
        &mut roles,
        CodeQueryKind::Callees,
        1,
        &[second.clone(), third.clone()],
    );
    let mut hits = vec![first.clone()];
    push_unique_hits(&mut hits, vec![first, second, third]);
    assert_eq!(hits.len(), 3);
    let hints = impact_hints(&hits, &roles);
    assert_eq!(
        hints
            .iter()
            .map(|hint| hint.relationship.as_str())
            .collect::<Vec<_>>(),
        ["caller", "callee", "callee"]
    );
}

#[test]
fn code_index_persistence_performance_suite_context_expands_distinct_seeds_once_and_keeps_edge_roles()
 {
    let mut entries = Vec::new();
    for location in ["ownership", "cache", "store"] {
        let mut hit = call_graph_hit_at(&format!("{location}.rs"));
        hit.canonical_symbol_id = Some(format!("repo://fixture/{location}::load"));
        entries.push(hit);
    }
    assert_eq!(context_seeds(&entries, "load"), ["load"]);
    assert_eq!(ambiguous_seed_count(&entries), 1);
    // A saturated window and ambiguous identity are both needed to serialize.
    assert_eq!(projection_concurrency(&entries, 3), 1);
    assert_eq!(projection_concurrency(&entries, 4), 2);
    assert_eq!(projection_concurrency(&entries[..1], 1), 2);
    let same_owner = vec![entries[0].clone(); 3];
    assert_eq!(projection_concurrency(&same_owner, 3), 2);
    let mut distinct = entries.clone();
    distinct[0].canonical_symbol_id = Some("repo://fixture/ownership::read".into());
    distinct[1].canonical_symbol_id = Some("repo://fixture/cache::read_line".into());
    assert_eq!(projection_concurrency(&distinct, 3), 2);
    // Beyond the expansion window, a name collision cannot broaden this batch.
    distinct.push(entries[0].clone());
    assert_eq!(projection_concurrency(&distinct, 4), 2);
    assert_eq!(
        ambiguous_seed_count(&[entries[0].clone(), entries[0].clone()]),
        0
    );
    let mut roles = HashMap::new();
    let kinds = [
        CodeQueryKind::Callees,
        CodeQueryKind::Callees,
        CodeQueryKind::Callers,
        CodeQueryKind::Callees,
        CodeQueryKind::Imports,
    ];
    let mut paths = Vec::new();
    for (index, kind) in kinds.into_iter().enumerate() {
        let mut hit = call_graph_hit_at(&format!("src/{index}.rs"));
        hit.score = 10.0 - index as f64;
        remember_context_roles(&mut roles, kind, index, std::slice::from_ref(&hit));
        paths.push(hit);
    }
    prioritize_graph_roles(&mut paths, &roles);
    assert_eq!(
        paths.iter().map(|hit| hit.score).collect::<Vec<_>>(),
        [10.0, 8.0, 6.0, 9.0, 7.0]
    );
    truncate_hits(&mut paths, 3);
    assert_eq!(
        impact_hints(&paths, &roles)
            .iter()
            .map(|hint| hint.relationship.as_str())
            .collect::<Vec<_>>(),
        ["callee", "caller", "import"]
    );
}

fn competing_callees() -> (CodeRetrievalHit, CodeRetrievalHit) {
    let mut weak = call_graph_hit();
    weak.file_id = Some("source".into());
    weak.line_range = RepositoryCodeRange { start: 4, end: 11 };
    weak.edge_kind = Some("call".into());
    weak.edge_target_hint = Some("Collection::empty".into());
    weak.edge_resolution_state = Some("unresolved".into());
    weak.edge_confidence_tier = Some("extracted".into());
    weak.edge_confidence_basis_points = Some(2_500);
    weak.score = 12.0;
    let mut strong = weak.clone();
    strong.byte_range = RepositoryCodeRange { start: 72, end: 78 };
    strong.edge_target_hint = Some("append".into());
    strong.edge_resolution_state = Some("resolved".into());
    strong.edge_confidence_tier = Some("inferred".into());
    strong.edge_confidence_basis_points = Some(8_000);
    strong.symbol_snapshot_id = Some("symbol:append".into());
    strong.canonical_symbol_id = Some("lib::append".into());
    strong.score = 6.0;
    (weak, strong)
}

#[test]
fn code_index_persistence_performance_suite_context_keeps_a_bound_callee_and_direction_order() {
    let (weak, strong) = competing_callees();
    let mut caller = call_graph_hit_at("src/caller.rs");
    caller.score = 11.0;
    let mut later = strong.clone();
    later.score = 5.0;
    later.byte_range = RepositoryCodeRange { start: 87, end: 93 };
    let mut extra = weak.clone();
    extra.score = 10.0;
    extra.byte_range = RepositoryCodeRange { start: 37, end: 42 };
    let mut paths = vec![weak, caller, extra, strong, later];
    let mut roles = HashMap::new();
    remember_context_roles(&mut roles, CodeQueryKind::Callers, 0, &paths[1..2]);
    remember_context_roles(&mut roles, CodeQueryKind::Callees, 1, &paths);
    prioritize_graph_roles(&mut paths, &roles);
    assert_eq!(
        paths.iter().map(|h| h.score).collect::<Vec<_>>(),
        [6.0, 11.0, 12.0, 10.0, 5.0]
    );
    assert!(truncate_hits(&mut paths, 2));
    let hints = impact_hints(&paths, &roles);
    assert_eq!(hints[0].relationship, "callee");
    assert_eq!(
        hints[0].symbol_snapshot_id.as_deref(),
        Some("symbol:append")
    );
    assert_eq!(hints[0].score, paths[0].score);
    assert_eq!(hints[1].relationship, "caller");
}

#[test]
fn callee_selection_respects_projection_snapshot_and_proof_boundaries() {
    let (weak, strong) = competing_callees();
    assert!(strong.is_stronger_callee_than(&weak));
    for (kind, projection) in [(CodeQueryKind::Callees, 2), (CodeQueryKind::Callers, 1)] {
        let mut paths = vec![weak.clone(), strong.clone()];
        let mut roles = HashMap::new();
        remember_context_roles(&mut roles, kind, 1, &paths[..1]);
        remember_context_roles(&mut roles, kind, projection, &paths[1..]);
        prioritize_graph_roles(&mut paths, &roles);
        assert_eq!(paths[0].score, weak.score);
    }
    for change in 0..22 {
        let (mut first, mut candidate) = competing_callees();
        match change {
            0 => first.edge_resolution_state = Some("resolved".into()),
            1 => first.symbol_snapshot_id = Some("other".into()),
            2 => first.stale = true,
            3 => first.edge_kind = Some("reference".into()),
            4 => candidate.edge_kind = None,
            5 => candidate.edge_resolution_state = Some("ambiguous".into()),
            6 => candidate.symbol_snapshot_id = Some(String::new()),
            7 => candidate.canonical_symbol_id = None,
            8 => candidate.edge_confidence_basis_points = first.edge_confidence_basis_points,
            9 => first.file_id = None,
            10 => candidate.language_id = "other".into(),
            11 => first.line_range.start = 0,
            12 => first.line_range.end = first.line_range.start,
            13 => candidate.line_range.start += 1,
            14 => candidate.scope_id = "another".into(),
            15 => candidate.query_degraded = true,
            16 => candidate
                .retrieval_layers
                .push(CodeRetrievalLayer::Definition),
            17 => candidate.byte_range = first.byte_range.clone(),
            18 => candidate.byte_range.end = candidate.byte_range.start,
            19 => candidate.index_versions.push("older".to_owned()),
            20 => candidate.staleness_hint = Some(crate::domain::StalenessHint::Fresh),
            _ => {
                first.staleness_hint = Some(crate::domain::StalenessHint::PendingIndex {});
                candidate.staleness_hint = first.staleness_hint.clone();
            }
        }
        assert!(!candidate.is_stronger_callee_than(&first), "{change}");
    }
}

#[test]
fn ranked_expansion_preserves_the_leader_and_only_replaces_a_uniform_unbound_tail() {
    use CodeQueryKind::{Callees, Callers, Hybrid};

    let (first, bound) = competing_callees();
    let mut next = first.clone();
    next.edge_target_hint = Some("Bus::open".into());
    next.edge_resolution_state = Some("ambiguous".into());
    next.byte_range = RepositoryCodeRange { start: 55, end: 59 };
    next.score = 10.0;
    let mut elsewhere = bound.clone();
    elsewhere.path = "src/other.rs".into();
    elsewhere.score = 9.0;
    let candidates = vec![first.clone(), next.clone(), elsewhere, bound.clone()];
    for (kind, limit) in [
        (Callees, 0),
        (Callees, 1),
        (Callers, 2),
        (Hybrid, 2),
        (Callees, 3),
        (Callees, 4),
    ] {
        let mut hits = candidates.clone();
        CodeRetrievalHit::rank_locations(&mut hits, kind, limit);
        assert_eq!(hits, candidates[..limit]);
    }
    let mut hits = candidates.clone();
    CodeRetrievalHit::rank_locations(&mut hits, Callees, 2);
    assert_eq!(hits, [first.clone(), bound.clone()]);
    for change in 0..5 {
        let mut mixed = candidates.clone();
        match change {
            0 => mixed[1].line_range.end += 1,
            1 => mixed[1].file_id = Some("foreign".into()),
            2 => mixed[1].edge_confidence_basis_points = Some(9_000),
            3 => mixed[1].resolved_commit_sha = "another".into(),
            _ => mixed[1].stale = true,
        }
        let expected = mixed[..2].to_vec();
        CodeRetrievalHit::rank_locations(&mut mixed, Callees, 2);
        assert_eq!(mixed, expected);
    }
}

fn usage_and_declaration() -> (CodeRetrievalHit, CodeRetrievalHit) {
    use CodeRetrievalLayer::{Definition, Lexical, Symbol, TextFallback};

    let mut usage = call_graph_hit();
    usage.file_id = Some("file:lib".into());
    usage.symbol_snapshot_id = Some("symbol:read".into());
    usage.canonical_symbol_id = Some("repo://example/src::read".into());
    usage.retrieval_layers = vec![Definition, Lexical, TextFallback];
    usage.score = 12.0;
    let mut declaration = usage.clone();
    declaration.score = 8.0;
    declaration.retrieval_layers = vec![Symbol, Definition];
    declaration.byte_range = RepositoryCodeRange { start: 50, end: 75 };
    declaration.line_range = RepositoryCodeRange { start: 6, end: 8 };
    declaration.excerpt = "fn read() {}".to_owned();
    (usage, declaration)
}

#[test]
fn code_index_persistence_performance_suite_context_retains_the_declaration_ahead_of_its_text_match()
 {
    let (usage, declaration) = usage_and_declaration();
    let mut other = call_graph_hit_at("src/other.rs");
    other.score = 10.0;
    let mut entries = vec![usage.clone(), other.clone(), declaration.clone()];
    let seeds = context_seeds(&entries, "fallback");
    let mut tight = entries.clone();
    assert!(select_entry_points(&mut tight, 1));
    assert_eq!(tight.as_slice(), std::slice::from_ref(&declaration));
    assert!(!select_entry_points(&mut entries, 3));
    assert_eq!(context_seeds(&entries, "fallback"), seeds);
    assert_eq!(entries, [declaration, other, usage]);
}

#[test]
fn entry_selection_preserves_independent_or_uncertain_matches() {
    let (usage, declaration) = usage_and_declaration();
    for case in 0..17 {
        let (mut hit, mut other) = (usage.clone(), declaration.clone());
        match case {
            0 => other.repository_id.push('2'),
            1 => other.scope_id.push('2'),
            2 => other.tree_hash.push('2'),
            3 => other.resolved_commit_sha.push('2'),
            4 => other.path.push('2'),
            5 => other.file_id = None,
            6 => other.stale = true,
            7 => other.degraded_reason = Some("partial".into()),
            8 => hit.query_degraded = true,
            9 => other.symbol_snapshot_id = Some("another".into()),
            10 => other.canonical_symbol_id = Some("repo://example/other::read".into()),
            11 => other.edge_kind = Some("call".into()),
            12 => other.retrieval_layers = vec![CodeRetrievalLayer::Reference],
            13 => other
                .retrieval_layers
                .push(CodeRetrievalLayer::TextFallback),
            14 => other.byte_range.end = other.byte_range.start,
            15 => hit.retrieval_layers.push(CodeRetrievalLayer::Symbol),
            _ => hit.edge_kind = Some("call".into()),
        }
        let mut hits = vec![hit.clone(), other.clone()];
        assert!(!select_entry_points(&mut hits, 2));
        assert_eq!(hits, [hit, other], "case {case}");
    }
    for absent in [None, Some(String::new())] {
        for canonical in [false, true] {
            let mut hits = vec![usage.clone(), declaration.clone()];
            for hit in &mut hits {
                if canonical {
                    hit.canonical_symbol_id = absent.clone();
                } else {
                    hit.symbol_snapshot_id = absent.clone();
                }
            }
            assert!(select_entry_points(&mut hits, 1));
            assert_eq!(hits[0].score, usage.score);
        }
    }
}

#[test]
fn code_index_persistence_performance_suite_repeated_caller_sites_leave_room_for_other_targets() {
    let mut caller = call_graph_hit_at("src/entry.rs");
    caller.score = 8.0;
    caller.edge_kind = Some("call".into());
    caller.edge_target_hint = Some("run".into());
    let mut repeated = caller.clone();
    repeated.byte_range = RepositoryCodeRange { start: 10, end: 13 };
    let mut create = call_graph_hit_at("src/action.rs");
    create.score = 10.0;
    create.edge_kind = Some("call".into());
    create.edge_target_hint = Some("Buffer::new".into());
    let mut read = create.clone();
    read.edge_target_hint = Some("stream.read".into());
    read.byte_range = RepositoryCodeRange { start: 42, end: 46 };
    read.score = 7.0;
    let mut paths = vec![
        create.clone(),
        caller.clone(),
        repeated.clone(),
        read.clone(),
    ];
    let mut roles = HashMap::new();
    remember_context_roles(&mut roles, CodeQueryKind::Callers, 0, &paths[1..3]);
    remember_context_roles(&mut roles, CodeQueryKind::Callees, 1, &paths);
    prioritize_graph_roles(&mut paths, &roles);
    assert_eq!(paths, [create, caller, read, repeated]);
    assert!(truncate_hits(&mut paths, 3));
    assert_eq!(paths[2].edge_target_hint.as_deref(), Some("stream.read"));
}
