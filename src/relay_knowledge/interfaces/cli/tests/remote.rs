use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::*;
use crate::{
    api::{InterfaceKind, RequestContext},
    domain::{CodeQueryKind, SoftwareGlobalKind},
    env::NetworkEnvOverrides,
};

#[test]
fn parses_global_remote_service_url() {
    let command = CliCommand::parse([
        "repo",
        "query",
        "core",
        "--query",
        "retry_policy",
        "--remote",
        "http://127.0.0.1:8791",
        "--format",
        "json",
    ])
    .expect("remote repo query command should parse");

    assert_eq!(command.format, OutputFormat::Json);
    assert_eq!(
        command.remote_base_url,
        Some("http://127.0.0.1:8791".to_owned())
    );
    assert!(matches!(command.action, CliAction::Repo(_)));
}

#[tokio::test]
async fn remote_repo_query_posts_stable_code_api_and_renders_response() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("listener should bind");
    let addr = listener.local_addr().expect("listener addr should resolve");
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("client should connect");
        let mut buffer = vec![0; 4096];
        let count = stream.read(&mut buffer).await.expect("request should read");
        let request = String::from_utf8_lossy(&buffer[..count]);
        assert!(request.starts_with("POST /api/v1/code/repositories/org%2Frepo/query HTTP/1.1"));
        assert!(request.contains("x-relay-request-id: req-remote-query"));
        assert!(request.contains("\"query\":\"retry_policy\""));
        assert!(request.contains("\"repository\":\"org/repo\""));
        assert!(request.contains("\"code_query_kind\":\"definition\""));
        assert!(request.contains("\"exclude_generated\":true"));
        let response = json!({
            "metadata": {
                "trace_id": "trace-remote-query",
                "request_id": "req-remote-query",
                "graph_version": 1,
                "stale": false
            },
            "scope": {
                "scope_id": "git_snapshot:0000000000000001",
                "repository_id": "repo:org/repo",
                "alias": "org/repo",
                "requested_ref": "HEAD",
                "resolved_commit_sha": "abc",
                "tree_hash": "tree",
                "path_filters": [],
                "language_filters": [],
                "index_versions": ["code:git_snapshot:0000000000000001:tree"],
                "stale": false
            },
            "request": {
                "query": "retry_policy",
                "repository": {
                    "repository": "org/repo",
                    "ref_selector": "HEAD",
                    "path_filters": [],
                    "language_filters": []
                },
                "code_query_kind": "definition",
                "limit": 5,
                "freshness_policy": "allow_stale"
            },
            "results": []
        })
        .to_string();
        let response_head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
            response.len()
        );
        stream
            .write_all(response_head.as_bytes())
            .await
            .expect("response head should write");
        stream
            .write_all(response.as_bytes())
            .await
            .expect("response body should write");
    });
    let action = CliAction::Repo(repo::RepoCommand::Query {
        alias: "org/repo".to_owned(),
        query: "retry_policy".to_owned(),
        kind: CodeQueryKind::Definition,
        limit: 5,
        ref_selector: "HEAD".to_owned(),
        path_filters: Vec::new(),
        language_filters: Vec::new(),
        freshness: FreshnessPolicy::AllowStale,
        exclude_generated: true,
    });

    let output = remote::run_remote(
        &NetworkEnvOverrides::default(),
        &format!("http://{addr}"),
        &action,
        context("remote-query"),
        OutputFormat::Json,
    )
    .await
    .expect("remote query should run")
    .expect("repo query should be supported");

    let value: Value = serde_json::from_str(output.trim()).expect("remote output should be JSON");
    assert_eq!(value["request"]["query"], "retry_policy");
    assert_eq!(value["results"].as_array().expect("results array").len(), 0);
    server.await.expect("server task should finish");
}

