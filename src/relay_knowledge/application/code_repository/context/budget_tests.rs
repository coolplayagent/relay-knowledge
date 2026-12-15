use super::super::{code_excerpts, impact_hints, tests::call_graph_hit_at};
use super::*;
use crate::domain::{
    BusinessTerm, OntologyEntityKind, OntologyIdentity, RepositoryCodeRange, SourceScope,
};

fn mixed_pack(count: usize) -> CodeGraphContextPack {
    let hits = (0..count)
        .map(|index| {
            let mut hit = call_graph_hit_at(&format!("工程/{index}.rs"));
            hit.excerpt = format!("{}\n\"\t\\\u{0001}🌐", "用户".repeat(index * 4));
            hit
        })
        .collect::<Vec<_>>();
    let term = BusinessTerm {
        identity: OntologyIdentity::new(
            SourceScope::parse("scope").unwrap(),
            "domain",
            "id",
            OntologyEntityKind::BusinessTerm,
        )
        .unwrap(),
        entity_id: "term".into(),
        id: "id".into(),
        domain_id: "domain".into(),
        canonical_name: "用户".into(),
        language: "zh".into(),
        status: Default::default(),
        definitions: vec![],
        aliases: vec![],
        semantics: vec![],
        conflicts: vec![],
        mappings: vec![],
    };
    CodeGraphContextPack {
        business_context: vec![term; count.min(3)],
        code_excerpts: code_excerpts(true, &hits, &hits, &hits, &Default::default()),
        impact_hints: impact_hints(&hits, &Default::default()),
        entry_points: hits.clone(),
        related_symbols: hits.clone(),
        graph_paths: hits,
    }
}

#[test]
fn escaped_unicode_and_optional_business_fields_use_the_exact_wire_size() {
    let original = mixed_pack(5);
    let size = serde_json::to_vec(&original).unwrap().len();
    for limit in (1024..size).step_by(113).chain([size - 1, size, size + 1]) {
        let mut pack = original.clone();
        let (actual, truncated) = pack_to_budget(&mut pack, limit);
        assert_eq!(actual, serde_json::to_vec(&pack).unwrap().len());
        assert!(actual <= limit);
        assert_eq!(truncated, limit < size);
        assert_eq!(pack.graph_paths.len(), pack.impact_hints.len());
        if !truncated {
            assert_eq!(pack, original);
        }
    }
}

#[test]
fn small_pack_preserves_ranked_examples_from_each_evidence_family() {
    let mut pack = mixed_pack(20);
    let (actual, truncated) = pack_to_budget(&mut pack, 4096);
    assert!(truncated && actual <= 4096);
    assert!(pack.code_excerpts.is_empty());
    assert!(!pack.business_context.is_empty());
    for group in [&pack.entry_points, &pack.related_symbols, &pack.graph_paths] {
        assert_eq!(group[0].path, "工程/0.rs");
    }
    assert_eq!(pack.impact_hints[0].path, pack.graph_paths[0].path);
}

#[test]
fn a_single_oversize_location_is_removed_even_with_no_excerpt() {
    let mut pack = mixed_pack(1);
    pack.entry_points[0].path = "z".repeat(2048);
    let (bytes, truncated) = pack_to_budget(&mut pack, 1024);
    assert!(truncated && bytes <= 1024);
    assert_eq!(bytes, serde_json::to_vec(&pack).unwrap().len());
    assert!(pack.entry_points.is_empty());
    assert!(pack.business_context.is_empty());
}

#[test]
fn large_tail_removal_returns_unused_bytes_to_surviving_excerpts() {
    let mut pack = mixed_pack(2);
    pack.code_excerpts.clear();
    pack.entry_points[1].path = "oversized".repeat(1000);
    pack.graph_paths[0].excerpt = "extract(\"中文\")\n".into();
    pack.related_symbols[0].excerpt = "caller()".into();
    let mut expected = pack.clone();
    expected.entry_points.pop();
    let exact = json_bytes(&expected);
    let (bytes, truncated) = pack_to_budget(&mut pack, exact);
    assert!(truncated);
    assert_eq!(bytes, exact);
    assert_eq!(pack, expected);
}

#[test]
fn dropping_a_large_reference_restores_the_primary_excerpt_first() {
    let mut pack = mixed_pack(1);
    pack.code_excerpts.clear();
    pack.related_symbols[0].path = "oversized".repeat(1000);
    pack.entry_points[0].excerpt = "definition(\"用户\")\n".into();
    pack.graph_paths[0].excerpt = "dependency()".into();
    let mut expected = pack.clone();
    expected.related_symbols.clear();
    expected.graph_paths[0].excerpt.clear();
    let exact = json_bytes(&expected);
    assert_eq!(pack_to_budget(&mut pack, exact), (exact, true));
    assert_eq!(pack, expected);
}

