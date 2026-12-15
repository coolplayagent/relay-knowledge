use super::*;
use crate::application::code_repository::repository::test_support::{
    context, indexed_language_fixture,
};
use crate::domain::{CodeRepositorySelector, FreshnessPolicy};

#[tokio::test]
async fn context_expansion_pins_language_evidence_and_respects_code_visibility() {
    let (repo, service, _) = indexed_language_fixture(&[]).await;
    let commit = repo.git_text(["rev-parse", "HEAD"]);
    for include_code in [true, false] {
        let request = CodeGraphContextRequest::new(
            CodeRepositorySelector::new("fixture", "HEAD", vec!["src".into()], vec!["java".into()])
                .unwrap(),
            "Owner language:java",
            10,
            FreshnessPolicy::WaitUntilFresh,
            32_768,
            include_code,
            false,
        )
        .unwrap();
        let response = service
            .codegraph_context(request, context("language-context"))
            .await
            .unwrap();
        assert_eq!(response.repository_scope.resolved_commit_sha, commit);
        assert!(!response.pack.entry_points.is_empty());
        assert!(
            !response.pack.graph_paths.is_empty(),
            "context must retain expansion evidence"
        );
        if include_code {
            assert!(
                response
                    .pack
                    .graph_paths
                    .iter()
                    .any(|hit| hit.excerpt.contains("run calls target")),
                "{:?}",
                response.pack.graph_paths
            );
        }
        let hits = response
            .pack
            .entry_points
            .iter()
            .chain(&response.pack.related_symbols)
            .chain(&response.pack.graph_paths)
            .collect::<Vec<_>>();
        assert!(hits.iter().all(|hit| hit.path == "src/Owner.java"
            && hit.language_id == "java"
            && hit.resolved_commit_sha == commit
            && hit.scope_id == response.repository_scope.scope_id));
        assert!(response.budget.context_bytes <= response.budget.max_context_bytes);
        if include_code {
            assert!(!response.pack.code_excerpts.is_empty());
        } else {
            assert!(response.pack.code_excerpts.is_empty());
            assert!(hits.iter().all(|hit| hit.excerpt.is_empty()));
        }
    }
}

#[tokio::test]
async fn context_does_not_reuse_a_snapshot_that_lacks_the_requested_language() {
    let (_, service, _) = indexed_language_fixture(&["java"]).await;
    let request = CodeGraphContextRequest::new(
        CodeRepositorySelector::new("fixture", "HEAD", vec![], vec!["python".into()]).unwrap(),
        "Owner",
        3,
        FreshnessPolicy::WaitUntilFresh,
        1024,
        false,
        false,
    )
    .unwrap();
    let error = service
        .codegraph_context(request, context("missing-language-context"))
        .await
        .unwrap_err();
    assert!(
        error.message.contains("scope") || error.message.contains("index"),
        "{error:?}"
    );
}

#[tokio::test]
async fn context_empty_search_has_no_fabricated_graph_evidence() {
    let (_, service, _) = indexed_language_fixture(&["java"]).await;
    let request = CodeGraphContextRequest::new(
        CodeRepositorySelector::new("fixture", "HEAD", vec![], vec!["java".into()]).unwrap(),
        "unfindable_unique_query",
        1,
        FreshnessPolicy::WaitUntilFresh,
        1024,
        true,
        false,
    )
    .unwrap();
    let response = service
        .codegraph_context(request, context("empty-language-context"))
        .await
        .unwrap();
    assert!(response.pack.entry_points.is_empty());
    assert!(response.pack.graph_paths.is_empty());
    assert_eq!(response.budget.returned_count, 0);
    assert!(!response.truncated);
}

#[tokio::test]
async fn a_context_followup_rejects_identity_drift_even_if_the_alias_is_still_fresh() {
    let (_, service, _) = indexed_language_fixture(&[]).await;
    let request = CodeRetrievalRequest::new(
        "Owner",
        CodeRepositorySelector::new("fixture", "HEAD", vec![], vec!["java".into()]).unwrap(),
        CodeQueryKind::Hybrid,
        3,
        FreshnessPolicy::AllowStale,
    )
    .unwrap();
    let primary = service
        .query_code_repository(request, context("pin-current"))
        .await
        .unwrap();
    for field in ["scope", "tree", "repo", "commit"] {
        let mut pin = primary.scope.clone();
        match field {
            "scope" => pin.scope_id.push_str("-other"),
            "tree" => pin.tree_hash.push_str("-other"),
            "repo" => pin.repository_id.push_str("-other"),
            _ => pin.resolved_commit_sha.push_str("-other"),
        }
        let error = service
            .query_pinned_code(primary.request.clone(), context("pin-drift"), &pin)
            .await
            .unwrap_err();
        assert!(error.message.contains("pinned"), "{field}: {error:?}");
    }
}

#[tokio::test]
async fn identical_trees_keep_each_published_commits_identity_on_every_hit() {
    use crate::domain::{CodeIndexMode, CodeIndexRequest};
    use crate::storage::CodeQueryReadStore as _;

    let (repo, service, store) = indexed_language_fixture(&[]).await;
    let first = repo.git_text(["rev-parse", "HEAD"]);
    repo.git([
        "commit",
        "--allow-empty",
        "-m",
        "same content, different revision",
    ]);
    let second = repo.git_text(["rev-parse", "HEAD"]);
    assert_ne!(first, second);
    let latest = service
        .index_code_repository(
            CodeIndexRequest {
                repository: CodeRepositorySelector::new("fixture", "HEAD", vec![], vec![]).unwrap(),
                mode: CodeIndexMode::Full,
                workspace_detection: Default::default(),
                freshness_policy: FreshnessPolicy::WaitUntilFresh,
                reuse_historical: false,
            },
            context("index-identical-tree"),
        )
        .await
        .unwrap();
    let scope = latest.scope.scope_id;
    for commit in [first, second] {
        let request = CodeGraphContextRequest::new(
            CodeRepositorySelector::new("fixture", &commit, vec![], vec!["java".into()]).unwrap(),
            "Owner",
            10,
            FreshnessPolicy::WaitUntilFresh,
            32_768,
            true,
            false,
        )
        .unwrap();
        let response = service
            .codegraph_context(request, context("same-tree-context"))
            .await
            .unwrap();
        assert_eq!(response.repository_scope.scope_id, scope);
        assert_eq!(response.repository_scope.resolved_commit_sha, commit);
        let pack = response.pack;
        assert!(!pack.entry_points.is_empty() && !pack.graph_paths.is_empty());
        assert!(
            pack.entry_points
                .iter()
                .chain(&pack.related_symbols)
                .chain(&pack.graph_paths)
                .all(|hit| hit.resolved_commit_sha == commit && hit.scope_id == scope)
        );
    }
    let unknown = CodeRetrievalRequest::new(
        "Owner",
        CodeRepositorySelector::new("fixture", "0".repeat(40), vec![], vec![]).unwrap(),
        CodeQueryKind::Definition,
        1,
        FreshnessPolicy::AllowStale,
    )
    .unwrap();
    assert!(store.search_code_scope(scope, unknown).await.is_err());
}