#[tokio::test]
async fn remote_repo_list_reads_indexed_repositories_collection() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("listener should bind");
    let addr = listener.local_addr().expect("listener addr should resolve");
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("client should connect");
        let mut buffer = vec![0; 4096];
        let count = stream.read(&mut buffer).await.expect("request should read");
        let request = String::from_utf8_lossy(&buffer[..count]);
        assert!(request.starts_with("GET /api/v1/code/repositories HTTP/1.1"));
        assert!(request.contains("x-relay-request-id: req-remote-list"));
        let response = json!({
            "metadata": {
                "trace_id": "trace-remote-list",
                "request_id": "req-remote-list",
                "graph_version": 1,
                "stale": false
            },
            "repositories": [{
                "repository_id": "repo:fixture",
                "alias": "fixture",
                "root_path": "/tmp/fixture",
                "path_filters": [],
                "language_filters": [],
                "last_indexed_scope_id": "git_snapshot:0000000000000001",
                "last_indexed_commit": "abc",
                "tree_hash": "tree",
                "state": "fresh",
                "indexed_file_count": 1,
                "symbol_count": 2,
                "reference_count": 3,
                "chunk_count": 4,
                "stale": false
            }]
        })
        .to_string();
        let response_head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
            response.len()
        );
        stream
            .write_all(response_head.as_bytes())
            .await
            .expect("response head should write");
        stream
            .write_all(response.as_bytes())
            .await
            .expect("response body should write");
    });

    let output = remote::run_remote(
        &NetworkEnvOverrides::default(),
        &format!("http://{addr}"),
        &CliAction::Repo(repo::RepoCommand::List),
        context("remote-list"),
        OutputFormat::Json,
    )
    .await
    .expect("remote repository list should run")
    .expect("repo list should be supported");

    let value: Value = serde_json::from_str(output.trim()).expect("remote output should be JSON");
    assert_eq!(value["repositories"][0]["alias"], "fixture");
    assert_eq!(value["repositories"][0]["state"], "fresh");
    server.await.expect("server task should finish");
}

#[tokio::test]
async fn remote_repo_index_worktree_ref_posts_overlay_request() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("listener should bind");
    let addr = listener.local_addr().expect("listener addr should resolve");
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("client should connect");
        let mut buffer = vec![0; 4096];
        let count = stream.read(&mut buffer).await.expect("request should read");
        let request = String::from_utf8_lossy(&buffer[..count]);
        assert!(request.starts_with("POST /api/v1/code/repositories/fixture/index HTTP/1.1"));
        assert!(request.contains("x-relay-request-id: req-remote-worktree-index"));
        assert!(request.contains("\"mode\":\"worktree_overlay\""));
        assert!(request.contains("\"repository\":\"fixture\""));
        assert!(request.contains("\"ref_selector\":\"HEAD\""));
        let response = json!({
            "metadata": {
                "trace_id": "trace-remote-worktree-index",
                "request_id": "req-remote-worktree-index",
                "graph_version": 1,
                "stale": false
            },
            "scope": {
                "scope_id": "git_snapshot:0000000000000001",
                "repository_id": "repo:fixture",
                "alias": "fixture",
                "requested_ref": "worktree",
                "resolved_commit_sha": "worktree:abc",
                "tree_hash": "tree",
                "path_filters": [],
                "language_filters": [],
                "indexed_file_count": 1,
                "index_versions": ["code:git_snapshot:0000000000000001:tree"],
                "stale": false
            },
            "summary": null,
            "status": {
                "repository_id": "repo:fixture",
                "alias": "fixture",
                "root_path": "/tmp/fixture",
                "path_filters": [],
                "language_filters": [],
                "last_indexed_scope_id": "git_snapshot:0000000000000001",
                "last_indexed_commit": "worktree:abc",
                "tree_hash": "tree",
                "state": "indexed",
                "indexed_file_count": 1,
                "symbol_count": 1,
                "reference_count": 0,
                "chunk_count": 0,
                "stale": false
            },
            "task": null,
            "checkpoint": null
        })
        .to_string();
        let response_head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
            response.len()
        );
        stream
            .write_all(response_head.as_bytes())
            .await
            .expect("response head should write");
        stream
            .write_all(response.as_bytes())
            .await
            .expect("response body should write");
    });
    let action = CliAction::Repo(repo::RepoCommand::Index {
        alias: "fixture".to_owned(),
        ref_selector: "worktree".to_owned(),
        dry_run: false,
        reuse_historical: false,
    });

    let output = remote::run_remote(
        &NetworkEnvOverrides::default(),
        &format!("http://{addr}"),
        &action,
        context("remote-worktree-index"),
        OutputFormat::Json,
    )
    .await
    .expect("remote worktree index should run")
    .expect("repo index should be supported");

    let value: Value = serde_json::from_str(output.trim()).expect("remote output should be JSON");
    assert_eq!(value["scope"]["requested_ref"], "worktree");
    assert_eq!(value["scope"]["resolved_commit_sha"], "worktree:abc");
    server.await.expect("server task should finish");
}

