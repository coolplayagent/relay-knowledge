use super::*;
use crate::domain::{CodeContentIntegrity, code_snapshot_scope_id};

fn published() -> CodeRepositoryStatus {
    let filters = vec!["./src/".into()];
    let tree = "4".repeat(40);
    let scope = code_snapshot_scope_id("repo", &tree, &filters, &[]);
    CodeRepositoryStatus {
        repository_id: "repo".into(),
        alias: "project".into(),
        root_path: "/work".into(),
        path_filters: filters,
        language_filters: Vec::new(),
        content_integrity: CodeContentIntegrity::measured(scope.clone(), 0),
        last_indexed_scope_id: Some(scope),
        last_indexed_commit: Some("a".repeat(40)),
        tree_hash: Some(tree),
        state: "fresh".into(),
        stale: false,
        degraded_reason: None,
        indexed_file_count: 1,
        symbol_count: 0,
        reference_count: 0,
        chunk_count: 1,
    }
}

#[test]
fn exact_files_must_be_checked_even_with_a_fresh_matching_commit() {
    let status = published();
    let check = CodeRepositoryStatusRequest::new(
        "repo",
        Some("A".repeat(40)),
        vec!["./src/main.rs".into(), "src\\main.rs".into()],
    )
    .unwrap();
    let mut result = check.readiness(&status).unwrap();
    assert!(!result.ready);
    assert_eq!(result.unverified_paths, ["src/main.rs"]);
    result.record_indexed_paths(&["src/main.rs".into()]);
    assert!(result.ready);
    assert!(result.reasons.is_empty());
    assert_eq!(result.indexed_paths, ["src/main.rs"]);
    let bare = CodeRepositorySelector::new("repo", "HEAD", vec![], vec![]).unwrap();
    assert!(
        CodeRepositoryStatusRequest::from(bare)
            .readiness(&status)
            .is_none()
    );
    assert!(
        CodeRepositoryStatusRequest::new("repo", None, vec![])
            .unwrap()
            .readiness(&status)
            .is_none()
    );
    assert!(
        CodeRepositoryStatusRequest::new("repo", status.last_indexed_commit.clone(), vec![])
            .unwrap()
            .readiness(&status)
            .unwrap()
            .ready
    );
}

#[test]
fn path_boundaries_and_missing_files_are_independent_of_commit_and_integrity() {
    let mut status = published();
    status.content_integrity = CodeContentIntegrity::measured("unrelated".into(), 1);
    status.degraded_reason = Some("scan incomplete".into());
    let request = CodeRepositoryStatusRequest::new(
        "repo",
        Some("b".repeat(40)),
        vec![
            "src/absent.rs".into(),
            "src-old/lib.rs".into(),
            "src/lib.rs".into(),
        ],
    )
    .unwrap();
    let mut result = request.readiness(&status).unwrap();
    result.record_indexed_paths(&["src/lib.rs".into(), "irrelevant".into()]);
    assert!(!result.ready);
    assert_eq!(
        result.reasons,
        [
            CodeSnapshotIssue::CommitMismatch,
            CodeSnapshotIssue::IntegrityScopeMismatch,
            CodeSnapshotIssue::IncompleteContent,
            CodeSnapshotIssue::Degraded,
            CodeSnapshotIssue::OutsideScope,
            CodeSnapshotIssue::MissingPath,
        ]
    );
    assert_eq!(result.outside_scope_paths, ["src-old/lib.rs"]);
    assert_eq!(result.missing_paths, ["src/absent.rs"]);
    assert_eq!(result.indexed_paths, ["src/lib.rs"]);
}

