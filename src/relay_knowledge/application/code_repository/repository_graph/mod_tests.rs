use crate::{
    api::CodeRepositoryRegisterRequest,
    domain::{
        CodeIndexMode, CodeIndexRequest, CodeRepositorySelector, FreshnessPolicy,
        RepositoryGraphNeighborhoodRequest,
    },
};

use super::super::repository::test_support::{FixtureRepo, context, service_with_memory_store};

#[tokio::test]
async fn repository_graph_neighborhood_is_bound_to_the_indexed_okf_snapshot() {
    let repo = FixtureRepo::create("okf-neighborhood");
    repo.write(
        "knowledge/investment-research/rates.md",
        "---\ntype: Research Claim\ntitle: 利率\nsources:\n  - id: pbc\n    resource: https://www.pbc.gov.cn/rates\n---\n\n政策利率。[^pbc]\n\n[^pbc]: 人民银行\n",
    );
    repo.git(["add", "."]);
    repo.git(["commit", "-m", "add knowledge"]);
    let head = repo.git_text(["rev-parse", "HEAD"]);
    let service = service_with_memory_store().await;
    service
        .register_code_repository(
            CodeRepositoryRegisterRequest {
                root_path: repo.path.display().to_string(),
                alias: "fixture".to_owned(),
                path_filters: vec!["knowledge/investment-research".to_owned()],
                language_filters: Vec::new(),
            },
            context("register-okf-neighborhood"),
        )
        .await
        .expect("repository should register");
    service
        .index_code_repository(
            CodeIndexRequest {
                repository: CodeRepositorySelector::new("fixture", "HEAD", Vec::new(), Vec::new())
                    .expect("selector"),
                mode: CodeIndexMode::Full,
                workspace_detection: Default::default(),
                freshness_policy: FreshnessPolicy::WaitUntilFresh,
                reuse_historical: false,
            },
            context("index-okf-neighborhood"),
        )
        .await
        .expect("repository should index");

    let response = service
        .repository_graph_neighborhood(
            RepositoryGraphNeighborhoodRequest::new(
                CodeRepositorySelector::new(
                    "fixture",
                    head.clone(),
                    vec!["knowledge/investment-research".to_owned()],
                    vec!["markdown".to_owned()],
                )
                .expect("selector"),
                "knowledge/investment-research/rates.md",
                1,
                100,
                200,
            )
            .expect("request"),
            context("query-okf-neighborhood"),
        )
        .await
        .expect("neighborhood should query");

    assert_eq!(response.schema_version, 1);
    assert_eq!(response.scope.resolved_commit_sha, head);
    assert!(!response.scope.stale);
    assert!(response.nodes.iter().any(|node| node.kind == "okf_concept"));
    assert!(
        response
            .nodes
            .iter()
            .any(|node| node.kind == "external_source")
    );
    assert!(
        response
            .edges
            .iter()
            .any(|edge| edge.kind == "cites_source")
    );
}

#[tokio::test]
async fn changed_and_deleted_links_are_retracted_without_mutating_an_older_scope() {
    let repo = FixtureRepo::create("okf-retraction");
    let old = "---\ntype: Research\ntitle: Same heading\n---\n[old](past.md)";
    let new = "---\ntype: Research\ntitle: Same heading\n---\n[new](current.md)";
    repo.write("kb/claim.md", old);
    repo.write("kb/past.md", "---\ntype: Page\n---\n[previous](claim.md)");
    repo.write("kb/current.md", "---\ntype: Page\n---\n");
    repo.write("kb/backlink.md", "---\ntype: Page\n---\n[claim](claim.md)");
    repo.git(["add", "."]);
    repo.git(["commit", "-m", "First revision"]);
    let first = repo.git_text(["rev-parse", "HEAD"]);
    let service = service_with_memory_store().await;
    service
        .register_code_repository(
            CodeRepositoryRegisterRequest {
                root_path: repo.path.display().to_string(),
                alias: "kb".into(),
                path_filters: vec!["kb".into()],
                language_filters: vec![],
            },
            context("register"),
        )
        .await
        .unwrap();
    let index = |sha: &str, mode| CodeIndexRequest {
        repository: CodeRepositorySelector::new("kb", sha, Vec::new(), Vec::new()).unwrap(),
        mode,
        workspace_detection: Default::default(),
        freshness_policy: FreshnessPolicy::WaitUntilFresh,
        reuse_historical: false,
    };
    let request = |sha: &str| {
        RepositoryGraphNeighborhoodRequest::new(
            CodeRepositorySelector::new("kb", sha, vec!["kb".into()], vec!["markdown".into()])
                .unwrap(),
            "kb/claim.md",
            1,
            10,
            10,
        )
        .unwrap()
    };
    service
        .index_code_repository(index(&first, CodeIndexMode::Full), context("publish-first"))
        .await
        .unwrap();
    repo.write("kb/claim.md", new);
    repo.git(["rm", "kb/past.md"]);
    repo.git(["add", "."]);
    repo.git(["commit", "-m", "Replace link while keeping title"]);
    let second = repo.git_text(["rev-parse", "HEAD"]);
    let original = service
        .repository_graph_neighborhood(request(&first), context("read-first"))
        .await
        .unwrap();
    assert_eq!(original.projection_source, "indexed_okf_v1");
    assert_eq!(original.documents_examined, 4);
    assert_eq!(original.edges.len(), 3);
    service
        .index_code_repository(
            index(
                &second,
                CodeIndexMode::incremental(&first, &second).unwrap(),
            ),
            context("publish-second"),
        )
        .await
        .unwrap();
    repo.write("kb/claim.md", old); // the live worktree must never supply missing evidence
    let changed = service
        .repository_graph_neighborhood(request(&second), context("read-second"))
        .await
        .unwrap();
    assert_eq!(changed.projection_source, "indexed_okf_v1");
    assert_eq!(changed.documents_examined, 3);
    assert_eq!(changed.scope.resolved_commit_sha, second);
    assert_ne!(changed.scope.scope_id, original.scope.scope_id);
    assert_eq!(
        changed.content_integrity.source_scope.as_ref(),
        Some(&changed.scope.scope_id)
    );
    assert_eq!(changed.edges.len(), 2);
    assert_eq!(changed.nodes[0].label, "Same heading");
    assert_eq!(
        changed
            .nodes
            .iter()
            .filter_map(|n| n.path.as_deref())
            .collect::<Vec<_>>(),
        ["kb/claim.md", "kb/backlink.md", "kb/current.md"]
    );
    let history = service
        .repository_graph_neighborhood(request(&first), context("read-history"))
        .await
        .unwrap();
    assert_eq!(history.edges, original.edges);
    assert_eq!(history.nodes, original.nodes);
}
