//! Pure domain model types.

mod business;
mod code;
mod core;
mod graph;
mod knowledge;
mod operations;

pub use operations::feedback;

pub use knowledge::{map_batch, research};

pub use business::{
    BUSINESS_GLOSSARY_MAX_BYTES, BUSINESS_GLOSSARY_MAX_DOMAINS, BUSINESS_GLOSSARY_MAX_TERMS,
    BUSINESS_GLOSSARY_SCHEMA_VERSION, BUSINESS_TERM_MAX_ALIASES, BUSINESS_TERM_MAX_MAPPINGS,
    BusinessAlias, BusinessAliasKind, BusinessDefinitionFact, BusinessDomain,
    BusinessDomainDefinition, BusinessEvidence, BusinessGlossary, BusinessKnowledgeConflict,
    BusinessKnowledgeMatchType, BusinessKnowledgeProjection, BusinessKnowledgeProjectionInput,
    BusinessKnowledgeQueryKind, BusinessKnowledgeQueryMode, BusinessKnowledgeQueryRequest,
    BusinessKnowledgeResult, BusinessKnowledgeResultStatus, BusinessKnowledgeSource,
    BusinessKnowledgeState, BusinessKnowledgeStatus, BusinessKnowledgeSummary,
    BusinessMappingRelation, BusinessSemantics, BusinessTechnicalMapping,
    BusinessTechnicalMappingDefinition, BusinessTerm, BusinessTermDefinition, BusinessTermStatus,
    OntologyEntityKind, OntologyIdentity, TechnicalTargetKind,
};
pub(crate) use code::call_targets as code_call_targets;
pub(crate) use code::rust_modules as code_rust_modules;
pub use code::{
    CODE_CONFIG_SOURCE_FORMATS, CODEGRAPH_CONTEXT_DEFAULT_LIMIT,
    CODEGRAPH_CONTEXT_DEFAULT_MAX_BYTES, CODEGRAPH_CONTEXT_MAX_BYTES, CODEGRAPH_CONTEXT_MAX_LIMIT,
    CODEGRAPH_CONTEXT_MIN_BYTES, CodeCallRecord, CodeChunkRecord, CodeConfigFilter,
    CodeConfigMetadata, CodeConfigStringPart, CodeContentIntegrity, CodeContentIntegrityState,
    CodeDependencyRecord, CodeDiagnosticsCursor, CodeDiagnosticsPage, CodeDiagnosticsPageRequest,
    CodeDiagnosticsRequest, CodeExtractionMetadata, CodeFeatureFlagGraph, CodeFeatureFlagRecord,
    CodeFeatureFlagRequest, CodeFeatureFlagUsage, CodeFileDiagnostic, CodeFileFields,
    CodeFileFingerprint, CodeFileRecord, CodeFrameworkEdgeRecord, CodeFrameworkNodeRecord,
    CodeGraphBatch, CodeGraphCodeExcerpt, CodeGraphCommitReceipt, CodeGraphContextBudget,
    CodeGraphContextPack, CodeGraphContextProvenance, CodeGraphContextRequest, CodeGraphImpactHint,
    CodeImpactPathGroups, CodeImpactRequest, CodeImportRecord, CodeIncrementalSummaryReceipt,
    CodeIndexBatch, CodeIndexCheckpoint, CodeIndexMode, CodeIndexPhaseTimings,
    CodeIndexProgressSummary, CodeIndexPublicationFence, CodeIndexRequest, CodeIndexResourceBudget,
    CodeIndexSession, CodeIndexSnapshot, CodeIndexSummary, CodeIndexTaskQueueStatus,
    CodeIndexTaskRecord, CodeIndexTaskState, CodeMonorepoWorkspace, CodeMonorepoWorkspaceFormat,
    CodeParseStatus, CodeParseStatusCounts, CodePathIoAction, CodePathIoDiagnostic,
    CodePathIoErrorKind, CodePathIoOperation, CodePathKind, CodePathTombstone, CodeQueryKind,
    CodeRange, CodeReferenceFields, CodeReferenceKind, CodeReferenceRecord,
    CodeRepositoryCrossEdge, CodeRepositoryDegradedFile, CodeRepositoryExcludedPath,
    CodeRepositoryLanguagePreview, CodeRepositoryLargestFile, CodeRepositoryLatencySample,
    CodeRepositoryRegistration, CodeRepositoryRemovalSummary, CodeRepositoryReport,
    CodeRepositoryRetentionJobStatus, CodeRepositoryScopePreview, CodeRepositorySelector,
    CodeRepositorySet, CodeRepositorySetAddMemberRequest, CodeRepositorySetCreateRequest,
    CodeRepositorySetMember, CodeRepositorySetMemberStatus, CodeRepositorySetOverlayStatus,
    CodeRepositorySetQueryHit, CodeRepositorySetQueryRequest, CodeRepositorySetRefreshSummary,
    CodeRepositorySetRefreshTaskRecord, CodeRepositorySetRefreshTaskState,
    CodeRepositorySetRemoveMemberRequest, CodeRepositorySetStatus, CodeRepositoryStatus,
    CodeRepositoryStatusRequest, CodeRepositoryTotals, CodeResolutionState, CodeRetrievalHit,
    CodeRetrievalLayer, CodeRetrievalRequest, CodeRouteRecord, CodeScopeRetentionSummary,
    CodeScopeRetirementJobStatus, CodeSnapshotIssue, CodeSnapshotReadiness,
    CodeSymbolGenerationCounts, CodeSymbolKind, CodeSymbolRecord, CodeTypeOwner,
    CodeWorkspaceDetectionConfig, CodeWorkspaceMember, CodeWorkspacePackageMapping,
    CodebaseViewBudget, CodebaseViewCall, CodebaseViewDeclaredBusinessDomain,
    CodebaseViewDependency, CodebaseViewEdge, CodebaseViewEvidence, CodebaseViewFile,
    CodebaseViewKind, CodebaseViewNode, CodebaseViewRequest, CodebaseViewSection,
    CodebaseViewSnapshot, CodebaseViewSymbol, FrameworkEdgeKind, FrameworkGraph,
    FrameworkGraphRequest, FrameworkKind, FrameworkNodeKind, IndexedRepositoryDocument,
    IndexedRepositoryGraphInput, REPOSITORY_GRAPH_DEFAULT_EDGE_LIMIT,
    REPOSITORY_GRAPH_DEFAULT_NODE_LIMIT, REPOSITORY_GRAPH_MAX_DEPTH,
    REPOSITORY_GRAPH_MAX_EDGE_LIMIT, REPOSITORY_GRAPH_MAX_NODE_LIMIT, RepositoryCodeChunkRecord,
    RepositoryCodeFileRecord, RepositoryCodeRange, RepositoryCodeReferenceRecord,
    RepositoryCodeSymbolRecord, RepositoryGraphEdge, RepositoryGraphNeighborhood,
    RepositoryGraphNeighborhoodRequest, RepositoryGraphNode, RouteHandlerRole, StalenessHint,
    SymbolRole, clean_git_commit_from_snapshot_identity, code_snapshot_scope_id,
    code_snapshot_scope_id_with_workspace_detection, code_snapshot_scope_is_fact_versioned,
    code_snapshot_scope_matches_identity, code_snapshot_scope_workspace_semantic,
    project_okf_neighborhood,
};
pub(crate) use code::{
    CODE_QUERY_INDEX_PLAN_UNIT_COUNT, CodeIncrementalClonePhase, CodeIndexResumeStage,
    CodeQueryIndexRepair, CodeQueryIndexRepairResumePhase, CodeReferenceResolution,
    CodeReferenceResolutionQueryIndexRepair, CodeReferenceResolutionStage,
    CodeReferenceSearchQueryIndexRepair, CodeReferenceSearchRebuild,
    CodeReferenceSearchRebuildStage, CodeSoftwareProjectionPhase, SOFTWARE_PROJECTION_CHECKPOINT,
    code_incremental_clone, code_incremental_clone_state, code_query_index_repair,
    code_query_index_repair_state, code_query_index_subphase, code_query_index_subphase_state,
    code_reference_resolution, code_reference_resolution_cursor_digest,
    code_reference_resolution_query_index_repair,
    code_reference_resolution_query_index_repair_state, code_reference_resolution_state,
    code_reference_search_query_index_repair, code_reference_search_query_index_repair_state,
    code_reference_search_rebuild, code_reference_search_rebuild_state,
    code_software_projection_phase,
};
pub(crate) use code::{
    MAX_OKF_PROJECTION_BYTES, index_okf_document, local_markdown_target, parse_markdown_inline,
};
pub(crate) use code::{MAX_REQUIRED_PATHS, normalize_path_filter, path_matches_filter};
pub(crate) use code::{
    code_language_filter_atoms, code_language_filter_groups, code_language_scope_covers,
    code_scope_language_filters, validate_code_language_filters,
};
pub use core::{
    DomainError, GraphVersion, IndexCursor, IndexKind, IndexLag, IndexModality,
    IndexRefreshDiagnostics, IndexStalenessReason, IndexState, IndexStatus, KnowledgeEntity,
    OntologyClassDefinition, OntologyClassIdentity, OntologyDomainConstraint,
    OntologyObjectPropertyDefinition, OntologyRangeConstraint, OntologyRelationShape,
    OntologySchema, SourceScope,
};
pub use graph::{
    ClaimRecord, CodeGraphArtifact, CodeGraphArtifactKind, CommitReceipt, ConfidenceScore,
    ContextEntity, ContextGraphFact, ContextGraphFactKind, ContextGraphPath, ContextGraphPathEdge,
    ContextPackItem, EventRecord, EvidenceExtractionMetadata, EvidenceModality, EvidenceRecord,
    EvidenceSpan, ExtractionDiagnostic, ExtractionStatus, FactStatus, FreshnessPolicy,
    FusionDiagnostics, GraphMutationBatch, GraphRelationRecord, GraphVersionRange, LayoutRegion,
    RECIPROCAL_RANK_FUSION_K, RankingSignal, RerankDiagnostics, RerankMode, RerankModeError,
    RerankSignal, RetrievalBackendState, RetrievalBackendStatus, RetrievalBudgetUsed, RetrievalHit,
    RetrievalMode, RetrievedContextPack, RetrieverSource, StoredEvidenceDocument,
    TraversalProvenanceTrace, TraversalRankingContribution, TraversalTraceEdge,
    TraversalTraceEvidence, TraversalTraceNode, TraversalTraceNodeKind, TraversalTraceRedaction,
};
pub(crate) use knowledge::validate_directory_collection;
pub(crate) use knowledge::{
    BUSINESS_GLOSSARY_FILE_NAME, BUSINESS_GLOSSARY_RELATIVE_PATH, BUSINESS_KNOWLEDGE_SOURCE_ID,
    LEGACY_BUSINESS_GLOSSARY_RELATIVE_PATH,
};
pub use knowledge::{
    DirectoryLoadHint, DirectoryRelation, DirectoryRelationKind, DirectoryUpdateRule,
    FileContentChunk, FileContentEntry, FileContentReadModelCursor, FileContentSearchHit,
    FileContentSearchRequest, FileIndexDiagnostics, FileIndexEntry, FileIndexRoot,
    FileIndexRootStatus, FileIndexRootUpdate, FileIndexScanSummary, FileKnowledgeFactCandidate,
    FileSearchHit, FileSearchRequest, KnowledgeMap, KnowledgeMapChange, KnowledgeMapHistoryEntry,
    KnowledgeMapRoute, KnowledgeMapSource, KnowledgeMapSourceKind, KnowledgeMapTopic,
    RepositoryMapDirectory, RepositoryMapDirectoryChange, RepositoryMapType,
};
pub use operations::{
    AuditEventRecord, AuditStatus, GraphInspection, HealthStorageSnapshot, ProposalConflictRecord,
    ProposalConflictSeverity, ProposalKind, ProposalProvenance, ProposalRecord, ProposalState,
    SOFTWARE_ONTOLOGY_NAMESPACE, SOFTWARE_ONTOLOGY_SCHEMA, SOFTWARE_ONTOLOGY_VERSION,
    SOFTWARE_PROJECTION_SCHEMA_VERSION, ServiceDefinitionPlan, ServiceLifecycleExecutionReport,
    ServiceLifecycleStep, ServiceLifecycleStepResult, ServiceManagerAction, ServiceOperatorState,
    ServiceOperatorStatus, ServicePackageManifestCheck, ServicePermissionRequirement,
    SoftwareAssertionMode, SoftwareAuthorityPolicy, SoftwareBuildTarget, SoftwareBuildTargetInput,
    SoftwareComponent, SoftwareComponentInput, SoftwareDependencyUsage,
    SoftwareDependencyUsageInput, SoftwareDesignElement, SoftwareDesignElementInput,
    SoftwareEntity, SoftwareEntityInput, SoftwareEntityKind, SoftwareEvidenceRef,
    SoftwareExportProfile, SoftwareFactState, SoftwareFile, SoftwareFileInput, SoftwareGlobalKind,
    SoftwareGlobalProjection, SoftwareGlobalRequest, SoftwareGlobalStatus, SoftwareIacResource,
    SoftwareIacResourceInput, SoftwarePredicate, SoftwareProjectionFreshness, SoftwareRelationship,
    SoftwareRelationshipInput, SoftwareSdkUsage, SoftwareSdkUsageInput, SoftwareShapeDiagnostic,
    SoftwareShapeReport, SoftwareShapeSeverity, SoftwareSourceCoverage, SoftwareSourceKind,
    SoftwareStatement, SoftwareStatementInput, SoftwareStatementResolution, SoftwareTopic,
    SoftwareTopicInput, SqliteStorageDiagnostics, StorageHealth, WorkerBackendState, WorkerKind,
    WorkerStatus, WorkerTaskRecord, WorkerTaskState, normalize_actor,
    reconcile_software_statements, software_authority_policy, validate_software_shapes,
};

pub(crate) use code::{deserialize_code_language_filters, normalize_code_filter_list};
