use std::{
    fs,
    path::PathBuf,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{
    api::{
        IngestEvidence, IngestEvidenceExtraction, IngestRequest, InterfaceKind,
        ProposalDecisionApiRequest, ProposalListApiRequest, RequestContext, ServicePlanRequest,
        WorkerRunRequest, WorkerStatusRequest,
    },
    application::{RelayKnowledgeService, RuntimeConfiguration},
    domain::{
        CodeIndexBatch, CodeIndexMode, CodeIndexPublicationFence, CodeIndexResourceBudget,
        CodeIndexSession, CodeParseStatus, CodeRepositoryRegistration, EvidenceModality,
        ProposalState, RepositoryCodeFileRecord, ServiceManagerAction, ServiceOperatorState,
        WorkerKind,
    },
    env::{EnvironmentConfig, PlatformKind},
    storage::{
        CodeIndexPublicationStore as _, CodeIndexSourceStore as _, CodeIndexTaskClaimRequest,
        CodeIndexTaskFailure, CodeIndexTaskSeed, CodeIndexTaskStore as _,
        CodeScopeRetentionStore as _, KnowledgeStore, RepositoryCatalogStore as _,
        SqliteGraphStore,
    },
};

#[tokio::test]
async fn service_status_reports_current_graph_version() {
    let service = service_with_memory_store().await;
    service
        .ingest(
            ingest_request(vec![ingest_evidence(
                "ev-service",
                "Service status tracks graph versions",
                Vec::new(),
            )]),
            RequestContext::with_ids(InterfaceKind::Cli, "req-ingest", "trace-ingest"),
        )
        .await
        .expect("ingest should succeed");

    let response = service
        .service_status(RequestContext::with_ids(
            InterfaceKind::Cli,
            "req-service",
            "trace-service",
        ))
        .await
        .expect("service status should load");

    assert_eq!(response.metadata.graph_version, 1);
    assert_eq!(response.metadata.trace_id, "trace-service");
    assert!(response.watcher.enabled);
    assert_eq!(response.watcher.commit_reconcile_interval_ms, 5000);
}

#[tokio::test]
async fn code_index_task_idle_retention_cleans_failed_partial_scope_without_active_publication() {
    let store = Arc::new(SqliteGraphStore::open_in_memory().expect("store should open"));
    store
        .upsert_code_repository(
            CodeRepositoryRegistration::new("repo", "fixture", "/tmp/repo", Vec::new(), Vec::new())
                .expect("registration should validate"),
        )
        .await
        .expect("repository should persist");
    let queued = store
        .queue_code_index_task(code_index_seed("partial", "scope-partial", 10))
        .await
        .expect("failed full task should queue");
    let claimed = store
        .claim_code_index_task(CodeIndexTaskClaimRequest {
            task_id: Some(queued.task_id),
            lease_owner: "worker-partial".to_owned(),
            lease_duration_ms: 60_000,
            max_attempts: 1,
            now_ms: current_time_millis(),
        })
        .await
        .expect("failed full task should claim")
        .expect("failed full task should exist");
    let publication_fence = CodeIndexPublicationFence {
        repository_id: claimed.repository_id.clone(),
        task_id: claimed.task_id.clone(),
        lease_owner: claimed
            .lease_owner
            .clone()
            .expect("claimed task should own a lease"),
        attempt_count: claimed.attempt_count,
        generation: claimed.publication_generation,
    };
    store
        .begin_code_index_session_with_fence(
            CodeIndexSession {
                repository_id: "repo".to_owned(),
                source_scope: "scope-partial".to_owned(),
                base_resolved_commit_sha: None,
                resolved_commit_sha: "commit-scope-partial".to_owned(),
                tree_hash: "tree-scope-partial".to_owned(),
                path_filters: Vec::new(),
                language_filters: Vec::new(),
                full_replace: true,
                total_path_count: 2,
                changed_path_count: 2,
                skipped_unchanged_count: 0,
                deleted_paths: Vec::new(),
                changed_paths: Vec::new(),
                tombstones: Vec::new(),
                workspaces: Vec::new(),
                resource_budget: CodeIndexResourceBudget::new(1, 1024, 1024)
                    .expect("budget should validate"),
            },
            publication_fence.clone(),
        )
        .await
        .expect("failed full checkpoint should begin");
    store
        .apply_code_index_batch_with_fence(
            CodeIndexBatch {
                repository_id: "repo".to_owned(),
                source_scope: "scope-partial".to_owned(),
                batch_index: 1,
                parsed_byte_count: 1,
                files: vec![RepositoryCodeFileRecord {
                    okf_projection_v1: None,
                    repository_id: "repo".to_owned(),
                    source_scope: "scope-partial".to_owned(),
                    file_id: "file".to_owned(),
                    path: "src/lib.rs".to_owned(),
                    language_id: "rust".to_owned(),
                    blob_hash: "blob".to_owned(),
                    byte_len: 1,
                    line_count: 1,
                    parse_status: CodeParseStatus::Parsed,
                    is_generated: false,
                    degraded_reason: None,
                }],
                symbols: Vec::new(),
                references: Vec::new(),
                imports: Vec::new(),
                dependencies: Vec::new(),
                feature_flags: Vec::new(),
                framework_nodes: Vec::new(),
                framework_edges: Vec::new(),
                routes: Vec::new(),
                chunks: Vec::new(),
                diagnostics: Vec::new(),
            },
            publication_fence,
        )
        .await
        .expect("partial fact batch should persist");
    store
        .fail_code_index_task(CodeIndexTaskFailure {
            task_id: claimed.task_id.clone(),
            lease_owner: claimed
                .lease_owner
                .expect("claimed task should own a lease"),
            attempt_count: claimed.attempt_count,
            publication_generation: claimed.publication_generation,
            error_kind: "fixture".to_owned(),
            error_message: "stopped".to_owned(),
            retry_backoff_ms: 1,
            max_attempts: 1,
            now_ms: current_time_millis(),
        })
        .await
        .expect("failed full task should become dead-letter");
    let service = RelayKnowledgeService::with_store(
        runtime().await,
        store.clone() as Arc<dyn KnowledgeStore>,
    );

    let mut made_progress = false;
    for _ in 0..80 {
        let pending = service
            .run_code_scope_retention_once()
            .await
            .expect("idle retention pass should run");
        made_progress |= pending;
        if !pending {
            break;
        }
    }

    assert!(made_progress);
    assert!(
        store
            .code_index_checkpoint("scope-partial".to_owned())
            .await
            .expect("partial checkpoint should query")
            .is_none()
    );
    assert!(
        store
            .code_index_task(claimed.task_id)
            .await
            .expect("partial task should query")
            .is_none()
    );
    assert!(
        store
            .code_file_fingerprints("repo".to_owned())
            .await
            .expect("repository fingerprints should query after partial scope cleanup")
            .is_empty()
    );
    let retention = store
        .code_scope_retention("repo".to_owned())
        .await
        .expect("retention status should query");
    assert!(!retention.maintenance_pending);
    assert!(retention.retiring_jobs.is_empty());
}

#[tokio::test]
async fn code_index_task_local_maintenance_reports_errors_without_starving_healthy_work() {
    let database_root = unique_temp_dir("code-index-maintenance-errors");
    let database_path = database_root.join("knowledge.db");
    let store = Arc::new(SqliteGraphStore::open(&database_path).expect("store should open"));
    for (repository_id, alias) in [
        ("repo-pending", "a-pending"),
        ("repo-idle", "m-idle"),
        ("repo-broken", "z-broken"),
    ] {
        store
            .upsert_code_repository(
                CodeRepositoryRegistration::new(
                    repository_id,
                    alias,
                    format!("/tmp/{repository_id}"),
                    Vec::new(),
                    Vec::new(),
                )
                .expect("registration should validate"),
            )
            .await
            .expect("repository should persist");
    }
    let mut seed = code_index_seed("broken-retention", "scope-broken", 10);
    seed.repository_id = "repo-broken".to_owned();
    seed.alias = "z-broken".to_owned();
    let queued = store
        .queue_code_index_task(seed)
        .await
        .expect("broken repository task should queue before corruption");
    let fixture_connection =
        rusqlite::Connection::open(database_path).expect("fixture database connection should open");
    fixture_connection
        .execute(
            "INSERT INTO code_repository_scopes (
                 source_scope, repository_id, resolved_commit_sha, tree_hash,
                 path_filters_json, language_filters_json, indexed_file_count,
                 symbol_count, reference_count, chunk_count, stale, degraded_reason
             ) VALUES ('scope-pending', 'repo-pending', 'commit-pending', 'tree-pending',
                       '[]', '[]', 0, 0, 0, 0, 0, NULL)",
            [],
        )
        .expect("healthy pending scope should insert");
    fixture_connection
        .execute(
            "UPDATE code_repository_index_tasks SET mode_json = '{' WHERE task_id = ?1",
            [&queued.task_id],
        )
        .expect("invalid persisted mode fixture should update");
    drop(fixture_connection);
    let service = RelayKnowledgeService::with_store(
        runtime().await,
        store.clone() as Arc<dyn KnowledgeStore>,
    );

    let error = service
        .run_code_scope_retention_once()
        .await
        .expect_err("idle and healthy repositories must not mask a maintenance error");

    assert!(error.message.contains("invalid mode"));
    let pending = store
        .code_scope_retention("repo-pending".to_owned())
        .await
        .expect("healthy repository retention should remain queryable");
    assert_eq!(pending.retiring_job_count, 1);
}