#[test]
fn undeclared_stale_inconsistent_and_legacy_scopes_cannot_prove_coverage() {
    let request = CodeRepositoryStatusRequest::new("repo", Some("a".repeat(40)), vec![]).unwrap();
    let mut status = published();
    status.state = "indexing".into();
    status.last_indexed_scope_id = None;
    let result = request.clone().readiness(&status).unwrap();
    assert_eq!(
        result.reasons,
        [
            CodeSnapshotIssue::NotFresh,
            CodeSnapshotIssue::InvalidScope,
            CodeSnapshotIssue::IntegrityScopeMismatch
        ]
    );
    let mut status = published();
    status.stale = true;
    status.tree_hash = Some("different-tree".into());
    status.content_integrity.io_skipped_directory_count = Some(1);
    let result = request.clone().readiness(&status).unwrap();
    assert_eq!(
        result.reasons,
        [
            CodeSnapshotIssue::NotFresh,
            CodeSnapshotIssue::InvalidScope,
            CodeSnapshotIssue::IncompleteContent
        ]
    );
    let mut status = published();
    status.content_integrity = Default::default();
    status.tree_hash = None;
    assert!(!request.readiness(&status).unwrap().ready);
}

#[test]
fn status_requires_immutable_ids_and_bounded_repository_relative_paths() {
    let valid = Some("a".repeat(64));
    for commit in ["HEAD".into(), "a".repeat(39), "g".repeat(40)] {
        assert!(CodeRepositoryStatusRequest::new("repo", Some(commit), vec![]).is_err());
    }
    for invalid in [
        "",
        "../a",
        "src//a",
        "/etc/file",
        "a/./b",
        "folder/",
        "a/../b",
        "C:\\path",
        "\\\\server\\path",
        "*.md",
        "a?b",
        "a\0b",
        &"a".repeat(4097),
    ] {
        assert!(
            CodeRepositoryStatusRequest::new("repo", valid.clone(), vec![invalid.into()]).is_err(),
            "{invalid:?}"
        );
    }
    assert!(CodeRepositoryStatusRequest::new("repo", None, vec!["x".into()]).is_err());
    assert!(
        CodeRepositoryStatusRequest::new(
            "repo",
            valid.clone(),
            vec!["x".into(); MAX_REQUIRED_PATHS + 1]
        )
        .is_err()
    );
    assert!(
        CodeRepositoryStatusRequest::new(
            "repo",
            valid,
            vec!["知识/论点.md".into(); MAX_REQUIRED_PATHS]
        )
        .is_ok()
    );
    assert!(path_matches_filter("a.md", "."));
    assert!(!path_matches_filter("a.md", ""));
}

#[test]
fn responses_must_account_for_the_exact_commit_and_all_file_checks() {
    let mut status = published();
    let plain = CodeRepositoryStatusRequest::new("repo", None, vec![]).unwrap();
    let requested = CodeRepositoryStatusRequest::new(
        "repo",
        status.last_indexed_commit.clone(),
        vec!["src/main.rs".into(), "src/lib.rs".into()],
    )
    .unwrap();
    assert!(plain.matches_response(&status, None));
    assert!(!requested.matches_response(&status, None));
    let mut check = requested.clone().readiness(&status).unwrap();
    check.record_indexed_paths(&["src/main.rs".into()]);
    assert!(requested.matches_response(&status, Some(&check)));
    assert!(!plain.matches_response(&status, Some(&check)));
    check.ready = true;
    assert!(!requested.matches_response(&status, Some(&check)));
    check.reasons.clear();
    check.missing_paths.clear();
    assert!(!requested.matches_response(&status, Some(&check)));
    check.indexed_paths.insert(0, "src/lib.rs".into());
    assert!(requested.matches_response(&status, Some(&check)));
    let mut by_alias = requested.clone();
    by_alias.repository = status.alias.clone();
    assert!(by_alias.matches_response(&status, Some(&check)));
    by_alias.repository = "different-fork".into();
    assert!(!by_alias.matches_response(&status, Some(&check)));
    status.last_indexed_commit = Some("b".repeat(40));
    assert!(!requested.matches_response(&status, Some(&check)));
    status.last_indexed_scope_id = None;
    let unverified = requested.clone().readiness(&status).unwrap();
    assert!(!unverified.needs_path_lookup());
    assert!(requested.matches_response(&status, Some(&unverified)));
}
