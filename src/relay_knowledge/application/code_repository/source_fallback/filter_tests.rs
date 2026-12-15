//! Query filters and symbol identity checks for source fallback results.

use super::*;
use crate::domain::{RepositoryCodeRange, code_snapshot_scope_id};

#[test]
fn source_fallback_append_preserves_matching_name_filters() {
    let request = request("name:rk_read_fn rk_read_fn");
    let plan = definition_plan("rk_read_fn");
    let mut results = Vec::new();

    append_code_grep_fallback(
        &status(),
        &request,
        &mut results,
        &plan,
        fallback_outcome("typedef int (*rk_read_fn)(struct rk_device *dev);"),
    );

    assert_eq!(results.len(), 1);
    assert!(results[0].excerpt.contains("rk_read_fn"));
}

#[test]
fn source_fallback_append_rejects_unmatched_name_filters() {
    let request = request("name:other rk_read_fn");
    let plan = definition_plan("rk_read_fn");
    let mut results = Vec::new();

    append_code_grep_fallback(
        &status(),
        &request,
        &mut results,
        &plan,
        fallback_outcome("typedef int (*rk_read_fn)(struct rk_device *dev);"),
    );

    assert!(results.is_empty());
}

fn request(query: &str) -> CodeRetrievalRequest {
    let selector = crate::domain::CodeRepositorySelector::new(
        "repo",
        "commit",
        Vec::new(),
        vec!["c".to_owned()],
    )
    .expect("selector should validate");
    CodeRetrievalRequest::new(
        query,
        selector,
        CodeQueryKind::Definition,
        10,
        crate::domain::FreshnessPolicy::AllowStale,
    )
    .expect("request should validate")
}

fn definition_plan(query: &str) -> CodeGrepFallbackPlan {
    CodeGrepFallbackPlan {
        commit: "commit".to_owned(),
        query: query.to_owned(),
        paths: Vec::new(),
        path_filters: Vec::new(),
        language_filters: vec!["c".to_owned()],
        limit: 10,
        kind: SourceGrepKind::Definition,
        identity: Some(query.to_owned()),
        exclude_generated: false,
        read_worktree_overlay: false,
        needs_scope_paths: false,
    }
}

fn fallback_outcome(excerpt: &str) -> SourceGrepOutcome {
    SourceGrepOutcome {
        matches: vec![SourceGrepMatch {
            path: "include/driver_ops.h".to_owned(),
            language_id: "c".to_owned(),
            excerpt: excerpt.to_owned(),
            byte_range: RepositoryCodeRange {
                start: 0,
                end: excerpt.len() as u32,
            },
            line_range: RepositoryCodeRange { start: 1, end: 1 },
            is_generated: false,
        }],
        degraded_reason: None,
    }
}

fn status() -> CodeRepositoryStatus {
    CodeRepositoryStatus {
        content_integrity: Default::default(),
        repository_id: "repo".to_owned(),
        alias: "repo".to_owned(),
        root_path: "/tmp/repo".to_owned(),
        path_filters: Vec::new(),
        language_filters: Vec::new(),
        last_indexed_scope_id: Some(code_snapshot_scope_id("repo", "tree", &[], &[])),
        last_indexed_commit: Some("commit".to_owned()),
        tree_hash: Some("tree".to_owned()),
        state: "fresh".to_owned(),
        indexed_file_count: 1,
        symbol_count: 1,
        reference_count: 0,
        chunk_count: 1,
        stale: false,
        degraded_reason: None,
    }
}

fn indexed_handler(start: u32, owner: &str) -> CodeRetrievalHit {
    let status = status();
    CodeRetrievalHit {
        query_degraded: false,
        repository_id: status.repository_id,
        scope_id: status.last_indexed_scope_id.unwrap(),
        resolved_commit_sha: status.last_indexed_commit.unwrap(),
        tree_hash: status.tree_hash.unwrap(),
        path: "include/driver_ops.h".to_owned(),
        language_id: "c".to_owned(),
        byte_range: RepositoryCodeRange {
            start,
            end: start + 56,
        },
        line_range: RepositoryCodeRange { start: 1, end: 3 },
        symbol_snapshot_id: Some(format!("symbol-{owner}")),
        canonical_symbol_id: Some(format!("repo://repo/include::{owner}.run")),
        file_id: Some("file".into()),
        retrieval_layers: vec![CodeRetrievalLayer::Symbol, CodeRetrievalLayer::Definition],
        index_versions: vec![],
        stale: false,
        staleness_hint: None,
        degraded_reason: None,
        edge_kind: None,
        edge_resolution_state: None,
        edge_target_hint: None,
        edge_confidence_basis_points: None,
        edge_confidence_tier: None,
        score: 3.0,
        excerpt: format!("{owner}.run: int run(void)"),
    }
}