#[tokio::test]
async fn service_status_hides_mcp_subcapabilities_when_mcp_runtime_is_disabled() {
    let store = Arc::new(SqliteGraphStore::open_in_memory().expect("store should open"));
    let environment = EnvironmentConfig::from_pairs(
        PlatformKind::Unix,
        [
            ("HOME", "/home/alice"),
            ("TMPDIR", "/tmp"),
            ("RELAY_KNOWLEDGE_HOME", "/srv/relay"),
            ("RELAY_KNOWLEDGE_MCP_STREAMABLE_HTTP_ENABLED", "false"),
        ],
    )
    .expect("environment should parse");
    let runtime = RuntimeConfiguration::from_environment(&environment)
        .await
        .expect("runtime should compose");
    let service = RelayKnowledgeService::with_store(runtime, store as Arc<dyn KnowledgeStore>);

    let response = service
        .service_status(RequestContext::with_ids(
            InterfaceKind::Cli,
            "req-service",
            "trace-service",
        ))
        .await
        .expect("service status should load");

    assert!(!response.agent_protocols.mcp_streamable_http_enabled);
    assert!(!response.agent_protocols.mcp_resources_enabled);
    assert!(!response.agent_protocols.mcp_prompts_enabled);
}

#[tokio::test]
async fn service_status_reports_code_index_master_worker_diagnostics() {
    let store = Arc::new(SqliteGraphStore::open_in_memory().expect("store should open"));
    store
        .upsert_code_repository(
            CodeRepositoryRegistration::new("repo", "fixture", "/tmp/repo", Vec::new(), Vec::new())
                .expect("registration should validate"),
        )
        .await
        .expect("repository should persist");
    let running = store
        .queue_code_index_task(code_index_seed("fp-running", "scope-running", 10))
        .await
        .expect("running task should queue");
    store
        .queue_code_index_task(code_index_seed("fp-queued", "scope-queued", 11))
        .await
        .expect("queued task should persist");
    store
        .claim_code_index_task(CodeIndexTaskClaimRequest {
            task_id: Some(running.task_id),
            lease_owner: "worker-a".to_owned(),
            lease_duration_ms: 600_000,
            max_attempts: 3,
            now_ms: current_time_millis(),
        })
        .await
        .expect("claim should load")
        .expect("task should claim");
    let environment = EnvironmentConfig::from_pairs(
        PlatformKind::Unix,
        [
            ("HOME", "/home/alice"),
            ("TMPDIR", "/tmp"),
            ("RELAY_KNOWLEDGE_HOME", "/srv/relay"),
            ("RELAY_KNOWLEDGE_CODE_INDEX_MAX_IN_FLIGHT", "4"),
        ],
    )
    .expect("environment should parse");
    let runtime = RuntimeConfiguration::from_environment(&environment)
        .await
        .expect("runtime should compose");
    let service =
        RelayKnowledgeService::with_store(runtime, store.clone() as Arc<dyn KnowledgeStore>);

    let status = service
        .service_status(RequestContext::with_ids(
            InterfaceKind::Cli,
            "req-code-index-workers",
            "trace-code-index-workers",
        ))
        .await
        .expect("service status should load");
    let project = service
        .project_status(RequestContext::with_ids(
            InterfaceKind::Cli,
            "req-project",
            "trace-project",
        ))
        .await
        .expect("project status should load");

    assert_eq!(status.code_index_workers.configured_worker_count, 4);
    assert_eq!(status.code_index_workers.active_worker_slots, 3);
    assert_eq!(status.code_index_workers.queue_depth, 1);
    assert_eq!(status.code_index_workers.queued_task_count, 1);
    assert_eq!(status.code_index_workers.running_task_count, 1);
    assert_eq!(status.code_index_workers.running_lease_count, 1);
    assert_eq!(project.runtime.code_index_max_in_flight, 4);
}

