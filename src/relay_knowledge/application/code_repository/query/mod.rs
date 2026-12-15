//! Coordinates repository retrieval and feature-flag query workflows.

#[cfg(test)]
#[path = "scope_tests.rs"]
mod scope_tests;

use crate::{
    api::{
        ApiError, ApiMetadata, CodeRepositoryFeatureFlagsResponse,
        CodeRepositoryFrameworkGraphResponse, CodeRepositoryQueryResponse,
        CodeRepositoryScopeMetadata, RequestContext,
    },
    domain::{
        CodeFeatureFlagRequest, CodeRepositoryStatus, CodeRetrievalRequest, FrameworkGraph,
        FrameworkGraphRequest, FreshnessPolicy,
    },
};

use crate::{application::service::RelayKnowledgeService, storage::KnowledgeStore};
use std::sync::Arc;

use super::{
    errors::storage_api_error,
    freshness::{
        CodeFeatureFlagFreshnessContext, CodeQueryFreshnessContext, FrameworkGraphFreshnessContext,
        code_feature_flag_freshness_diagnostics, code_query_freshness_diagnostics,
        framework_graph_freshness_diagnostics,
    },
    repository::{
        annotate_query_result_staleness, ensure_worktree_overlay_matches_current_worktree,
        required_code_repository,
    },
    scope::{
        active_index_matches_request, feature_flag_request_at_indexed_ref,
        framework_graph_request_at_indexed_ref, indexed_source_scope,
        latest_compatible_code_scope_status, missing_indexed_source_scope_error,
        resolved_code_scope_status, retrieval_request_at_indexed_ref,
    },
    source_fallback::apply_code_grep_fallback,
};

impl RelayKnowledgeService {
    /// Queries indexed symbols, references, imports, calls, and code chunks.
    pub async fn query_code_repository(
        &self,
        request: CodeRetrievalRequest,
        context: RequestContext,
    ) -> Result<CodeRepositoryQueryResponse, ApiError> {
        let store = self.store().await.map_err(storage_api_error)?;
        let status =
            required_code_repository(store.as_ref(), &request.repository.repository).await?;
        if request.freshness_policy == FreshnessPolicy::GraphOnly {
            let graph_version = store
                .current_graph_version()
                .await
                .map_err(storage_api_error)?;
            let degraded_reason = "graph_only freshness policy selected".to_owned();
            return Ok(CodeRepositoryQueryResponse {
                metadata: ApiMetadata::graph_only(&context, graph_version),
                scope: crate::api::CodeRepositoryScopeMetadata::from_status(
                    &status,
                    &request.repository,
                    request.repository.ref_selector.clone(),
                ),
                freshness: crate::api::CodeRepositoryFreshnessDiagnostics::graph_only(
                    graph_version.get(),
                    request.freshness_policy,
                    indexed_source_scope(&status),
                    request.repository.ref_selector.clone(),
                    degraded_reason.clone(),
                ),
                request,
                results: Vec::new(),
                degraded_reason: Some(degraded_reason),
            });
        }
        let requested_ref = request.repository.ref_selector.clone();
        let request = retrieval_request_at_indexed_ref(request, &status).await?;
        if requested_ref == "worktree" {
            ensure_worktree_overlay_matches_current_worktree(&store, &status, &request.repository)
                .await?;
        }
        Self::search_indexed_code(store, status, request, context, requested_ref, None).await
    }

    /// Reuse the identity already resolved by the primary query. The storage scope,
    /// freshness policy and any fallback still have to be checked on each read.
    pub(super) async fn query_pinned_code(
        &self,
        request: CodeRetrievalRequest,
        context: RequestContext,
        pin: &CodeRepositoryScopeMetadata,
    ) -> Result<CodeRepositoryQueryResponse, ApiError> {
        if request.freshness_policy == FreshnessPolicy::GraphOnly {
            return self.query_code_repository(request, context).await;
        }
        let store = self.store().await.map_err(storage_api_error)?;
        let status =
            required_code_repository(store.as_ref(), &request.repository.repository).await?;
        if pin.scope_id.is_empty()
            || pin.resolved_commit_sha.is_empty()
            || pin.repository_id != status.repository_id
            || pin.resolved_commit_sha != request.repository.ref_selector
        {
            return Err(ApiError::invalid_argument(
                "context query does not match its pinned repository snapshot",
            ));
        }
        Self::search_indexed_code(
            store,
            status,
            request,
            context,
            pin.resolved_commit_sha.clone(),
            Some(pin),
        )
        .await
    }

