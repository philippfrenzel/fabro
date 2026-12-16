//! The workflow pages' API: the workflows catalogued on disk (see
//! [`crate::workflow_catalog`]), each with its settings, graph and runs.

use std::collections::HashMap;
use std::sync::Arc;

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use chrono::{DateTime, Utc};
use fabro_api::types::{
    PaginatedWorkflowListResponse, PaginationMeta, WorkflowDetailResponse, WorkflowLastRunSummary,
    WorkflowListItem, WorkflowStageList,
};
use fabro_config::WorkflowSettingsBuilder;
use fabro_store::{RunSummaryListQuery, RunSummaryVisibility};
use fabro_types::WorkflowSettings;
use tracing::warn;

use super::super::{
    AppState, Json, PaginationParams, StatusCode, clamp_page_limit, clamp_page_offset,
};
use super::graph::render_graph_bytes;
use super::runs::run_summary_page_response;
use crate::error::ApiError;
use crate::principal_middleware::{RequiredRunManagementActor, RequiredUser};
use crate::workflow_catalog::{CatalogEntry, WorkflowCatalog};
use crate::workflow_stages::workflow_stages;

pub(super) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/workflows", get(list_workflows))
        .route("/workflows/{name}", get(get_workflow))
        .route("/workflows/{name}/runs", get(list_workflow_runs))
        .route("/workflows/{name}/graph", get(get_workflow_graph))
        .route("/workflows/{name}/stages", get(list_workflow_stages))
}

async fn list_workflows(
    _auth: RequiredUser,
    State(state): State<Arc<AppState>>,
    Query(pagination): Query<PaginationParams>,
) -> Response {
    let entries = match catalog_entries(state.workflow_catalog()).await {
        Ok(entries) => entries,
        Err(response) => return response,
    };
    let last_runs = match state.stores.run_summaries.last_run_by_workflow().await {
        Ok(last_runs) => last_runs,
        Err(err) => {
            return ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, err.to_string())
                .into_response();
        }
    };
    let total = entries.len();
    let (data, has_more) = page(entries, &pagination);
    let data = data
        .into_iter()
        .map(|entry| list_item(entry, &last_runs))
        .collect();
    (
        StatusCode::OK,
        Json(PaginatedWorkflowListResponse {
            data,
            pagination: Some(PaginationMeta {
                has_more,
                total: i64::try_from(total).ok(),
            }),
        }),
    )
        .into_response()
}

async fn get_workflow(
    _auth: RequiredUser,
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> Response {
    let entry = match find_entry(&state, name).await {
        Ok(entry) => entry,
        Err(response) => return response,
    };
    let builder = WorkflowSettingsBuilder::new()
        .server_manifest_defaults(
            state.manifest_run_defaults().as_ref().clone(),
            (*state.environment_store().catalog_layer()).clone(),
        )
        .server_mcp_catalog(state.mcp_server_store().catalog_settings());
    let loaded = tokio::task::spawn_blocking(move || {
        let graph = read_graph_source(&entry);
        let settings = resolve_settings(builder, &entry);
        (entry, graph, settings)
    })
    .await;
    let (entry, graph, settings) = match loaded {
        Ok(loaded) => loaded,
        Err(err) => {
            return ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, err.to_string())
                .into_response();
        }
    };
    (
        StatusCode::OK,
        Json(WorkflowDetailResponse {
            description: entry.description.unwrap_or_default(),
            filename: entry.filename,
            graph,
            name: entry.name,
            settings,
            slug: entry.slug,
            source: Some(entry.source),
        }),
    )
        .into_response()
}

async fn list_workflow_runs(
    _auth: RequiredRunManagementActor,
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
    Query(pagination): Query<PaginationParams>,
) -> Response {
    let entry = match find_entry(&state, name).await {
        Ok(entry) => entry,
        Err(response) => return response,
    };
    let query = RunSummaryListQuery {
        workflow_slug: Some(entry.slug),
        visibility: RunSummaryVisibility::default(),
        limit: clamp_page_limit(pagination.limit),
        offset: clamp_page_offset(pagination.offset),
        ..RunSummaryListQuery::default()
    };
    run_summary_page_response(&state, &query).await
}