#[tokio::test]
async fn service_status_reports_partitioned_storage_diagnostics() {
    let home = unique_temp_dir("partitioned-service-status");
    let environment = EnvironmentConfig::from_pairs(
        PlatformKind::Unix,
        [
            ("HOME", "/home/alice"),
            ("TMPDIR", "/tmp"),
            (
                "RELAY_KNOWLEDGE_HOME",
                home.to_str().expect("home should be utf8"),
            ),
            ("RELAY_KNOWLEDGE_STORAGE_TOPOLOGY", "partitioned_sqlite"),
        ],
    )
    .expect("environment should parse");
    let service = RelayKnowledgeService::from_environment(&environment)
        .await
        .expect("service should compose");
    let store = service.store().await.expect("store should open");
    store
        .upsert_code_repository(
            CodeRepositoryRegistration::new(
                "repo-alpha",
                "alpha",
                "/tmp/repo-alpha",
                Vec::new(),
                Vec::new(),
            )
            .expect("registration should validate"),
        )
        .await
        .expect("repository should register");
    let status = service
        .service_status(RequestContext::with_ids(
            InterfaceKind::Cli,
            "req-storage",
            "trace-storage",
        ))
        .await
        .expect("service status should load");

    assert_eq!(status.storage.topology, "partitioned_sqlite");
    assert_eq!(status.storage.active_shard_count, 1);
    assert_eq!(status.storage.missing_shard_count, 0);
    assert!(status.storage.repository_shards_dir.is_some());
    assert!(
        status
            .storage
            .runtime_state_paths
            .iter()
            .any(|path| path.contains("repositories"))
    );

    let missing_shard_path = service
        .runtime
        .paths
        .repository_shard_database_file("repo-missing");
    assert!(!missing_shard_path.exists());
    let control_store = SqliteGraphStore::open(service.runtime.paths.database_file())
        .expect("control store should open");
    control_store
        .upsert_code_repository(
            CodeRepositoryRegistration::new(
                "repo-missing",
                "missing",
                "/tmp/repo-missing",
                Vec::new(),
                Vec::new(),
            )
            .expect("missing repository fixture should validate"),
        )
        .await
        .expect("missing repository control metadata should persist");
    drop(control_store);
    let control = rusqlite::Connection::open(service.runtime.paths.database_file())
        .expect("control database should open");
    control
        .execute(
            "INSERT INTO storage_repository_shards (
                 repository_id, db_path, state, created_at_ms, updated_at_ms
             ) VALUES ('repo-missing', 'repositories/missing.sqlite3', 'active', 1, 1)",
            [],
        )
        .expect("missing shard catalog fixture should persist");
    drop(control);
    let degraded = service
        .service_status(RequestContext::with_ids(
            InterfaceKind::Cli,
            "req-storage-missing",
            "trace-storage",
        ))
        .await
        .expect("service status should remain available");

    assert_eq!(degraded.storage.missing_shard_count, 1);
    assert!(degraded.storage.degraded_reason.is_some());

    let health = service
        .health(RequestContext::with_ids(
            InterfaceKind::Cli,
            "req-health-missing-shard",
            "trace-health-missing-shard",
        ))
        .await
        .expect("health should degrade instead of failing");

    assert!(!health.healthy);
    assert!(health.degraded_reason.is_some());
    if health.storage.missing_shard_count == 0 {
        assert!(health.metadata.stale);
        assert!(
            health.degraded_reason.as_deref().is_some_and(
                |reason| reason.contains("storage_busy") || reason.starts_with("storage_cold:")
            ),
            "the bounded health fallback must identify cold shards or a concurrent timeout"
        );
    } else {
        assert_eq!(health.storage.missing_shard_count, 1);
    }
}