    async fn search_indexed_code(
        store: Arc<dyn KnowledgeStore>,
        status: CodeRepositoryStatus,
        mut request: CodeRetrievalRequest,
        context: RequestContext,
        requested_ref: String,
        pin: Option<&CodeRepositoryScopeMetadata>,
    ) -> Result<CodeRepositoryQueryResponse, ApiError> {
        let requested_resolved_ref = request.repository.ref_selector.clone();
        let freshness_target = request.repository.clone();
        let mut served_stale_scope = false;
        let mut stale_reason = None;
        let scoped_status = match resolved_code_scope_status(&store, &status, &request.repository)
            .await
        {
            Ok(scoped_status) => scoped_status,
            Err(error)
                if pin.is_none() && request.freshness_policy == FreshnessPolicy::AllowStale =>
            {
                if !active_index_matches_request(&store, &status, &request.repository).await? {
                    return Err(error);
                }
                let Some(stale_status) =
                    latest_compatible_code_scope_status(&store, &request.repository).await?
                else {
                    return Err(error);
                };
                let Some(last_indexed_commit) = stale_status.last_indexed_commit.clone() else {
                    return Err(error);
                };
                request.repository.ref_selector = last_indexed_commit;
                served_stale_scope = true;
                stale_reason = Some(
                    "requested ref is not indexed yet; served last completed code index".to_owned(),
                );
                stale_status
            }
            Err(error) => return Err(error),
        };
        if let Some(pin) = pin
            && (scoped_status.last_indexed_scope_id.as_deref() != Some(&pin.scope_id)
                || scoped_status.last_indexed_commit.as_deref() != Some(&pin.resolved_commit_sha)
                || scoped_status.tree_hash.as_deref() != Some(&pin.tree_hash))
        {
            return Err(ApiError::invalid_argument(
                "pinned context scope changed during expansion",
            ));
        }
        if request.freshness_policy == FreshnessPolicy::WaitUntilFresh && scoped_status.stale {
            return Err(ApiError::invalid_argument(format!(
                "code repository '{}' scope '{}' is stale; run repo index or repo update before querying with wait_until_fresh",
                scoped_status.alias,
                scoped_status
                    .last_indexed_scope_id
                    .as_deref()
                    .unwrap_or("unscoped")
            )));
        }
        let graph_version = store
            .current_graph_version()
            .await
            .map_err(storage_api_error)?;
        let source_scope = indexed_source_scope(&scoped_status)
            .ok_or_else(|| missing_indexed_source_scope_error(&scoped_status))?;
        let mut results = store
            .search_code_scope(source_scope, request.clone())
            .await
            .map_err(storage_api_error)?;
        let storage_query_degraded = results.iter().any(|hit| hit.query_degraded);
        let storage_query_degraded_reason = results
            .iter()
            .filter(|hit| hit.query_degraded)
            .find_map(|hit| hit.degraded_reason.clone());
        let fallback_degraded_reason =
            apply_code_grep_fallback(&store, &status, &scoped_status, &request, &mut results)
                .await?;
        let query_degraded = storage_query_degraded || fallback_degraded_reason.is_some();
        let degraded_reason = storage_query_degraded_reason
            .or(fallback_degraded_reason)
            .or_else(|| results.iter().find_map(|hit| hit.degraded_reason.clone()))
            .or_else(|| scoped_status.degraded_reason.clone())
            .or_else(|| stale_reason.clone());
        let mut scope = crate::api::CodeRepositoryScopeMetadata::from_status(
            &scoped_status,
            &request.repository,
            requested_ref.clone(),
        );
        if served_stale_scope {
            scope.stale = true;
        }
        let mut metadata = ApiMetadata::graph_only(&context, graph_version);
        if served_stale_scope {
            metadata.stale = true;
        }
        let freshness = code_query_freshness_diagnostics(
            &store,
            CodeQueryFreshnessContext {
                query_degraded,
                base_status: &status,
                scoped_status: &scoped_status,
                request: &request,
                requested_ref,
                requested_resolved_ref,
                freshness_target,
                stale_reason,
                degraded_reason: degraded_reason.clone(),
                results: &results,
                graph_version: graph_version.get(),
            },
        )
        .await?;
        annotate_query_result_staleness(&mut results, &freshness);

        Ok(CodeRepositoryQueryResponse {
            metadata,
            scope,
            freshness,
            request,
            results,
            degraded_reason,
        })
    }