async fn get_workflow_graph(
    _auth: RequiredUser,
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> Response {
    let entry = match find_entry(&state, name).await {
        Ok(entry) => entry,
        Err(response) => return response,
    };
    let path = entry.graph_path.clone();
    match tokio::fs::read_to_string(&path).await {
        Ok(dot) => render_graph_bytes(&dot).await,
        Err(err) => ApiError::new(
            StatusCode::NOT_FOUND,
            format!("Workflow graph {} could not be read: {err}", entry.filename),
        )
        .into_response(),
    }
}

async fn list_workflow_stages(
    _auth: RequiredUser,
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> Response {
    let entry = match find_entry(&state, name).await {
        Ok(entry) => entry,
        Err(response) => return response,
    };
    let dot = match tokio::fs::read_to_string(&entry.graph_path).await {
        Ok(dot) => dot,
        Err(err) => {
            return ApiError::new(
                StatusCode::NOT_FOUND,
                format!("Workflow graph {} could not be read: {err}", entry.filename),
            )
            .into_response();
        }
    };
    let stages = tokio::task::spawn_blocking(move || {
        let workflow_dir = entry
            .toml_path
            .parent()
            .map_or_else(|| entry.graph_path.clone(), Into::into);
        workflow_stages(&dot, &entry.graph_path, &workflow_dir)
    })
    .await;
    match stages {
        Ok(Ok(data)) => (StatusCode::OK, Json(WorkflowStageList { data })).into_response(),
        Ok(Err(err)) => ApiError::new(StatusCode::BAD_REQUEST, err.to_string()).into_response(),
        Err(err) => {
            ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response()
        }
    }
}

/// Scan the catalog on the blocking pool.
async fn catalog_entries(catalog: Arc<WorkflowCatalog>) -> Result<Vec<CatalogEntry>, Response> {
    tokio::task::spawn_blocking(move || catalog.list())
        .await
        .map_err(|err| {
            ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response()
        })
}

async fn find_entry(state: &AppState, name: String) -> Result<CatalogEntry, Response> {
    let catalog = state.workflow_catalog();
    tokio::task::spawn_blocking(move || catalog.find(&name))
        .await
        .map_err(|err| {
            ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response()
        })?
        .ok_or_else(|| ApiError::not_found("Workflow not found.").into_response())
}

fn page<T>(items: Vec<T>, pagination: &PaginationParams) -> (Vec<T>, bool) {
    let limit = clamp_page_limit(pagination.limit) as usize;
    let offset = clamp_page_offset(pagination.offset) as usize;
    let total = items.len();
    let data: Vec<T> = items.into_iter().skip(offset).take(limit).collect();
    let has_more = offset.saturating_add(data.len()) < total;
    (data, has_more)
}

fn list_item(entry: CatalogEntry, last_runs: &HashMap<String, DateTime<Utc>>) -> WorkflowListItem {
    let last_run = last_runs
        .get(&entry.slug)
        .map(|ran_at| WorkflowLastRunSummary {
            ran_at: Some(*ran_at),
        });
    WorkflowListItem {
        description: entry.description,
        filename: entry.filename,
        last_run,
        name: entry.name,
        schedule: None,
        slug: entry.slug,
        source: Some(entry.source),
    }
}

/// The graph file's DOT source, or empty when it cannot be read.
#[expect(
    clippy::disallowed_methods,
    reason = "runs on the blocking pool beside the settings resolution"
)]
fn read_graph_source(entry: &CatalogEntry) -> String {
    std::fs::read_to_string(&entry.graph_path).unwrap_or_else(|err| {
        warn!(
            workflow = %entry.slug,
            path = %entry.graph_path.display(),
            error = %err,
            "Failed to read workflow graph"
        );
        String::new()
    })
}

/// The workflow's settings over the server's defaults. A workflow whose
/// settings do not resolve still shows, with default settings.
fn resolve_settings(builder: WorkflowSettingsBuilder, entry: &CatalogEntry) -> WorkflowSettings {
    let resolved = builder
        .workflow_file(&entry.toml_path)
        .map_err(|err| err.to_string())
        .and_then(|builder| builder.build().map_err(|err| err.to_string()));
    resolved.unwrap_or_else(|err| {
        warn!(
            workflow = %entry.slug,
            path = %entry.toml_path.display(),
            error = %err,
            "Failed to resolve workflow settings"
        );
        WorkflowSettings::default()
    })
}