#[tokio::test]
async fn remote_repo_software_posts_stable_code_api_and_kind() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("listener should bind");
    let addr = listener.local_addr().expect("listener addr should resolve");
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("client should connect");
        let mut buffer = vec![0; 4096];
        let count = stream.read(&mut buffer).await.expect("request should read");
        let request = String::from_utf8_lossy(&buffer[..count]);
        assert!(request.starts_with("POST /api/v1/code/repositories/fixture/software HTTP/1.1"));
        assert!(request.contains("x-relay-trace-id: trace-remote-software"));
        assert!(request.contains("\"repository\":\"fixture\""));
        assert!(request.contains("\"kind\":\"dependencies\""));
        assert!(request.contains("\"cursor\":\"sw1:abcd\""));
        let response = json!({
            "metadata": {
                "trace_id": "trace-remote-software",
                "request_id": "req-remote-software",
                "graph_version": 1,
                "stale": false
            },
            "scope": {
                "scope_id": "git_snapshot:0000000000000001",
                "repository_id": "repo:fixture",
                "alias": "fixture",
                "requested_ref": "HEAD",
                "resolved_commit_sha": "abc",
                "tree_hash": "tree",
                "path_filters": [],
                "language_filters": [],
                "index_versions": ["code:git_snapshot:0000000000000001:tree"],
                "stale": false
            },
            "request": {
                "repository": {
                    "repository": "fixture",
                    "ref_selector": "HEAD",
                    "path_filters": [],
                    "language_filters": []
                },
                "kind": "relationships",
                "freshness_policy": "allow_stale",
                "limit": 25
            },
            "status": {
                "repository_id": "repo:fixture",
                "source_scope": "git_snapshot:0000000000000001",
                "projected_graph_version": 1,
                "stale": false,
                "component_count": 0,
                "sdk_usage_count": 0,
                "file_count": 0,
                "topic_count": 0,
                "relationship_count": 0,
                "build_target_count": 0,
                "iac_resource_count": 0,
                "design_element_count": 0
            },
            "components": [],
            "dependency_usages": [],
            "sdk_usages": [],
            "files": [],
            "topics": [],
            "relationships": [],
            "build_targets": [],
            "iac_resources": [],
            "design_elements": []
        })
        .to_string();
        let response_head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
            response.len()
        );
        stream
            .write_all(response_head.as_bytes())
            .await
            .expect("response head should write");
        stream
            .write_all(response.as_bytes())
            .await
            .expect("response body should write");
    });
    let action = CliAction::Repo(repo::RepoCommand::Software {
        cursor: Some("sw1:abcd".into()),
        path_filters: Vec::new(),
        alias: "fixture".to_owned(),
        ref_selector: "HEAD".to_owned(),
        kind: SoftwareGlobalKind::Dependencies,
        freshness: FreshnessPolicy::AllowStale,
        limit: 25,
    });

    let output = remote::run_remote(
        &NetworkEnvOverrides::default(),
        &format!("http://{addr}"),
        &action,
        context("remote-software"),
        OutputFormat::Json,
    )
    .await
    .expect("remote software query should run")
    .expect("repo software should be supported");

    let value: Value = serde_json::from_str(output.trim()).expect("remote output should be JSON");
    assert_eq!(value["request"]["kind"], "relationships");
    assert_eq!(
        value["relationships"]
            .as_array()
            .expect("relationships array")
            .len(),
        0
    );
    server.await.expect("server task should finish");
}