    /// Lists configuration-driven feature flags and their code graph relationships.
    pub async fn query_code_repository_feature_flags(
        &self,
        request: CodeFeatureFlagRequest,
        context: RequestContext,
    ) -> Result<CodeRepositoryFeatureFlagsResponse, ApiError> {
        let store = self.store().await.map_err(storage_api_error)?;
        let status =
            required_code_repository(store.as_ref(), &request.repository.repository).await?;
        if request.freshness_policy == FreshnessPolicy::GraphOnly {
            let graph_version = store
                .current_graph_version()
                .await
                .map_err(storage_api_error)?;
            let degraded_reason = "graph_only freshness policy selected".to_owned();
            return Ok(CodeRepositoryFeatureFlagsResponse {
                metadata: ApiMetadata::graph_only(&context, graph_version),
                scope: crate::api::CodeRepositoryScopeMetadata::from_status(
                    &status,
                    &request.repository,
                    request.repository.ref_selector.clone(),
                ),
                freshness: crate::api::CodeRepositoryFreshnessDiagnostics::graph_only(
                    graph_version.get(),
                    request.freshness_policy,
                    indexed_source_scope(&status),
                    request.repository.ref_selector.clone(),
                    degraded_reason.clone(),
                ),
                request,
                flags: Vec::new(),
                degraded_reason: Some(degraded_reason),
            });
        }
        let requested_ref = request.repository.ref_selector.clone();
        let mut request = feature_flag_request_at_indexed_ref(request, &status).await?;
        if requested_ref == "worktree" {
            ensure_worktree_overlay_matches_current_worktree(&store, &status, &request.repository)
                .await?;
        }
        let requested_resolved_ref = request.repository.ref_selector.clone();
        let freshness_target = request.repository.clone();
        let mut served_stale_scope = false;
        let mut stale_reason = None;
        let scoped_status = match resolved_code_scope_status(&store, &status, &request.repository)
            .await
        {
            Ok(scoped_status) => scoped_status,
            Err(error) if request.freshness_policy == FreshnessPolicy::AllowStale => {
                if !active_index_matches_request(&store, &status, &request.repository).await? {
                    return Err(error);
                }
                let Some(stale_status) =
                    latest_compatible_code_scope_status(&store, &request.repository).await?
                else {
                    return Err(error);
                };
                let Some(last_indexed_commit) = stale_status.last_indexed_commit.clone() else {
                    return Err(error);
                };
                request.repository.ref_selector = last_indexed_commit;
                served_stale_scope = true;
                stale_reason = Some(
                    "requested ref is not indexed yet; served last completed code index".to_owned(),
                );
                stale_status
            }
            Err(error) => return Err(error),
        };
        if request.freshness_policy == FreshnessPolicy::WaitUntilFresh && scoped_status.stale {
            return Err(ApiError::invalid_argument(format!(
                "code repository '{}' scope '{}' is stale; run repo index or repo update before querying feature flags with wait_until_fresh",
                scoped_status.alias,
                scoped_status
                    .last_indexed_scope_id
                    .as_deref()
                    .unwrap_or("unscoped")
            )));
        }
        let graph_version = store
            .current_graph_version()
            .await
            .map_err(storage_api_error)?;
        let source_scope = indexed_source_scope(&scoped_status)
            .ok_or_else(|| missing_indexed_source_scope_error(&scoped_status))?;
        let mut flags = store
            .search_code_feature_flags_scope(source_scope, request.clone())
            .await
            .map_err(storage_api_error)?;
        if served_stale_scope
            || stale_reason.is_some()
            || scoped_status.stale
            || scoped_status.degraded_reason.is_some()
        {
            for flag in &mut flags {
                flag.analysis_complete = false;
                flag.conflicting_default_sources.clear();
                flag.consistency_diagnostics.clear();
                if request.filters.consistency {
                    flag.consistency_diagnostics
                        .push("incomplete_analysis: served scope is stale or degraded".into());
                }
            }
        }
        let mut scope = crate::api::CodeRepositoryScopeMetadata::from_status(
            &scoped_status,
            &request.repository,
            requested_ref.clone(),
        );
        if served_stale_scope {
            scope.stale = true;
        }
        let degraded_reason = scoped_status
            .degraded_reason
            .clone()
            .or_else(|| stale_reason.clone());
        let mut metadata = ApiMetadata::graph_only(&context, graph_version);
        if served_stale_scope {
            metadata.stale = true;
        }
        let freshness = code_feature_flag_freshness_diagnostics(
            &store,
            CodeFeatureFlagFreshnessContext {
                query_degraded: false,
                base_status: &status,
                scoped_status: &scoped_status,
                request: &request,
                requested_ref,
                requested_resolved_ref,
                freshness_target,
                stale_reason,
                degraded_reason: degraded_reason.clone(),
                flags: &flags,
                graph_version: graph_version.get(),
            },
        )
        .await?;

        Ok(CodeRepositoryFeatureFlagsResponse {
            metadata,
            scope,
            freshness,
            request,
            flags,
            degraded_reason,
        })
    }

