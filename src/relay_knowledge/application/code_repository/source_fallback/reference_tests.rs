//! Reference-query planning and ranking coverage for source fallback.

use super::*;
use crate::domain::{RepositoryCodeRange, code_snapshot_scope_id};

#[test]
fn reference_fallback_uses_exact_file_filter_without_scope_path_lookup() {
    let request = request(
        "RK_TRACE_NOTE",
        CodeQueryKind::References,
        vec!["./src/driver_ops.c".to_owned()],
    );

    let plan = plan_code_grep_fallback(&status(), &request, &[])
        .expect("exact path filter should plan fallback");

    assert_eq!(plan.paths, ["src/driver_ops.c"]);
    assert!(!plan.needs_scope_paths());
}

#[test]
fn reference_fallback_extracts_leading_identity_from_multi_term_query() {
    let request = request(
        "FileSet typedef BySmallestKey LevelState added_files",
        CodeQueryKind::References,
        vec!["db/version_set.cc".to_owned()],
    );

    let plan = plan_code_grep_fallback(&status(), &request, &[])
        .expect("multi-term reference query should still plan bounded source recall");

    assert_eq!(plan.query, "FileSet");
    assert_eq!(plan.paths, ["db/version_set.cc"]);
    assert!(!plan.needs_scope_paths());
}

#[test]
fn reference_fallback_uses_scope_candidates_for_multi_term_query_without_hits() {
    let request = request(
        "FileSet typedef BySmallestKey LevelState added_files",
        CodeQueryKind::References,
        Vec::new(),
    );

    let plan = plan_code_grep_fallback(&status(), &request, &[])
        .expect("empty multi-term reference results should scan bounded scope candidates");

    assert_eq!(plan.query, "FileSet");
    assert!(plan.paths.is_empty());
    assert!(plan.needs_scope_paths());
}

#[test]
fn reference_fallback_preserves_cpp_header_language_intersection() {
    let request = request(
        "lang:cpp RK_TRACE_NOTE",
        CodeQueryKind::References,
        vec!["include/driver_ops.h".to_owned()],
    );

    let plan = plan_code_grep_fallback(&status(), &request, &[])
        .expect("cpp query over c-scoped headers should plan source fallback");

    assert_eq!(plan.language_filters, ["__relay_c_cpp_header_only__"]);
    assert_eq!(plan.paths, ["include/driver_ops.h"]);
}

#[test]
fn degraded_scope_reference_hits_do_not_hide_bounded_source_recall() {
    let request = request("ObjectUtils", CodeQueryKind::References, Vec::new());
    let mut structured = hit("src/parsed.java", "ObjectUtils.equals(left, right)");
    structured.retrieval_layers = vec![CodeRetrievalLayer::Reference];
    let mut degraded = status();
    degraded.degraded_reason = Some("one file degraded during parsing".to_owned());

    let plan = plan_code_grep_fallback(&degraded, &request, &[structured.clone()])
        .expect("degraded files can contain usages absent from structured reference facts");

    assert_eq!(plan.query, "ObjectUtils");
    assert!(plan.needs_scope_paths());
    assert!(plan_code_grep_fallback(&status(), &request, &[structured]).is_none());
}

#[test]
fn broad_reference_fallback_reserves_two_candidates_per_bounded_path() {
    let request = request("ObjectUtils", CodeQueryKind::References, Vec::new());
    let mut degraded = status();
    degraded.degraded_reason = Some("one file degraded during parsing".to_owned());
    let paths = (0..crate::code::SOURCE_GREP_CANDIDATE_FILE_LIMIT)
        .map(|index| format!("src/Candidate{index:03}.java"))
        .collect::<Vec<_>>();

    let plan = plan_code_grep_fallback(&degraded, &request, &[])
        .expect("degraded scope should plan source fallback")
        .with_scope_paths(paths);
    let source_request = plan.source_request();

    assert_eq!(source_request.limit, 512);
    assert_eq!(plan.limit, request.limit);
}

