//! Workspace and derived business/software projection stage.

use std::time::Instant;

use crate::{
    api::{ApiError, ApiMetadata, CodeRepositoryIndexResponse, CodeRepositoryScopeMetadata},
    application::service::duration_millis,
    domain::{CodeIndexSummary, CodeRepositoryStatus},
};

use super::{
    super::{
        business_projection::refresh_business_projection, task::await_with_code_index_task_lease,
    },
    IndexWorkflowContext,
};
use crate::application::code_repository::errors::storage_api_error;

pub(super) async fn refresh(
    workflow: &IndexWorkflowContext<'_>,
    mut summary: CodeIndexSummary,
) -> Result<CodeRepositoryIndexResponse, ApiError> {
    if !workflow.request.workspace_detection.enabled {
        await_with_code_index_task_lease(&workflow.store, workflow.task_lease.as_ref(), async {
            match workflow.task_lease.as_ref() {
                Some(lease) => {
                    workflow
                        .store
                        .clear_code_workspace_state_with_fence(
                            summary.repository_id.clone(),
                            summary.source_scope.clone(),
                            lease.publication_fence.clone(),
                        )
                        .await
                }
                None => {
                    workflow
                        .store
                        .clear_code_workspace_state(
                            summary.repository_id.clone(),
                            summary.source_scope.clone(),
                        )
                        .await
                }
            }
            .map_err(storage_api_error)
        })
        .await?;
    }
    let started = Instant::now();
    refresh_business_projection(
        &workflow.store,
        workflow.registration.clone(),
        &summary,
        workflow.task_lease.as_ref(),
    )
    .await?;
    let business_projection = duration_millis(started.elapsed());
    let started = Instant::now();
    let software_status =
        await_with_code_index_task_lease(&workflow.store, workflow.task_lease.as_ref(), async {
            match workflow.task_lease.as_ref() {
                Some(lease) => {
                    workflow
                        .store
                        .refresh_software_global_status_with_fence(
                            summary.source_scope.clone(),
                            lease.publication_fence.clone(),
                        )
                        .await
                }
                None => workflow
                    .store
                    .refresh_software_global_projection(summary.source_scope.clone())
                    .await
                    .map(|projection| projection.status),
            }
            .map_err(storage_api_error)
        })
        .await?;
    let timings = summary.progress.phase_timings_ms.get_or_insert_default();
    timings.business_projection = business_projection;
    timings.software_projection = duration_millis(started.elapsed());
    let status = workflow
        .store
        .code_repository_status(summary.repository_id.clone())
        .await
        .map_err(storage_api_error)?
        .ok_or_else(|| ApiError::storage_unavailable("code repository status is missing"))?;
    let graph_version = workflow
        .store
        .current_graph_version()
        .await
        .map_err(storage_api_error)?;
    let degraded_reason = status
        .degraded_reason
        .clone()
        .or(software_status.last_error);
    let status = CodeRepositoryStatus {
        degraded_reason,
        ..status
    };
    let _ = workflow
        .service
        .refresh_watched_code_repository(&status)
        .await;

    Ok(CodeRepositoryIndexResponse {
        metadata: ApiMetadata::graph_only(&workflow.context, graph_version),
        scope: CodeRepositoryScopeMetadata::from_status(
            &status,
            &workflow.request.repository,
            workflow.requested_ref.clone(),
        ),
        summary,
        status,
    })
}