#[tokio::test]
async fn service_status_recovers_expired_code_index_leases_before_diagnostics() {
    let store = Arc::new(SqliteGraphStore::open_in_memory().expect("store should open"));
    store
        .upsert_code_repository(
            CodeRepositoryRegistration::new("repo", "fixture", "/tmp/repo", Vec::new(), Vec::new())
                .expect("registration should validate"),
        )
        .await
        .expect("repository should persist");
    let expired = store
        .queue_code_index_task(code_index_seed("fp-expired", "scope-expired", 10))
        .await
        .expect("expired task should queue");
    let running = store
        .claim_code_index_task(CodeIndexTaskClaimRequest {
            task_id: Some(expired.task_id),
            lease_owner: "worker-expired".to_owned(),
            lease_duration_ms: 60_000,
            max_attempts: 3,
            now_ms: current_time_millis(),
        })
        .await
        .expect("claim should load")
        .expect("task should claim");
    store
        .expire_code_index_task_lease_for_test(running.task_id.clone())
        .await
        .expect("task lease fixture should expire");
    let service = RelayKnowledgeService::with_store(
        runtime().await,
        store.clone() as Arc<dyn KnowledgeStore>,
    );

    let status = service
        .service_status(RequestContext::with_ids(
            InterfaceKind::Cli,
            "req-expired-code-index-workers",
            "trace-expired-code-index-workers",
        ))
        .await
        .expect("service status should load");

    assert_eq!(status.code_index_workers.running_task_count, 0);
    assert_eq!(status.code_index_workers.running_lease_count, 0);
    assert_eq!(status.code_index_workers.retrying_task_count, 1);
    assert_eq!(status.code_index_workers.queue_depth, 1);
    assert_eq!(
        status.code_index_workers.last_error.as_deref(),
        Some("code index task lease expired")
    );
}