#[test]
fn reference_grep_fallback_ranks_usage_before_array_declaration() {
    let request = request("rk_pipeline", CodeQueryKind::References, Vec::new());
    let mut results = vec![hit("src/pipeline.c", "int rk_dispatch(void);")];
    let plan = CodeGrepFallbackPlan {
        commit: "commit".to_owned(),
        query: "rk_pipeline".to_owned(),
        paths: Vec::new(),
        path_filters: Vec::new(),
        language_filters: vec!["c".to_owned()],
        limit: 10,
        kind: SourceGrepKind::References,
        identity: None,
        exclude_generated: false,
        read_worktree_overlay: false,
        needs_scope_paths: false,
    };
    let outcome = SourceGrepOutcome {
        matches: vec![
            SourceGrepMatch {
                path: "src/pipeline.c".to_owned(),
                language_id: "c".to_owned(),
                excerpt: "static rk_stage_fn rk_pipeline[] = {".to_owned(),
                byte_range: RepositoryCodeRange { start: 10, end: 48 },
                line_range: RepositoryCodeRange { start: 4, end: 4 },
                is_generated: false,
            },
            SourceGrepMatch {
                path: "src/pipeline.c".to_owned(),
                language_id: "c".to_owned(),
                excerpt: "total += rk_pipeline[index](dev);".to_owned(),
                byte_range: RepositoryCodeRange {
                    start: 90,
                    end: 123,
                },
                line_range: RepositoryCodeRange { start: 9, end: 9 },
                is_generated: false,
            },
        ],
        degraded_reason: Some("source fallback".to_owned()),
    };

    append_code_grep_fallback(&status(), &request, &mut results, &plan, outcome);

    let usage_rank = results
        .iter()
        .position(|hit| hit.excerpt.contains("rk_pipeline[index]"))
        .expect("usage fallback should be returned");
    let declaration_rank = results
        .iter()
        .position(|hit| hit.excerpt.contains("rk_pipeline[]"))
        .expect("declaration fallback should be returned");
    assert!(usage_rank < declaration_rank);
    assert!(results[usage_rank].score > results[declaration_rank].score);
}

#[test]
fn reference_grep_fallback_ranks_declaration_first_for_typedef_intent() {
    let request = request(
        "FileSet typedef BySmallestKey LevelState added_files",
        CodeQueryKind::References,
        vec!["db/version_set.cc".to_owned()],
    );
    let plan = CodeGrepFallbackPlan {
        commit: "commit".to_owned(),
        query: "FileSet".to_owned(),
        paths: vec!["db/version_set.cc".to_owned()],
        path_filters: vec!["db/version_set.cc".to_owned()],
        language_filters: vec!["cpp".to_owned()],
        limit: 5,
        kind: SourceGrepKind::References,
        identity: None,
        exclude_generated: false,
        read_worktree_overlay: false,
        needs_scope_paths: false,
    };
    let mut results = Vec::new();

    append_code_grep_fallback(
        &status(),
        &request,
        &mut results,
        &plan,
        SourceGrepOutcome {
            matches: vec![
                SourceGrepMatch {
                    path: "db/version_set.cc".to_owned(),
                    language_id: "cpp".to_owned(),
                    excerpt: "FileSet* added_files;".to_owned(),
                    byte_range: RepositoryCodeRange { start: 10, end: 30 },
                    line_range: RepositoryCodeRange {
                        start: 589,
                        end: 589,
                    },
                    is_generated: false,
                },
                SourceGrepMatch {
                    path: "db/version_set.cc".to_owned(),
                    language_id: "cpp".to_owned(),
                    excerpt: "typedef std::set<FileMetaData*, BySmallestKey> FileSet;".to_owned(),
                    byte_range: RepositoryCodeRange { start: 40, end: 96 },
                    line_range: RepositoryCodeRange {
                        start: 586,
                        end: 586,
                    },
                    is_generated: false,
                },
            ],
            degraded_reason: None,
        },
    );

    assert!(results[0].excerpt.starts_with("typedef std::set"));
    assert!(results[0].score > results[1].score);
}

#[test]
fn reference_grep_fallback_keeps_assignment_values_at_base_score() {
    assert_eq!(
        reference_source_grep_score_adjustment(
            "rk_driver_read",
            "rk_driver_read",
            ".read = rk_driver_read,"
        ),
        0.0
    );
    assert_eq!(
        reference_source_grep_score_adjustment(
            "rk_driver_read",
            "rk_driver_read",
            "return rk_driver_read;"
        ),
        0.0
    );
    assert_eq!(
        reference_source_grep_score_adjustment(
            "SessionDelegate",
            "SessionDelegate",
            "public let delegate: SessionDelegate"
        ),
        0.0
    );
    assert_eq!(
        reference_source_grep_score_adjustment(
            "SessionDelegate",
            "SessionDelegate",
            "/// Instance's SessionDelegate handles callbacks."
        ),
        -2.0
    );
}