#[test]
fn tight_budget_prefers_precise_references_without_losing_distinct_fallbacks() {
    use crate::domain::CodeRetrievalLayer as Layer;
    let mut pack = mixed_pack(1);
    pack.code_excerpts.clear();
    let reference = &mut pack.related_symbols[0];
    reference.retrieval_layers = vec![Layer::Reference];
    reference.byte_range = RepositoryCodeRange {
        start: 100,
        end: 110,
    };
    reference.line_range = RepositoryCodeRange { start: 4, end: 4 };
    let mut window = reference.clone();
    window.byte_range = RepositoryCodeRange { start: 0, end: 500 };
    window.line_range = RepositoryCodeRange { start: 1, end: 20 };
    window.retrieval_layers = vec![Layer::Lexical, Layer::TextFallback];
    window.excerpt.clear();
    let mut distinct = Vec::new();
    for index in 0..8 {
        let mut other = window.clone();
        match index {
            0 => other.path = "src/another.rs".into(),
            1 => other.byte_range.end = 109,
            2 => other.line_range.start = 5,
            3 => other.resolved_commit_sha = "different".into(),
            4 => other.retrieval_layers.push(Layer::Symbol),
            5 => other.query_degraded = true,
            6 => other.edge_kind = Some("call".into()),
            _ => other.scope_id = "other".into(),
        }
        distinct.push(other);
    }
    pack.related_symbols.extend(distinct);
    let expected = pack.clone();
    let limit = json_bytes(&pack);
    pack.related_symbols.insert(1, window.clone());
    pack.related_symbols.push(window);
    let original = pack.clone();
    let full = json_bytes(&pack);
    assert_eq!(pack_to_budget(&mut pack, full), (full, false));
    assert_eq!(pack, original);
    assert_eq!(pack_to_budget(&mut pack, limit), (limit, true));
    assert_eq!(pack, expected);
}

#[test]
fn covered_window_trimming_stops_as_soon_as_the_remaining_hits_fit() {
    let mut reference = call_graph_hit_at("src/lib.rs");
    reference.retrieval_layers = vec![CodeRetrievalLayer::Reference];
    let mut window = reference.clone();
    window.retrieval_layers = vec![CodeRetrievalLayer::TextFallback];
    let mut lowest = window.clone();
    lowest.byte_range.end = 10;
    let mut hits = vec![reference.clone(), window.clone(), lowest];
    let mut bytes = json_bytes(&hits);
    let expected = vec![reference, window];
    let limit = json_bytes(&expected);
    trim_covered_windows(&mut hits, &mut bytes, limit);
    assert_eq!(hits, expected);
    assert_eq!(bytes, limit);
    let mut only_text = vec![hits[1].clone()];
    let mut bytes = json_bytes(&only_text);
    trim_covered_windows(&mut only_text, &mut bytes, 1);
    assert_eq!(bytes, json_bytes(&only_text));
    assert_eq!(only_text.len(), 1);
}

fn call_chain() -> CodeGraphContextPack {
    let mut entry = call_graph_hit_at("src/work.rs");
    entry.file_id = Some("work-file".into());
    entry.symbol_snapshot_id = Some("work-id".into());
    entry.canonical_symbol_id = Some("jobs::work".into());
    entry.retrieval_layers = vec![CodeRetrievalLayer::Symbol, CodeRetrievalLayer::Definition];
    entry.byte_range = RepositoryCodeRange {
        start: 45,
        end: 500,
    };
    entry.line_range = RepositoryCodeRange { start: 3, end: 14 };
    entry.excerpt = "fn work() { run(); }".into();

    let mut caller = call_graph_hit_at("src/main.rs");
    caller.file_id = Some("main-file".into());
    caller.symbol_snapshot_id = Some("main-id".into());
    caller.canonical_symbol_id = Some("main".into());
    caller.edge_kind = Some("call".into());
    caller.edge_resolution_state = Some("resolved".into());
    caller.edge_confidence_basis_points = Some(8000);
    caller.edge_confidence_tier = Some("inferred".into());
    caller.edge_target_hint = Some("work".into());
    caller.line_range = RepositoryCodeRange { start: 20, end: 50 };
    caller.byte_range = RepositoryCodeRange {
        start: 520,
        end: 524,
    };
    caller.excerpt.clear();

    let mut reference = caller.clone();
    reference.line_range = RepositoryCodeRange { start: 24, end: 25 };
    reference.retrieval_layers = vec![CodeRetrievalLayer::Reference];
    reference
        .symbol_snapshot_id
        .clone_from(&entry.symbol_snapshot_id);
    reference
        .canonical_symbol_id
        .clone_from(&entry.canonical_symbol_id);

    let mut callee = entry.clone();
    callee.edge_kind = Some("call".into());
    callee.edge_target_hint = Some("run".into());
    callee.edge_resolution_state = Some("unresolved".into());
    callee.symbol_snapshot_id = None;
    callee.canonical_symbol_id = None;
    callee.byte_range = RepositoryCodeRange {
        start: 120,
        end: 123,
    };
    callee.retrieval_layers = vec![CodeRetrievalLayer::CallGraph];
    callee.excerpt.clear();
    let paths = vec![caller, callee];
    let mut hints = impact_hints(&paths, &Default::default());
    hints[0].relationship = "caller".into();
    hints[1].relationship = "callee".into();
    CodeGraphContextPack {
        entry_points: vec![entry],
        related_symbols: vec![reference],
        graph_paths: paths,
        impact_hints: hints,
        business_context: vec![],
        code_excerpts: vec![],
    }
}