#[tokio::test]
async fn read_only_service_status_does_not_recover_expired_code_index_leases() {
    let store = Arc::new(SqliteGraphStore::open_in_memory().expect("store should open"));
    store
        .upsert_code_repository(
            CodeRepositoryRegistration::new("repo", "fixture", "/tmp/repo", Vec::new(), Vec::new())
                .expect("registration should validate"),
        )
        .await
        .expect("repository should persist");
    let expired = store
        .queue_code_index_task(code_index_seed("fp-readonly", "scope-readonly", 10))
        .await
        .expect("expired task should queue");
    let running = store
        .claim_code_index_task(CodeIndexTaskClaimRequest {
            task_id: Some(expired.task_id),
            lease_owner: "worker-expired-readonly".to_owned(),
            lease_duration_ms: 60_000,
            max_attempts: 3,
            now_ms: current_time_millis(),
        })
        .await
        .expect("claim should load")
        .expect("task should claim");
    store
        .expire_code_index_task_lease_for_test(running.task_id.clone())
        .await
        .expect("task lease fixture should expire");
    let service = RelayKnowledgeService::with_store(
        runtime().await,
        store.clone() as Arc<dyn KnowledgeStore>,
    );

    let status = service
        .read_only_service_status(RequestContext::with_ids(
            InterfaceKind::Cli,
            "req-readonly-code-index-workers",
            "trace-readonly-code-index-workers",
        ))
        .await
        .expect("read-only service status should load");

    assert_eq!(status.code_index_workers.running_task_count, 1);
    assert_eq!(status.code_index_workers.running_lease_count, 1);
    assert_eq!(status.code_index_workers.retrying_task_count, 0);
    assert_eq!(status.code_index_workers.queue_depth, 0);
}