#[test]
fn reference_grep_fallback_ranks_code_usage_before_document_surfaces() {
    let selector =
        crate::domain::CodeRepositorySelector::new("repo", "commit", Vec::new(), Vec::new())
            .expect("selector should validate");
    let request = CodeRetrievalRequest::new(
        "SessionDelegate",
        selector,
        CodeQueryKind::References,
        10,
        crate::domain::FreshnessPolicy::AllowStale,
    )
    .expect("request should validate");
    let plan = CodeGrepFallbackPlan {
        commit: "commit".to_owned(),
        query: "SessionDelegate".to_owned(),
        paths: Vec::new(),
        path_filters: Vec::new(),
        language_filters: Vec::new(),
        limit: 10,
        kind: SourceGrepKind::References,
        identity: None,
        exclude_generated: false,
        read_worktree_overlay: false,
        needs_scope_paths: false,
    };
    let mut results = Vec::new();

    append_code_grep_fallback(
        &status(),
        &request,
        &mut results,
        &plan,
        SourceGrepOutcome {
            matches: vec![
                SourceGrepMatch {
                    path: "CHANGELOG.md".to_owned(),
                    language_id: "markdown".to_owned(),
                    excerpt: "SessionDelegate behavior changed.".to_owned(),
                    byte_range: RepositoryCodeRange { start: 0, end: 33 },
                    line_range: RepositoryCodeRange { start: 1, end: 1 },
                    is_generated: false,
                },
                SourceGrepMatch {
                    path: "Source/Core/Session.swift".to_owned(),
                    language_id: "swift".to_owned(),
                    excerpt: "/// Instance's SessionDelegate handles callbacks.".to_owned(),
                    byte_range: RepositoryCodeRange { start: 0, end: 47 },
                    line_range: RepositoryCodeRange { start: 1, end: 1 },
                    is_generated: false,
                },
                SourceGrepMatch {
                    path: "Source/Core/Session.swift".to_owned(),
                    language_id: "swift".to_owned(),
                    excerpt: "public let delegate: SessionDelegate".to_owned(),
                    byte_range: RepositoryCodeRange { start: 48, end: 84 },
                    line_range: RepositoryCodeRange { start: 2, end: 2 },
                    is_generated: false,
                },
            ],
            degraded_reason: None,
        },
    );

    assert_eq!(results[0].excerpt, "public let delegate: SessionDelegate");
    assert!(results[0].score > results[1].score);
    assert!(results[0].score > results[2].score);
}

fn request(query: &str, kind: CodeQueryKind, path_filters: Vec<String>) -> CodeRetrievalRequest {
    let selector = crate::domain::CodeRepositorySelector::new(
        "repo",
        "commit",
        path_filters,
        vec!["c".to_owned()],
    )
    .expect("selector should validate");
    CodeRetrievalRequest::new(
        query,
        selector,
        kind,
        10,
        crate::domain::FreshnessPolicy::AllowStale,
    )
    .expect("request should validate")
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

fn hit(path: &str, excerpt: &str) -> CodeRetrievalHit {
    CodeRetrievalHit {
        query_degraded: false,
        repository_id: "repo".to_owned(),
        scope_id: "scope".to_owned(),
        resolved_commit_sha: "commit".to_owned(),
        tree_hash: "tree".to_owned(),
        path: path.to_owned(),
        language_id: "c".to_owned(),
        byte_range: RepositoryCodeRange { start: 0, end: 1 },
        line_range: RepositoryCodeRange { start: 1, end: 1 },
        symbol_snapshot_id: Some("symbol".to_owned()),
        canonical_symbol_id: Some("repo://repo/include::driver_ops::rk_driver_ops".to_owned()),
        file_id: Some("file".to_owned()),
        retrieval_layers: vec![CodeRetrievalLayer::Lexical],
        index_versions: vec!["code:scope:tree".to_owned()],
        stale: false,
        staleness_hint: None,
        degraded_reason: None,
        edge_kind: None,
        edge_resolution_state: None,
        edge_target_hint: None,
        edge_confidence_basis_points: None,
        edge_confidence_tier: None,
        score: 2.0,
        excerpt: excerpt.to_owned(),
    }
}

#[test]
fn lexical_refresh_preserves_both_precise_calls_in_one_window() {
    let path = "src/test.c";
    let request = request("step", CodeQueryKind::References, vec![path.into()]);
    let mut first = hit(path, "step(x) + step(y)");
    first.retrieval_layers = vec![CodeRetrievalLayer::Reference];
    first.edge_kind = Some("call".into());
    first.byte_range = RepositoryCodeRange { start: 0, end: 4 };
    let mut second = first.clone();
    second.byte_range = RepositoryCodeRange { start: 10, end: 14 };
    let mut results = vec![first, second];
    let plan = plan_code_grep_fallback(&status(), &request, &[]).unwrap();
    let outcome = SourceGrepOutcome {
        matches: vec![SourceGrepMatch {
            path: path.into(),
            language_id: "c".into(),
            excerpt: results[0].excerpt.clone(),
            line_range: results[0].line_range.clone(),
            byte_range: RepositoryCodeRange { start: 0, end: 17 },
            is_generated: false,
        }],
        degraded_reason: None,
    };
    append_code_grep_fallback(&status(), &request, &mut results, &plan, outcome);
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].byte_range.start, 0);
    assert_eq!(results[1].byte_range.start, 10);
    assert!(
        results[0]
            .retrieval_layers
            .contains(&CodeRetrievalLayer::TextFallback)
    );
    assert!(
        !results[1]
            .retrieval_layers
            .contains(&CodeRetrievalLayer::TextFallback)
    );
}