    /// Reads the bounded Angular/Vue component and template graph for an indexed scope.
    pub async fn query_code_repository_framework_graph(
        &self,
        request: FrameworkGraphRequest,
        context: RequestContext,
    ) -> Result<CodeRepositoryFrameworkGraphResponse, ApiError> {
        let store = self.store().await.map_err(storage_api_error)?;
        let status =
            required_code_repository(store.as_ref(), &request.repository.repository).await?;
        if request.freshness_policy == FreshnessPolicy::GraphOnly {
            let graph_version = store
                .current_graph_version()
                .await
                .map_err(storage_api_error)?;
            let degraded_reason = "graph_only freshness policy selected".to_owned();
            return Ok(CodeRepositoryFrameworkGraphResponse {
                metadata: ApiMetadata::graph_only(&context, graph_version),
                scope: crate::api::CodeRepositoryScopeMetadata::from_status(
                    &status,
                    &request.repository,
                    request.repository.ref_selector.clone(),
                ),
                freshness: crate::api::CodeRepositoryFreshnessDiagnostics::graph_only(
                    graph_version.get(),
                    request.freshness_policy,
                    indexed_source_scope(&status),
                    request.repository.ref_selector.clone(),
                    degraded_reason.clone(),
                ),
                request,
                graph: FrameworkGraph {
                    nodes: Vec::new(),
                    edges: Vec::new(),
                    truncated: false,
                },
                degraded_reason: Some(degraded_reason),
            });
        }
        let requested_ref = request.repository.ref_selector.clone();
        let mut request = framework_graph_request_at_indexed_ref(request, &status).await?;
        if requested_ref == "worktree" {
            ensure_worktree_overlay_matches_current_worktree(&store, &status, &request.repository)
                .await?;
        }
        let requested_resolved_ref = request.repository.ref_selector.clone();
        let freshness_target = request.repository.clone();
        let mut served_stale_scope = false;
        let mut stale_reason = None;
        let scoped_status = match resolved_code_scope_status(&store, &status, &request.repository)
            .await
        {
            Ok(scoped_status) => scoped_status,
            Err(error) if request.freshness_policy == FreshnessPolicy::AllowStale => {
                if !active_index_matches_request(&store, &status, &request.repository).await? {
                    return Err(error);
                }
                let Some(stale_status) =
                    latest_compatible_code_scope_status(&store, &request.repository).await?
                else {
                    return Err(error);
                };
                let Some(last_indexed_commit) = stale_status.last_indexed_commit.clone() else {
                    return Err(error);
                };
                request.repository.ref_selector = last_indexed_commit;
                served_stale_scope = true;
                stale_reason = Some(
                    "requested ref is not indexed yet; served last completed code index".to_owned(),
                );
                stale_status
            }
            Err(error) => return Err(error),
        };
        if request.freshness_policy == FreshnessPolicy::WaitUntilFresh && scoped_status.stale {
            return Err(ApiError::invalid_argument(format!(
                "code repository '{}' scope '{}' is stale; run repo index or repo update before querying framework facts with wait_until_fresh",
                scoped_status.alias,
                scoped_status
                    .last_indexed_scope_id
                    .as_deref()
                    .unwrap_or("unscoped")
            )));
        }
        let graph_version = store
            .current_graph_version()
            .await
            .map_err(storage_api_error)?;
        let source_scope = indexed_source_scope(&scoped_status)
            .ok_or_else(|| missing_indexed_source_scope_error(&scoped_status))?;
        let graph = store
            .search_framework_graph_scope(source_scope, request.clone())
            .await
            .map_err(storage_api_error)?;
        let mut scope = crate::api::CodeRepositoryScopeMetadata::from_status(
            &scoped_status,
            &request.repository,
            requested_ref.clone(),
        );
        if served_stale_scope {
            scope.stale = true;
        }
        let degraded_reason = scoped_status
            .degraded_reason
            .clone()
            .or_else(|| stale_reason.clone());
        let mut metadata = ApiMetadata::graph_only(&context, graph_version);
        if served_stale_scope {
            metadata.stale = true;
        }
        let freshness = framework_graph_freshness_diagnostics(
            &store,
            FrameworkGraphFreshnessContext {
                base_status: &status,
                scoped_status: &scoped_status,
                request: &request,
                requested_ref,
                requested_resolved_ref,
                freshness_target,
                stale_reason,
                degraded_reason: degraded_reason.clone(),
                graph: &graph,
                graph_version: graph_version.get(),
            },
        )
        .await?;

        Ok(CodeRepositoryFrameworkGraphResponse {
            metadata,
            scope,
            freshness,
            request,
            graph,
            degraded_reason,
        })
    }
}
