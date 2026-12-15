//! Source evidence must identify the requested declaration across query layers.

use super::{
    CodeIndexMode, CodeIndexRequest, CodeQueryKind, CodeRepositoryRegisterRequest,
    CodeRetrievalLayer, CodeRetrievalRequest, FixtureRepo, FreshnessPolicy, RelayKnowledgeService,
    RepositoryCodeRange, context, selector, service_with_memory_store,
};

async fn index_definition_sources(repo: &FixtureRepo) -> RelayKnowledgeService {
    let service = service_with_memory_store().await;
    service
        .register_code_repository(
            CodeRepositoryRegisterRequest {
                root_path: repo.path.display().to_string(),
                alias: "fixture".to_owned(),
                path_filters: vec!["src".to_owned()],
                language_filters: Vec::new(),
            },
            context("register-methods"),
        )
        .await
        .expect("repository should register");
    service
        .index_code_repository(
            CodeIndexRequest {
                repository: selector("fixture", "HEAD"),
                mode: CodeIndexMode::Full,
                workspace_detection: Default::default(),
                freshness_policy: FreshnessPolicy::WaitUntilFresh,
                reuse_historical: false,
            },
            context("index-methods"),
        )
        .await
        .expect("repository should index");
    service
}

#[tokio::test]
async fn definition_fallback_keeps_distinct_methods_in_one_file_bound_to_their_bodies() {
    let repo = FixtureRepo::create("code-source-fallback-methods");
    let source = "class Sink:\n    def run(self):\n        return encode()\n\nclass Pump:\n    def run(self):\n        return drain()\n";
    repo.write("src/pipeline.py", source);
    let rust = "fn process(items: Option<u8>) {\n    let _ = items\n        .map(|v| transform_value(v));\n}\n\nfn transform_value<T>(value: T) -> T { value }\n";
    repo.write("src/transform.rs", rust);
    repo.git(["add", "."]);
    repo.git(["commit", "-m", "two methods"]);
    let service = index_definition_sources(&repo).await;

    let response = service
        .query_code_repository(
            CodeRetrievalRequest::new(
                "lang:python run",
                selector("fixture", "HEAD"),
                CodeQueryKind::Definition,
                4,
                FreshnessPolicy::AllowStale,
            )
            .expect("definition query should validate"),
            context("read-methods"),
        )
        .await
        .expect("definition query should return both methods");

    assert_eq!(response.results.len(), 2, "{:?}", response.results);
    for (name, line, call) in [("Sink.run", 2, "encode()"), ("Pump.run", 6, "drain()")] {
        let hit = response
            .results
            .iter()
            .find(|hit| {
                hit.canonical_symbol_id
                    .as_deref()
                    .is_some_and(|id| id.ends_with(name))
            })
            .expect("each declaration needs its own symbol");
        assert_eq!(
            hit.line_range,
            RepositoryCodeRange {
                start: line,
                end: line + 1
            }
        );
        let body = &source[hit.byte_range.start as usize..hit.byte_range.end as usize];
        assert!(body.ends_with(call), "{body}");
        assert!(hit.retrieval_layers.contains(&CodeRetrievalLayer::Symbol));
        assert!(
            hit.retrieval_layers
                .contains(&CodeRetrievalLayer::Definition)
        );
    }
    assert_ne!(
        response.results[0].symbol_snapshot_id,
        response.results[1].symbol_snapshot_id
    );
    for limit in [1, 4] {
        let qualified = service
            .query_code_repository(
                CodeRetrievalRequest::new(
                    "lang:python Pump.run",
                    selector("fixture", "HEAD"),
                    CodeQueryKind::Definition,
                    limit,
                    FreshnessPolicy::AllowStale,
                )
                .expect("qualified query should validate"),
                context("read-pump-run"),
            )
            .await
            .expect("qualified query should keep the requested owner");
        assert_eq!(qualified.results.len(), 1);
        assert_eq!(qualified.results[0].line_range.start, 6);
        assert!(
            qualified.results[0]
                .canonical_symbol_id
                .as_deref()
                .unwrap()
                .ends_with("Pump.run")
        );
    }
    let generic = service
        .query_code_repository(
            CodeRetrievalRequest::new(
                "lang:rust transform_value",
                selector("fixture", "HEAD"),
                CodeQueryKind::Definition,
                1,
                FreshnessPolicy::AllowStale,
            )
            .expect("generic query should validate"),
            context("read-generic"),
        )
        .await
        .expect("a callback call must not displace the generic declaration");
    assert_eq!(generic.results.len(), 1);
    let hit = &generic.results[0];
    assert_eq!(hit.path, "src/transform.rs");
    assert_eq!(hit.line_range.start, 6);
    assert!(hit.symbol_snapshot_id.is_some());
    assert!(
        hit.canonical_symbol_id
            .as_deref()
            .unwrap()
            .ends_with("transform_value")
    );
    assert_eq!(
        &rust[hit.byte_range.start as usize..hit.byte_range.end as usize],
        "fn transform_value<T>(value: T) -> T { value }"
    );
}