#[cfg(test)]
mod tests {
    #![expect(
        clippy::disallowed_methods,
        reason = "handler tests write isolated workflow fixtures synchronously"
    )]

    use std::fs;
    use std::path::PathBuf;

    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use tempfile::TempDir;
    use tower::ServiceExt;

    use super::*;
    use crate::test_support::{build_test_router, test_app_state};

    const GRAPH: &str = r#"digraph hello {
    graph [goal="Say hello"]
    start [shape=Mdiamond]
    exit  [shape=Msquare]
    start -> exit
}
"#;

    fn catalog_fixture() -> (TempDir, WorkflowCatalog) {
        let tmp = TempDir::new().unwrap();
        let workflows: PathBuf = tmp.path().join(".fabro").join("workflows");
        for (slug, toml) in [
            (
                "agent-skills",
                concat!(
                    "_version = 1\n[workflow]\nname = \"agent-skills\"\n",
                    "description = \"Triage -> Ship\"\n",
                ),
            ),
            ("hello", "_version = 1\n[run]\ngoal = \"Say hello\"\n"),
        ] {
            let dir = workflows.join(slug);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("workflow.toml"), toml).unwrap();
            fs::write(dir.join("workflow.fabro"), GRAPH).unwrap();
        }
        let catalog = WorkflowCatalog::new(Some((workflows, tmp.path().to_path_buf())), None);
        (tmp, catalog)
    }

    async fn get_json(app: &Router, uri: &str, expected: StatusCode) -> serde_json::Value {
        let request = Request::builder()
            .method("GET")
            .uri(format!("/api/v1{uri}"))
            .body(Body::empty())
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(
            status,
            expected,
            "unexpected status, body {}",
            String::from_utf8_lossy(&bytes)
        );
        serde_json::from_slice(&bytes).expect("response should be JSON")
    }

    #[tokio::test]
    async fn lists_workflows_from_disk_including_never_run_ones() {
        let (_tmp, catalog) = catalog_fixture();
        let state = test_app_state();
        state.replace_workflow_catalog(catalog);
        let app = build_test_router(Arc::clone(&state));

        let body = get_json(&app, "/workflows", StatusCode::OK).await;

        let data = body["data"].as_array().unwrap();
        assert_eq!(data.len(), 2);
        assert_eq!(data[0]["slug"], "agent-skills");
        assert_eq!(data[0]["description"], "Triage -> Ship");
        assert_eq!(data[0]["source"], "project");
        assert!(data[0]["last_run"].is_null());
        assert_eq!(data[1]["slug"], "hello");
        assert_eq!(data[1]["name"], "hello");
        assert_eq!(data[1]["description"], "Say hello");
        assert_eq!(body["pagination"]["has_more"], false);
        assert_eq!(body["pagination"]["total"], 2);
    }

    #[tokio::test]
    async fn paginates_the_workflow_list() {
        let (_tmp, catalog) = catalog_fixture();
        let state = test_app_state();
        state.replace_workflow_catalog(catalog);
        let app = build_test_router(Arc::clone(&state));

        let body = get_json(&app, "/workflows?page[limit]=1", StatusCode::OK).await;

        assert_eq!(body["data"].as_array().unwrap().len(), 1);
        assert_eq!(body["pagination"]["has_more"], true);
    }

    #[tokio::test]
    async fn retrieves_a_workflow_with_graph_and_settings() {
        let (_tmp, catalog) = catalog_fixture();
        let state = test_app_state();
        state.replace_workflow_catalog(catalog);
        let app = build_test_router(Arc::clone(&state));

        let body = get_json(&app, "/workflows/hello", StatusCode::OK).await;

        assert_eq!(body["slug"], "hello");
        assert_eq!(body["description"], "Say hello");
        assert_eq!(body["graph"], GRAPH);
        assert_eq!(body["source"], "project");
        assert!(body["settings"].is_object());
    }

    #[tokio::test]
    async fn unknown_workflow_is_not_found() {
        let (_tmp, catalog) = catalog_fixture();
        let state = test_app_state();
        state.replace_workflow_catalog(catalog);
        let app = build_test_router(Arc::clone(&state));

        get_json(&app, "/workflows/missing", StatusCode::NOT_FOUND).await;
        get_json(&app, "/workflows/missing/runs", StatusCode::NOT_FOUND).await;
    }

    #[tokio::test]
    async fn lists_the_stages_of_a_workflow() {
        let (_tmp, catalog) = catalog_fixture();
        let state = test_app_state();
        state.replace_workflow_catalog(catalog);
        let app = build_test_router(Arc::clone(&state));

        let body = get_json(&app, "/workflows/hello/stages", StatusCode::OK).await;

        assert!(
            body["data"].as_array().unwrap().is_empty(),
            "start and exit are not stages"
        );
        get_json(&app, "/workflows/missing/stages", StatusCode::NOT_FOUND).await;
    }

    #[tokio::test]
    async fn lists_no_runs_for_a_workflow_that_never_ran() {
        let (_tmp, catalog) = catalog_fixture();
        let state = test_app_state();
        state.replace_workflow_catalog(catalog);
        let app = build_test_router(Arc::clone(&state));

        let body = get_json(&app, "/workflows/hello/runs", StatusCode::OK).await;

        assert!(body["data"].as_array().unwrap().is_empty());
    }
}