#[test]
fn matching_caller_retains_the_exact_reference_lines_and_both_directions_at_the_byte_limit() {
    for caller in [0, 1] {
        let mut original = call_chain();
        original.graph_paths.swap(0, caller);
        original.impact_hints.swap(0, caller);
        let mut expected = original.clone();
        expected.impact_hints[caller].call_site_line_range =
            Some(expected.related_symbols.pop().unwrap().line_range);
        let limit = json_bytes(&expected);
        let mut pack = original.clone();
        pack.related_symbols[0].excerpt = "work();".into();
        assert_eq!(pack_to_budget(&mut pack, limit), (limit, true));
        assert_eq!(pack, expected);
        let json = serde_json::to_vec(&pack).unwrap();
        assert_eq!(json.len(), limit);
        assert_eq!(
            serde_json::from_slice::<CodeGraphContextPack>(&json).unwrap(),
            pack
        );

        let full = json_bytes(&original);
        let mut pack = original.clone();
        assert_eq!(pack_to_budget(&mut pack, full), (full, false));
        assert_eq!(pack, original);
        let json = serde_json::to_string(&pack).unwrap();
        assert!(!json.contains("call_site_line_range"));
        assert_eq!(
            serde_json::from_str::<CodeGraphContextPack>(&json).unwrap(),
            original
        );

        let (bytes, truncated) = pack_to_budget(&mut pack, limit - 1);
        assert!(truncated && bytes < limit);
        assert_eq!(json_bytes(&pack), bytes);
        assert_eq!(pack.related_symbols, original.related_symbols);
        assert_eq!(pack.impact_hints, original.impact_hints[..1]);
        assert_eq!(pack.graph_paths, original.graph_paths[..1]);
    }
}

#[test]
fn folding_requires_one_verified_occurrence_target_and_snapshot() {
    for variant in 0..29 {
        let mut pack = call_chain();
        let entry = &mut pack.entry_points[0];
        let reference = &mut pack.related_symbols[0];
        match variant {
            0 => reference.path = "src/other.rs".into(),
            1 => reference.byte_range.start += 1,
            2 => reference.line_range.end = 51,
            3 => reference.edge_target_hint = Some("other::work".into()),
            4 => reference.edge_resolution_state = Some("unresolved".into()),
            5 => reference.edge_kind = Some("import".into()),
            6 => reference.edge_confidence_basis_points = Some(5000),
            7 => reference.edge_confidence_tier = None,
            8 => reference.file_id = None,
            9 => reference.index_versions.push("other".into()),
            10 => reference.retrieval_layers.push(CodeRetrievalLayer::Lexical),
            11 => reference.degraded_reason = Some("partial".into()),
            12 => reference.query_degraded = true,
            13 => reference.resolved_commit_sha = "old".into(),
            14 => entry.symbol_snapshot_id = Some("another-id".into()),
            15 => entry.canonical_symbol_id = None,
            16 => entry.scope_id = "other".into(),
            17 => entry.tree_hash = "other".into(),
            18 => entry.stale = true,
            19 => entry
                .retrieval_layers
                .push(CodeRetrievalLayer::TextFallback),
            20 => pack.graph_paths[1].byte_range.start = 0,
            21 => pack.graph_paths[1].byte_range.end = 501,
            22 => pack.graph_paths[1].file_id = None,
            23 => pack.graph_paths[1].repository_id = "other".into(),
            24 => pack.graph_paths[1].edge_kind = Some("import".into()),
            25 => pack.impact_hints[1].relationship = "caller".into(),
            26 => pack.impact_hints[0].call_site_line_range = Some(reference.line_range.clone()),
            27 => pack.related_symbols.clear(),
            _ => pack.entry_points.clear(),
        }
        let original = pack.clone();
        let mut bytes = json_bytes(&pack);
        let limit = bytes - 1;
        assert!(!fold_call_site(&mut pack, &mut bytes, limit), "{variant}");
        assert_eq!(pack, original, "{variant}");
        assert_eq!(bytes, limit + 1);
    }
}