#[tokio::test]
async fn service_status_recovers_orphaned_code_index_leases_before_diagnostics() {
    let store = Arc::new(SqliteGraphStore::open_in_memory().expect("store should open"));
    store
        .upsert_code_repository(
            CodeRepositoryRegistration::new("repo", "fixture", "/tmp/repo", Vec::new(), Vec::new())
                .expect("registration should validate"),
        )
        .await
        .expect("repository should persist");
    let orphaned = store
        .queue_code_index_task(code_index_seed("fp-orphaned", "scope-orphaned", 10))
        .await
        .expect("orphaned task should queue");
    store
        .claim_code_index_task(CodeIndexTaskClaimRequest {
            task_id: Some(orphaned.task_id),
            lease_owner: format!("code-index-worker-{}", u32::MAX),
            lease_duration_ms: 600_000,
            max_attempts: 3,
            now_ms: current_time_millis(),
        })
        .await
        .expect("claim should load")
        .expect("task should claim");
    let service = RelayKnowledgeService::with_store(
        runtime().await,
        store.clone() as Arc<dyn KnowledgeStore>,
    );

    let status = service
        .service_status(RequestContext::with_ids(
            InterfaceKind::Cli,
            "req-orphaned-code-index-workers",
            "trace-orphaned-code-index-workers",
        ))
        .await
        .expect("service status should load");

    assert_eq!(status.code_index_workers.running_task_count, 0);
    assert_eq!(status.code_index_workers.running_lease_count, 0);
    assert_eq!(status.code_index_workers.retrying_task_count, 1);
    assert_eq!(status.code_index_workers.queue_depth, 1);
    assert_eq!(
        status.code_index_workers.last_error.as_deref(),
        Some("code index task lease owner process is not running")
    );
}

#[tokio::test]
async fn multimodal_ingest_queues_worker_and_accepts_manual_proposal() {
    let service = service_with_memory_store().await;
    let mut image = ingest_evidence("image-1", "image asset", Vec::new());
    image.extraction = Some(IngestEvidenceExtraction {
        modality: EvidenceModality::ImageAsset,
        source_uri: Some("file:///tmp/image.png".to_owned()),
        source_hash: None,
        media_hash: Some("sha256:image".to_owned()),
        extractor: Some("fixture".to_owned()),
        extractor_version: Some("1".to_owned()),
        observed_at: Some("2026-05-13T00:00:00Z".to_owned()),
        parent_evidence_id: None,
        layout_region: None,
        embedding_model: None,
        embedding_dimension: None,
        diagnostic: None,
    });
    service
        .ingest(
            ingest_request(vec![image]),
            RequestContext::with_ids(InterfaceKind::Cli, "req-ingest", "trace-ingest"),
        )
        .await
        .expect("image ingest should queue workers");

    let status = service
        .worker_status(
            WorkerStatusRequest {
                kind: Some(WorkerKind::Ocr),
            },
            RequestContext::with_ids(InterfaceKind::Cli, "req-worker-status", "trace"),
        )
        .await
        .expect("worker status should load");

    assert_eq!(status.workers[0].queue_depth, 1);

    let run = service
        .run_worker_once(
            WorkerRunRequest {
                kind: Some(WorkerKind::Ocr),
            },
            RequestContext::with_ids(InterfaceKind::Cli, "req-worker", "trace"),
        )
        .await
        .expect("worker should create a proposal");

    assert_eq!(run.proposals.len(), 1);
    assert_eq!(run.proposals[0].state, ProposalState::Proposed);

    let accepted = service
        .accept_proposal(
            run.proposals[0].proposal_id.clone(),
            ProposalDecisionApiRequest {
                actor: "tester".to_owned(),
                reason: Some("looks correct".to_owned()),
            },
            RequestContext::with_ids(InterfaceKind::Cli, "req-accept", "trace"),
        )
        .await
        .expect("proposal should commit through graph mutation");

    assert_eq!(accepted.proposal.state, ProposalState::Accepted);
    assert_eq!(accepted.receipt.expect("receipt").evidence_count, 1);
}

