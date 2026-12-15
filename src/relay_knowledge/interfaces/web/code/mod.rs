//! Versioned HTTP routes for repository code operations.

use axum::{
    Json, Router,
    extract::{Path as AxumPath, Query, State},
    http::HeaderMap,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;

use crate::{
    api::{ApiError, CodeRepositoryUpdateRequest, InterfaceKind, RequestContext},
    domain::{
        BusinessKnowledgeQueryRequest, CodeFeatureFlagRequest, CodeGraphContextRequest,
        CodeImpactRequest, CodeIndexMode, CodeIndexRequest, CodeRepositorySelector,
        CodeRetrievalRequest, CodebaseViewRequest, FrameworkGraphRequest,
        RepositoryGraphNeighborhoodRequest, SoftwareExportProfile, SoftwareGlobalKind,
        SoftwareGlobalRequest,
    },
    interfaces::code_index_mode::normalize_index_request,
};

use super::{WebState, api_error_response};

mod diagnostics;
mod index_request;
mod view_request;

pub(super) use index_request::code_index_request;
pub(super) use view_request::code_view_request;

pub(super) fn routes() -> Router<WebState> {
    Router::new()
        .route("/api/v1/code/repositories", get(code_repository_list))
        .route(
            "/api/v1/code/repositories/{alias}/index",
            post(code_repository_index),
        )
        .route(
            "/api/v1/code/repositories/{alias}/update",
            post(code_repository_update),
        )
        .route(
            "/api/v1/code/repositories/{alias}/scope/preview",
            post(code_repository_scope_preview),
        )
        .route(
            "/api/v1/code/repositories/{alias}/query",
            post(code_repository_query),
        )
        .route(
            "/api/v1/code/repositories/{alias}/graph",
            post(code_repository_graph),
        )
        .route(
            "/api/v1/code/repositories/{alias}/context",
            post(code_repository_context),
        )
        .route(
            "/api/v1/code/repositories/{alias}/feature-flags",
            post(code_repository_feature_flags),
        )
        .route(
            "/api/v1/code/repositories/{alias}/framework-graph",
            post(code_repository_framework_graph),
        )
        .route(
            "/api/v1/code/repositories/{alias}/impact",
            post(code_repository_impact),
        )
        .route(
            "/api/v1/code/repositories/{alias}/diagnostics",
            get(diagnostics::get),
        )
        .route(
            "/api/v1/code/repositories/{alias}/report",
            get(code_repository_report),
        )
        .route(
            "/api/v1/code/repositories/{alias}/software",
            post(code_repository_software),
        )
        .route(
            "/api/v1/code/repositories/{alias}/software/export/{profile}",
            post(code_repository_software_export),
        )
        .route(
            "/api/v1/code/repositories/{alias}/business",
            post(code_repository_business),
        )
        .route(
            "/api/v1/code/repositories/{alias}/views",
            post(codebase_view),
        )
        .route(
            "/api/v1/code/repositories/{alias}/status",
            get(code_repository_status),
        )
}

async fn code_repository_list(State(state): State<WebState>, headers: HeaderMap) -> Response {
    match state
        .service
        .list_indexed_code_repositories(api_context(&headers))
        .await
    {
        Ok(response) => Json(response).into_response(),
        Err(error) => api_error_response(error),
    }
}

async fn code_repository_index(
    State(state): State<WebState>,
    AxumPath(alias): AxumPath<String>,
    headers: HeaderMap,
    Json(mut request): Json<CodeIndexRequest>,
) -> Response {
    if let Some(error) = normalize_selector(&mut request.repository) {
        return api_error_response(error);
    }
    if let Some(error) = path_alias_error(&alias, &request.repository) {
        return api_error_response(error);
    }
    if !matches!(
        request.mode,
        CodeIndexMode::Full | CodeIndexMode::WorktreeOverlay
    ) {
        return api_error_response(ApiError::invalid_argument(
            "remote code repository index API accepts only full or worktree overlay index mode",
        ));
    }
    let request = normalize_index_request(request);
    match state
        .service
        .start_code_repository_index(request, api_context(&headers))
        .await
    {
        Ok(response) => Json(response).into_response(),
        Err(error) => api_error_response(error),
    }
}

async fn code_repository_update(
    State(state): State<WebState>,
    AxumPath(alias): AxumPath<String>,
    headers: HeaderMap,
    Json(mut request): Json<CodeRepositoryUpdateRequest>,
) -> Response {
    if request.repository.trim().is_empty() {
        request.repository = alias.clone();
    } else if request.repository != alias {
        return api_error_response(ApiError::invalid_argument(format!(
            "repository alias '{}' does not match request repository '{}'",
            alias, request.repository
        )));
    }
    match state
        .service
        .start_code_repository_update(request, api_context(&headers))
        .await
    {
        Ok(response) => Json(response).into_response(),
        Err(error) => api_error_response(error),
    }
}

async fn code_repository_scope_preview(
    State(state): State<WebState>,
    AxumPath(alias): AxumPath<String>,
    headers: HeaderMap,
    Json(mut request): Json<CodeIndexRequest>,
) -> Response {
    if let Some(error) = normalize_selector(&mut request.repository) {
        return api_error_response(error);
    }
    if let Some(error) = path_alias_error(&alias, &request.repository) {
        return api_error_response(error);
    }
    match state
        .service
        .preview_code_repository_scope(request, api_context(&headers))
        .await
    {
        Ok(response) => Json(response).into_response(),
        Err(error) => api_error_response(error),
    }
}

async fn code_repository_query(
    State(state): State<WebState>,
    AxumPath(alias): AxumPath<String>,
    headers: HeaderMap,
    Json(request): Json<CodeRetrievalRequest>,
) -> Response {
    let request = match request.revalidate() {
        Ok(request) => request,
        Err(error) => return api_error_response(ApiError::invalid_argument(error.to_string())),
    };
    if let Some(error) = path_alias_error(&alias, &request.repository) {
        return api_error_response(error);
    }
    match state
        .service
        .query_code_repository(request, api_context(&headers))
        .await
    {
        Ok(response) => Json(response).into_response(),
        Err(error) => api_error_response(error),
    }
}

async fn code_repository_graph(
    State(state): State<WebState>,
    AxumPath(alias): AxumPath<String>,
    headers: HeaderMap,
    Json(mut request): Json<RepositoryGraphNeighborhoodRequest>,
) -> Response {
    if let Some(error) = normalize_repository_graph_request(&mut request) {
        return api_error_response(error);
    }
    if let Some(error) = path_alias_error(&alias, &request.repository) {
        return api_error_response(error);
    }
    match state
        .service
        .repository_graph_neighborhood(request, api_context(&headers))
        .await
    {
        Ok(response) => Json(response).into_response(),
        Err(error) => api_error_response(error),
    }
}

async fn code_repository_context(
    State(state): State<WebState>,
    AxumPath(alias): AxumPath<String>,
    headers: HeaderMap,
    Json(mut request): Json<CodeGraphContextRequest>,
) -> Response {
    if let Some(error) = normalize_context_request(&mut request) {
        return api_error_response(error);
    }
    if let Some(error) = path_alias_error(&alias, &request.repository) {
        return api_error_response(error);
    }
    match state
        .service
        .codegraph_context(request, api_context(&headers))
        .await
    {
        Ok(response) => Json(response).into_response(),
        Err(error) => api_error_response(error),
    }
}

async fn code_repository_feature_flags(
    State(state): State<WebState>,
    AxumPath(alias): AxumPath<String>,
    headers: HeaderMap,
    Json(mut request): Json<CodeFeatureFlagRequest>,
) -> Response {
    if let Some(error) = normalize_feature_flag_request(&mut request) {
        return api_error_response(error);
    }
    if let Some(error) = path_alias_error(&alias, &request.repository) {
        return api_error_response(error);
    }
    match state
        .service
        .query_code_repository_feature_flags(request, api_context(&headers))
        .await
    {
        Ok(response) => Json(response).into_response(),
        Err(error) => api_error_response(error),
    }
}

async fn code_repository_framework_graph(
    State(state): State<WebState>,
    AxumPath(alias): AxumPath<String>,
    headers: HeaderMap,
    Json(mut request): Json<FrameworkGraphRequest>,
) -> Response {
    if let Some(error) = normalize_framework_graph_request(&mut request) {
        return api_error_response(error);
    }
    if let Some(error) = path_alias_error(&alias, &request.repository) {
        return api_error_response(error);
    }
    match state
        .service
        .query_code_repository_framework_graph(request, api_context(&headers))
        .await
    {
        Ok(response) => Json(response).into_response(),
        Err(error) => api_error_response(error),
    }
}

async fn code_repository_impact(
    State(state): State<WebState>,
    AxumPath(alias): AxumPath<String>,
    headers: HeaderMap,
    Json(mut request): Json<CodeImpactRequest>,
) -> Response {
    if let Some(error) = normalize_impact_request(&mut request) {
        return api_error_response(error);
    }
    if let Some(error) = path_alias_error(&alias, &request.repository) {
        return api_error_response(error);
    }
    match state
        .service
        .impact_code_repository(request, api_context(&headers))
        .await
    {
        Ok(response) => Json(response).into_response(),
        Err(error) => api_error_response(error),
    }
}

async fn code_repository_report(
    State(state): State<WebState>,
    AxumPath(alias): AxumPath<String>,
    headers: HeaderMap,
) -> Response {
    let selector = match CodeRepositorySelector::new(alias, "HEAD", Vec::new(), Vec::new()) {
        Ok(selector) => selector,
        Err(error) => return api_error_response(ApiError::invalid_argument(error.to_string())),
    };
    match state
        .service
        .code_repository_report(selector, api_context(&headers))
        .await
    {
        Ok(response) => Json(response).into_response(),
        Err(error) => api_error_response(error),
    }
}

async fn code_repository_software(
    State(state): State<WebState>,
    AxumPath(alias): AxumPath<String>,
    headers: HeaderMap,
    Json(mut request): Json<SoftwareGlobalRequest>,
) -> Response {
    if let Some(error) = normalize_software_request(&mut request) {
        return api_error_response(error);
    }
    if let Some(error) = path_alias_error(&alias, &request.repository) {
        return api_error_response(error);
    }
    match state
        .service
        .software_global_projection(request, api_context(&headers))
        .await
    {
        Ok(response) => Json(response).into_response(),
        Err(error) => api_error_response(error),
    }
}

async fn code_repository_software_export(
    State(state): State<WebState>,
    AxumPath((alias, profile)): AxumPath<(String, String)>,
    headers: HeaderMap,
    Json(mut request): Json<SoftwareGlobalRequest>,
) -> Response {
    if let Some(error) = normalize_software_request(&mut request) {
        return api_error_response(error);
    }
    if let Some(error) = path_alias_error(&alias, &request.repository) {
        return api_error_response(error);
    }
    let Some(profile) = SoftwareExportProfile::parse(&profile) else {
        return api_error_response(ApiError::invalid_argument(
            "software export profile must be spdx-3, cyclonedx-1.7, or prov-o",
        ));
    };
    request.kind = SoftwareGlobalKind::All;
    match state
        .service
        .software_global_export(request, profile, api_context(&headers))
        .await
    {
        Ok(response) => Json(response).into_response(),
        Err(error) => api_error_response(error),
    }
}

async fn code_repository_business(
    State(state): State<WebState>,
    AxumPath(alias): AxumPath<String>,
    headers: HeaderMap,
    Json(mut request): Json<BusinessKnowledgeQueryRequest>,
) -> Response {
    if let Some(error) = normalize_business_request(&mut request) {
        return api_error_response(error);
    }
    if let Some(error) = path_alias_error(&alias, &request.repository) {
        return api_error_response(error);
    }
    match state
        .service
        .business_knowledge_query(request, api_context(&headers))
        .await
    {
        Ok(response) => Json(response).into_response(),
        Err(error) => api_error_response(error),
    }
}

async fn codebase_view(
    State(state): State<WebState>,
    AxumPath(alias): AxumPath<String>,
    headers: HeaderMap,
    Json(mut request): Json<CodebaseViewRequest>,
) -> Response {
    if let Some(error) = normalize_view_request(&mut request) {
        return api_error_response(error);
    }
    if let Some(error) = path_alias_error(&alias, &request.repository) {
        return api_error_response(error);
    }
    match state
        .service
        .codebase_view(request, api_context(&headers))
        .await
    {
        Ok(response) => Json(response).into_response(),
        Err(error) => api_error_response(error),
    }
}

async fn code_repository_status(
    State(state): State<WebState>,
    AxumPath(alias): AxumPath<String>,
    Query(query): Query<CodeRepositoryStatusQuery>,
    headers: HeaderMap,
) -> Response {
    let selector = match CodeRepositorySelector::new(
        alias,
        query.ref_selector.unwrap_or_else(|| "HEAD".to_owned()),
        Vec::new(),
        Vec::new(),
    ) {
        Ok(selector) => selector,
        Err(error) => return api_error_response(ApiError::invalid_argument(error.to_string())),
    };
    let paths = match query
        .required_paths
        .map(|value| serde_json::from_str::<Vec<String>>(&value))
        .transpose()
    {
        Ok(paths) => paths.unwrap_or_default(),
        Err(error) => return api_error_response(ApiError::invalid_argument(error.to_string())),
    };
    let request = match crate::domain::CodeRepositoryStatusRequest::new(
        selector.repository,
        query.expect_commit,
        paths,
    ) {
        Ok(request) => request,
        Err(error) => return api_error_response(ApiError::invalid_argument(error.to_string())),
    };
    match state
        .service
        .code_repository_status(request, api_context(&headers))
        .await
    {
        Ok(response) => Json(response).into_response(),
        Err(error) => api_error_response(error),
    }
}

#[derive(Debug, Deserialize)]
struct CodeRepositoryStatusQuery {
    #[serde(rename = "ref")]
    ref_selector: Option<String>,
    expect_commit: Option<String>,
    required_paths: Option<String>,
}

fn api_context(headers: &HeaderMap) -> RequestContext {
    let generated = RequestContext::for_interface(InterfaceKind::Api);
    RequestContext::with_ids(
        InterfaceKind::Api,
        header_text(headers, "x-relay-request-id").unwrap_or(generated.request_id),
        header_text(headers, "x-relay-trace-id").unwrap_or(generated.trace_id),
    )
}

fn header_text(headers: &HeaderMap, name: &'static str) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

fn normalize_context_request(request: &mut CodeGraphContextRequest) -> Option<ApiError> {
    if let Some(error) = normalize_selector(&mut request.repository) {
        return Some(error);
    }
    match CodeGraphContextRequest::new(
        request.repository.clone(),
        std::mem::take(&mut request.query),
        request.limit,
        request.freshness_policy,
        request.max_context_bytes,
        request.include_code,
        request.exclude_generated,
    ) {
        Ok(validated) => {
            *request = validated;
            None
        }
        Err(error) => Some(ApiError::invalid_argument(error.to_string())),
    }
}

fn normalize_repository_graph_request(
    request: &mut RepositoryGraphNeighborhoodRequest,
) -> Option<ApiError> {
    if let Some(error) = normalize_selector(&mut request.repository) {
        return Some(error);
    }
    match RepositoryGraphNeighborhoodRequest::new(
        request.repository.clone(),
        std::mem::take(&mut request.focus_path),
        request.depth,
        request.node_limit,
        request.edge_limit,
    ) {
        Ok(validated) => {
            *request = validated;
            None
        }
        Err(error) => Some(ApiError::invalid_argument(error.to_string())),
    }
}

fn normalize_feature_flag_request(request: &mut CodeFeatureFlagRequest) -> Option<ApiError> {
    if let Some(error) = normalize_selector(&mut request.repository) {
        return Some(error);
    }
    match CodeFeatureFlagRequest::new(
        request.query.take(),
        request.repository.clone(),
        request.limit,
        request.freshness_policy,
    )
    .and_then(|validated| validated.with_filters(request.filters.clone()))
    {
        Ok(validated) => {
            *request = validated;
            None
        }
        Err(error) => Some(ApiError::invalid_argument(error.to_string())),
    }
}

fn normalize_framework_graph_request(request: &mut FrameworkGraphRequest) -> Option<ApiError> {
    if let Some(error) = normalize_selector(&mut request.repository) {
        return Some(error);
    }
    match FrameworkGraphRequest::new(
        request.query.take(),
        request.repository.clone(),
        std::mem::take(&mut request.frameworks),
        std::mem::take(&mut request.kinds),
        request.limit,
        request.freshness_policy,
    ) {
        Ok(validated) => {
            *request = validated;
            None
        }
        Err(error) => Some(ApiError::invalid_argument(error.to_string())),
    }
}

fn normalize_impact_request(request: &mut CodeImpactRequest) -> Option<ApiError> {
    if let Some(error) = normalize_selector(&mut request.repository) {
        return Some(error);
    }
    match CodeImpactRequest::new(
        request.repository.clone(),
        std::mem::take(&mut request.base_ref),
        std::mem::take(&mut request.head_ref),
        request.limit,
    ) {
        Ok(validated) => {
            *request = validated;
            None
        }
        Err(error) => Some(ApiError::invalid_argument(error.to_string())),
    }
}

fn normalize_software_request(request: &mut SoftwareGlobalRequest) -> Option<ApiError> {
    if let Some(error) = normalize_selector(&mut request.repository) {
        return Some(error);
    }
    match SoftwareGlobalRequest::new(
        request.repository.clone(),
        request.kind,
        request.freshness_policy,
        request.limit,
    )
    .and_then(|validated| validated.with_cursor(request.cursor.clone()))
    {
        Ok(validated) => {
            *request = validated;
            None
        }
        Err(error) => Some(ApiError::invalid_argument(error.to_string())),
    }
}

fn normalize_business_request(request: &mut BusinessKnowledgeQueryRequest) -> Option<ApiError> {
    if let Some(error) = normalize_selector(&mut request.repository) {
        return Some(error);
    }
    match BusinessKnowledgeQueryRequest::new(
        request.repository.clone(),
        request.domain.take(),
        request.query.take(),
        request.kind,
        request.freshness_policy,
        request.limit,
    ) {
        Ok(validated) => {
            *request = validated;
            None
        }
        Err(error) => Some(ApiError::invalid_argument(error.to_string())),
    }
}

fn normalize_view_request(request: &mut CodebaseViewRequest) -> Option<ApiError> {
    if let Some(error) = normalize_selector(&mut request.repository) {
        return Some(error);
    }
    match CodebaseViewRequest::new(
        request.repository.clone(),
        request.view_kind,
        request.freshness_policy,
        request.limit,
        std::mem::take(&mut request.changed_paths),
    ) {
        Ok(validated) => {
            *request = validated;
            None
        }
        Err(error) => Some(ApiError::invalid_argument(error.to_string())),
    }
}

fn normalize_selector(selector: &mut CodeRepositorySelector) -> Option<ApiError> {
    match CodeRepositorySelector::new(
        std::mem::take(&mut selector.repository),
        std::mem::take(&mut selector.ref_selector),
        std::mem::take(&mut selector.path_filters),
        std::mem::take(&mut selector.language_filters),
    ) {
        Ok(validated) => {
            *selector = validated;
            None
        }
        Err(error) => Some(ApiError::invalid_argument(error.to_string())),
    }
}

fn path_alias_error(path_alias: &str, selector: &CodeRepositorySelector) -> Option<ApiError> {
    if selector.repository == path_alias {
        return None;
    }

    Some(ApiError::invalid_argument(format!(
        "path alias '{path_alias}' must match request repository '{}'",
        selector.repository
    )))
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