#[test]
fn code_index_persistence_performance_suite_definition_fallback_matches_only_one_symbol() {
    let mut hits = vec![indexed_handler(0, "First"), indexed_handler(60, "Second")];
    for hit in &mut hits {
        hit.line_range.end = 1;
    }
    let mut outcome = fallback_outcome("int run(void) { return 1; }");
    outcome.matches[0].byte_range = RepositoryCodeRange { start: 64, end: 67 };
    append_code_grep_fallback(
        &status(),
        &request("run"),
        &mut hits,
        &definition_plan("run"),
        outcome,
    );

    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].symbol_snapshot_id.as_deref(), Some("symbol-Second"));
    assert_eq!(
        hits[0].byte_range,
        RepositoryCodeRange {
            start: 60,
            end: 116
        }
    );
    assert_eq!(hits[0].line_range.end, 1);
    assert_eq!(hits[0].excerpt, "int run(void) { return 1; }");
    assert!(
        hits[0]
            .retrieval_layers
            .contains(&CodeRetrievalLayer::TextFallback)
    );
    assert!(
        !hits[1]
            .retrieval_layers
            .contains(&CodeRetrievalLayer::TextFallback)
    );
}

#[test]
fn qualified_definitions_do_not_admit_other_owners_from_leaf_matches() {
    let original = indexed_handler(60, "Second");
    let status = status();
    for query in ["Second.run", "Second::run", "include::Second.run"] {
        let request = request(query);
        let mut hits = vec![original.clone()];
        let mut outcome = fallback_outcome("int run(void) {");
        outcome.matches[0].byte_range = RepositoryCodeRange { start: 4, end: 7 };
        let mut exact = outcome.matches[0].clone();
        exact.byte_range = RepositoryCodeRange { start: 64, end: 67 };
        outcome.matches.push(exact);
        append_code_grep_fallback(
            &status,
            &request,
            &mut hits,
            &definition_plan("run"),
            outcome,
        );
        append_definition_source_fallback(
            &status,
            &request,
            &mut hits,
            vec![crate::code::SourceDeclarationMatch {
                path: original.path.clone(),
                excerpt: "int run(void);".into(),
                byte_range: RepositoryCodeRange { start: 1, end: 15 },
                line_range: RepositoryCodeRange { start: 1, end: 1 },
                is_generated: false,
            }],
        );
        assert_eq!(hits.len(), 1, "{query}");
        assert_eq!(hits[0].byte_range, original.byte_range);
        assert_eq!(hits[0].symbol_snapshot_id, original.symbol_snapshot_id);
        assert_eq!(hits[0].excerpt, "int run(void) {");
        assert!(
            hits[0]
                .retrieval_layers
                .contains(&CodeRetrievalLayer::TextFallback)
        );
    }
    for query in [
        "run",
        "cond.run",
        "First.run",
        "Second..run",
        "find Second.run",
        "second.run",
        "repo::include::Second.run",
    ] {
        assert!(!identity::has_qualified_definition(
            &status,
            std::slice::from_ref(&original),
            query
        ));
    }
    let mut foreign = original;
    for id in ["repo://other/include::Second.run", "Second.run"] {
        foreign.canonical_symbol_id = Some(id.to_owned());
        assert!(!identity::has_qualified_definition(
            &status,
            std::slice::from_ref(&foreign),
            "Second.run"
        ));
    }
}