#[tokio::test]
async fn service_plan_and_operator_state_are_shared_api_surfaces() {
    let service = service_with_memory_store().await;

    let plan = service
        .service_plan(
            ServicePlanRequest {
                action: ServiceManagerAction::Install,
                dry_run: true,
                execute: false,
                target_version: None,
                install_dir: None,
            },
            RequestContext::with_ids(InterfaceKind::Cli, "req-plan", "trace"),
        )
        .await
        .expect("plan should render");

    assert!(plan.plan.definition.contains("relay-knowledge"));
    assert!(!plan.plan.install_command.is_empty());

    let paused = service
        .set_service_operator_state(
            ServiceOperatorState::Paused,
            RequestContext::with_ids(InterfaceKind::Cli, "req-pause", "trace"),
        )
        .await
        .expect("operator should pause");

    assert_eq!(paused.operator.state, ServiceOperatorState::Paused);

    let proposals = service
        .list_proposals(
            ProposalListApiRequest {
                state: Some(ProposalState::Proposed),
                limit: 10,
            },
            RequestContext::with_ids(InterfaceKind::Cli, "req-proposals", "trace"),
        )
        .await
        .expect("proposal list should load");

    assert!(proposals.proposals.is_empty());
}

#[tokio::test]
async fn extractor_worker_structured_facts_remain_proposed_with_provenance() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("worker listener should bind");
    let endpoint = format!("http://{}/extract", listener.local_addr().expect("addr"));
    let worker = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("worker request");
        let mut buffer = vec![0; 4096];
        let count = tokio::io::AsyncReadExt::read(&mut stream, &mut buffer)
            .await
            .expect("request should read");
        let request = String::from_utf8_lossy(&buffer[..count]);

        assert!(request.contains("\"contract_version\":2"));
        assert!(request.contains("\"structured_facts_default_status\":\"proposed\""));
        assert!(request.contains("\"request_timeout_ms\""));

        let body = serde_json::json!({
            "title": "LLM SPO extraction proposal",
            "summary": "Model extracted one relation candidate",
            "confidence_basis_points": 8600,
            "provenance": {
                "producer": "llm_spo_extraction",
                "provider": "fixture-provider",
                "model": "fixture-model",
                "prompt_id": "relay.extract.spo",
                "prompt_version": "1",
                "schema_version": "worker-proposal.v2",
                "input_source_hash": "sha256:fixture",
                "input_fact_ids": ["ev-extract"],
                "stale_when": ["source hash changes"],
                "budget_notes": ["candidate_limit=1"]
            },
            "ingest_request": {
                "source_scope": "docs",
                "relations": [{
                    "id": "rel-extracted",
                    "source_entity_label": "relay-knowledge",
                    "relation_type": "uses",
                    "target_entity_label": "proposal review",
                    "evidence_ids": ["ev-extract"],
                    "status": "accepted"
                }]
            }
        })
        .to_string();
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        );
        tokio::io::AsyncWriteExt::write_all(&mut stream, response.as_bytes())
            .await
            .expect("response should write");
    });
    let service = service_with_worker_endpoint(&endpoint).await;
    service
        .ingest(
            ingest_request(vec![ingest_evidence(
                "ev-extract",
                "relay-knowledge uses proposal review",
                vec!["relay-knowledge".to_owned(), "proposal review".to_owned()],
            )]),
            RequestContext::with_ids(InterfaceKind::Cli, "req-ingest", "trace-ingest"),
        )
        .await
        .expect("ingest should queue extractor worker");

    let run = service
        .run_worker_once(
            WorkerRunRequest {
                kind: Some(WorkerKind::Extractor),
            },
            RequestContext::with_ids(InterfaceKind::Cli, "req-worker", "trace-worker"),
        )
        .await
        .expect("extractor worker should create a proposal");

    let proposal = run.proposals.first().expect("proposal should be returned");
    let payload = serde_json::from_str::<IngestRequest>(&proposal.payload_json)
        .expect("proposal payload should remain an ingest request");

    assert_eq!(proposal.provenance.producer, "llm_spo_extraction");
    assert_eq!(
        proposal.provenance.prompt_id.as_deref(),
        Some("relay.extract.spo")
    );
    assert_eq!(proposal.kind.as_str(), "relation");
    assert_eq!(
        payload.relations[0].status,
        Some(crate::domain::FactStatus::Proposed)
    );
    worker.await.expect("worker server should finish");
}