#[tokio::test]
async fn rust_qualified_definitions_require_the_requested_type() {
    let repo = FixtureRepo::create("code-rust-method-owners");
    let source = "struct Sink;\nimpl Sink { fn flush() { drain() } }\nstruct Pump;\nimpl Pump { fn flush() { fill() } }\ntrait Output { fn flush(); }\nimpl Output for Pump { fn flush() {} }\nfn flush() {}\nenum Phase { Waiting(u8), Done }\nenum HiddenPhase { Waiting }\nimpl Remote { fn flush() { send() } }\n";
    repo.write("src/devices.rs", source);
    repo.write(
        "src/client.rs",
        "fn process() { Missing::flush(); Pump::flush(); }\n",
    );
    repo.git(["add", "."]);
    repo.git([
        "commit",
        "-m",
        "separate inherent members from trait methods",
    ]);
    let service = index_definition_sources(&repo).await;
    for kind in [CodeQueryKind::Definition, CodeQueryKind::Symbol] {
        for (query, line, body) in [
            ("lang:rust Sink::flush", 2, "fn flush() { drain() }"),
            ("lang:rust Pump::flush", 4, "fn flush() { fill() }"),
            (
                "lang:rust path:devices name:flush Pump::flush",
                4,
                "fn flush() { fill() }",
            ),
            ("lang:rust Phase::Waiting", 8, "Waiting(u8)"),
            ("lang:rust HiddenPhase::Waiting", 9, "Waiting"),
            ("lang:rust WrongPhase::Waiting", 0, ""),
            ("lang:rust Remote::flush", 10, "fn flush() { send() }"),
            ("lang:rust Missing::flush", 0, ""),
            ("lang:rust Output::flush", 0, ""),
            ("lang:rust path:client Pump::flush", 0, ""),
            ("lang:rust name:absent Pump::flush", 0, ""),
        ] {
            let request = CodeRetrievalRequest::new(
                query,
                selector("fixture", "HEAD"),
                kind,
                4,
                FreshnessPolicy::AllowStale,
            )
            .expect("Rust member query");
            let hits = service
                .query_code_repository(request, context("read-member"))
                .await
                .expect("scoped member search")
                .results;
            if line == 0 {
                assert!(hits.is_empty(), "{query} {hits:?}");
                continue;
            }
            assert_eq!(hits.len(), 1, "{query} {hits:?}");
            let hit = &hits[0];
            assert_eq!(hit.path, "src/devices.rs");
            assert_eq!(hit.line_range.start, line);
            assert_eq!(
                &source[hit.byte_range.start as usize..hit.byte_range.end as usize],
                body
            );
            assert!(hit.symbol_snapshot_id.is_some());
            if line == 8 || line == 9 {
                assert!(hit.edge_kind.is_none());
            } else {
                let expected = if line == 10 { "unresolved" } else { "resolved" };
                let owner = query
                    .split_whitespace()
                    .last()
                    .unwrap()
                    .split_once("::")
                    .unwrap()
                    .0;
                assert_eq!(hit.edge_kind.as_deref(), Some("type_owner"));
                assert_eq!(hit.edge_target_hint.as_deref(), Some(owner));
                assert_eq!(hit.edge_resolution_state.as_deref(), Some(expected));
            }
            assert!(
                hit.canonical_symbol_id
                    .as_deref()
                    .unwrap()
                    .ends_with(match line {
                        8 => "::Phase.Waiting",
                        9 => "::HiddenPhase.Waiting",
                        _ => "::flush",
                    })
            );
            assert!(
                !hit.retrieval_layers
                    .contains(&CodeRetrievalLayer::TextFallback)
            );
        }
    }
}