#[test]
fn source_only_definition_keeps_file_metadata_without_guessing_a_symbol() {
    let first = indexed_handler(0, "First");
    let mut foreign = first.clone();
    foreign.resolved_commit_sha = "another".to_owned();
    let mut different_name = first.clone();
    different_name.canonical_symbol_id = Some("repo://repo/include::First.runnable".into());
    let mut unrelated = first.clone();
    unrelated.retrieval_layers = vec![CodeRetrievalLayer::Reference];
    let mut other_scope = first.clone();
    other_scope.scope_id = "another".into();
    let mut other_repo = first.clone();
    other_repo.repository_id = "another".into();
    let mut other_tree = first.clone();
    other_tree.tree_hash = "another".into();
    for (mut hits, file, indexed_first) in [
        (
            vec![first.clone(), indexed_handler(0, "Second")],
            Some("file"),
            true,
        ),
        (vec![indexed_handler(50, "First")], Some("file"), true),
        (vec![foreign], None, false),
        (vec![different_name], Some("file"), false),
        (vec![unrelated], Some("file"), false),
        (vec![other_scope], None, false),
        (vec![other_repo], None, false),
        (vec![other_tree], None, false),
    ] {
        let mut outcome = fallback_outcome("int run(void) {");
        outcome.matches[0].byte_range = RepositoryCodeRange { start: 4, end: 7 };
        append_code_grep_fallback(
            &status(),
            &request("run"),
            &mut hits,
            &definition_plan("run"),
            outcome,
        );
        assert_eq!(hits[0].symbol_snapshot_id.is_some(), indexed_first);
        let text = hits
            .iter()
            .find(|hit| {
                hit.retrieval_layers
                    .contains(&CodeRetrievalLayer::TextFallback)
            })
            .expect("unbound text stays available");
        assert_eq!(text.excerpt, "int run(void) {");
        assert!(text.symbol_snapshot_id.is_none());
        assert!(text.canonical_symbol_id.is_none());
        assert_eq!(text.language_id, "c");
        assert_eq!(text.file_id.as_deref(), file);
        if indexed_first {
            assert!(text.score < hits[0].score);
        }
    }
    let mut hits = vec![first];
    append_definition_source_fallback(
        &status(),
        &request("run"),
        &mut hits,
        vec![crate::code::SourceDeclarationMatch {
            path: "include/driver_ops.h".to_owned(),
            excerpt: "int run(void);".into(),
            byte_range: RepositoryCodeRange { start: 58, end: 72 },
            line_range: RepositoryCodeRange { start: 4, end: 4 },
            is_generated: false,
        }],
    );
    assert_eq!(hits.len(), 2);
    assert!(hits[0].score > hits[1].score);
    assert_eq!(hits[0].symbol_snapshot_id.as_deref(), Some("symbol-First"));
    assert_eq!(hits[1].file_id.as_deref(), Some("file"));
    assert!(hits[1].symbol_snapshot_id.is_none());
    assert!(hits[1].canonical_symbol_id.is_none());
}

#[test]
fn single_definition_retains_the_strongest_indexed_match_over_unbound_text() {
    let mut request = request("run");
    request.limit = 1;
    let mut best = indexed_handler(60, "Second");
    best.score = 8.0;
    let mut hits = vec![indexed_handler(20, "First"), best.clone()];
    let mut outcome = fallback_outcome("int run(void) {");
    outcome.matches[0].byte_range = RepositoryCodeRange { start: 4, end: 7 };
    append_code_grep_fallback(
        &status(),
        &request,
        &mut hits,
        &definition_plan("run"),
        outcome,
    );
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].symbol_snapshot_id, best.symbol_snapshot_id);
    assert_eq!(hits[0].byte_range, best.byte_range);
}

#[test]
fn multi_line_or_inexact_source_matches_cannot_claim_the_symbol() {
    let status = status();
    let mut hits = vec![indexed_handler(0, "Handler")];
    let mut matched = fallback_outcome("int run(void) {").matches.remove(0);
    for (start, end, last_line, identity) in [
        (4, 7, 2, "run"),
        (0, 11, 1, "run"),
        (7, 4, 1, "run"),
        (5, 5, 1, ""),
        (54, 57, 1, "run"),
    ] {
        matched.line_range.end = last_line;
        matched.byte_range = RepositoryCodeRange { start, end };
        assert!(
            identity::indexed_definition_for_match(&status, &mut hits, &matched, identity)
                .is_none()
        );
    }
}