async fn service_with_memory_store() -> RelayKnowledgeService {
    let store = Arc::new(SqliteGraphStore::open_in_memory().expect("store should open"));
    RelayKnowledgeService::with_store(runtime().await, store as Arc<dyn KnowledgeStore>)
}

async fn runtime() -> RuntimeConfiguration {
    let environment = EnvironmentConfig::from_pairs(
        PlatformKind::Unix,
        [
            ("HOME", "/home/alice"),
            ("TMPDIR", "/tmp"),
            ("RELAY_KNOWLEDGE_HOME", "/srv/relay"),
        ],
    )
    .expect("environment should parse");
    RuntimeConfiguration::from_environment(&environment)
        .await
        .expect("runtime should compose")
}

async fn service_with_worker_endpoint(endpoint: &str) -> RelayKnowledgeService {
    let store = Arc::new(SqliteGraphStore::open_in_memory().expect("store should open"));
    let environment = EnvironmentConfig::from_pairs(
        PlatformKind::Unix,
        [
            ("HOME", "/home/alice"),
            ("TMPDIR", "/tmp"),
            ("RELAY_KNOWLEDGE_HOME", "/srv/relay"),
            ("RELAY_KNOWLEDGE_WORKER_EXTRACTOR_ENDPOINT", endpoint),
        ],
    )
    .expect("environment should parse");
    let runtime = RuntimeConfiguration::from_environment(&environment)
        .await
        .expect("runtime should compose");

    RelayKnowledgeService::with_store(runtime, store as Arc<dyn KnowledgeStore>)
}

fn current_time_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| {
            u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
        })
}

fn unique_temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should be after epoch")
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "relay-knowledge-{name}-{}-{nanos}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&path);
    path
}

fn ingest_request(evidence: Vec<IngestEvidence>) -> IngestRequest {
    IngestRequest {
        source_scope: "docs".to_owned(),
        evidence,
        relations: Vec::new(),
        claims: Vec::new(),
        events: Vec::new(),
    }
}

fn code_index_seed(fingerprint: &str, source_scope: &str, now_ms: u64) -> CodeIndexTaskSeed {
    CodeIndexTaskSeed {
        repository_id: "repo".to_owned(),
        alias: "fixture".to_owned(),
        ref_selector: "HEAD".to_owned(),
        resolved_commit_sha: format!("commit-{source_scope}"),
        tree_hash: format!("tree-{source_scope}"),
        source_scope: source_scope.to_owned(),
        path_filters: Vec::new(),
        language_filters: Vec::new(),
        mode: CodeIndexMode::Full,
        input_fingerprint: fingerprint.to_owned(),
        resource_budget: CodeIndexResourceBudget::default(),
        payload_json: "{}".to_owned(),
        now_ms,
    }
}

fn ingest_evidence(
    id: impl Into<String>,
    content: impl Into<String>,
    entity_labels: Vec<String>,
) -> IngestEvidence {
    IngestEvidence {
        id: Some(id.into()),
        source_path: None,
        span: None,
        confidence: None,
        status: None,
        content: content.into(),
        entity_labels,
        extraction: None,
    }
}