#[tokio::test]
async fn remote_index_reset_and_worker_are_rejected_without_local_fallback() {
    for action in [
        CliAction::Repo(repo::RepoCommand::IndexReset {
            alias: "fixture".to_owned(),
        }),
        CliAction::Repo(repo::RepoCommand::IndexWorker { task_id: None }),
    ] {
        let error = remote::run_remote(
            &NetworkEnvOverrides::default(),
            "http://127.0.0.1:1",
            &action,
            context("remote-maintenance"),
            OutputFormat::Json,
        )
        .await
        .expect_err("remote maintenance should be rejected before transport");

        assert!(
            error
                .to_string()
                .contains("run maintenance on the service host")
        );
    }
}

fn context(name: &str) -> RequestContext {
    RequestContext::with_ids(
        InterfaceKind::Cli,
        format!("req-{name}"),
        format!("trace-{name}"),
    )
}

#[path = "remote_diagnostics.rs"]
mod diagnostics_tests;

#[tokio::test]
async fn remote_status_requires_the_requested_revision_and_encoded_files() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let commit = "a".repeat(40);
    let path = "src/file & more.rs";
    let check = crate::domain::CodeRepositoryStatusRequest::new(
        "fixture",
        Some(commit.clone()),
        vec![path.into()],
    )
    .unwrap();
    let server = tokio::spawn(async move {
        let scope = crate::domain::code_snapshot_scope_id("repo", "tree", &[], &[]);
        let response = json!({
            "metadata":{"trace_id":"trace-remote-status","request_id":"req-remote-status","graph_version":1,"stale":false},
            "status":{
                "repository_id":"repo", "alias":"fixture", "root_path":"/tmp/fixture",
                "path_filters":[], "language_filters":[], "last_indexed_scope_id":scope,
                "last_indexed_commit":commit, "tree_hash":"tree","state":"fresh",
                "indexed_file_count":1,"symbol_count":0,"reference_count":0,"chunk_count":1,
                "stale":false,"content_integrity":crate::domain::CodeContentIntegrity::measured(scope.clone(),0)
            },
            "retention":{"repository_id":"repo","retained_scope_count":1,"prunable_scope_count":0,
                "pruned_scope_count":0,"retained_scopes":[scope],"prunable_scopes":[],"pruned_scopes":[]},
            "readiness":{"ready":true,"expected_commit":commit,"reasons":[],"indexed_paths":[path],
                "missing_paths":[],"outside_scope_paths":[],"unverified_paths":[]}
        });
        for case in ["complete", "other_repository", "omitted_path", "legacy"] {
            let mut response = response.clone();
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") && request.len() < 4096 {
                let mut buffer = [0; 1024];
                let count = stream.read(&mut buffer).await.unwrap();
                assert!(count > 0);
                request.extend_from_slice(&buffer[..count]);
            }
            let request = String::from_utf8(request).unwrap();
            assert!(request.starts_with(&format!(
                "GET /api/v1/code/repositories/fixture/status?ref=HEAD&expect_commit={commit}&required_paths=%5B%22src%2Ffile+%26+more.rs%22%5D HTTP/1.1"
            )), "{request}");
            if case == "other_repository" {
                response["status"]["alias"] = json!("other-fork");
            } else if case == "omitted_path" {
                response["readiness"]["indexed_paths"] = json!([]);
            } else if case == "legacy" {
                response.as_object_mut().unwrap().remove("readiness");
            }
            let body = response.to_string();
            let reply = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(reply.as_bytes()).await.unwrap();
        }
    });
    let action = CliAction::Repo(repo::RepoCommand::Status(check));
    for supported in [true, false, false, false] {
        let result = remote::run_remote(
            &NetworkEnvOverrides::default(),
            &format!("http://{addr}"),
            &action,
            context("remote-status"),
            OutputFormat::Json,
        )
        .await;
        if supported {
            let body = result.unwrap().unwrap();
            assert_eq!(
                serde_json::from_str::<Value>(&body).unwrap()["readiness"]["ready"],
                true
            );
        } else {
            assert!(
                matches!(result, Err(CliError::ApiFailed(message)) if message.contains("readiness"))
            );
        }
    }
    server.await.unwrap();
}
