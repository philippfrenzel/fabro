use std::collections::HashSet;
use std::ffi::OsStr;
use std::sync::Arc;
use std::time::Duration;

use fabro_api::types::{AcpAgentList, AcpAgentStatus};
use fabro_llm::api;
use fabro_llm::lithos_catalog::Catalog;
use fabro_llm::probe::{self, ApiKeyProbeError, ModelTestStatus};
use fabro_redact::redact_string;
use fabro_static::EnvVars;
use fabro_util::acp_agents;
use lithos_llm::client::{ProbeOptions, ProbeOutcome};
use lithos_llm::types::ReasoningEffort;
use tokio::sync::Semaphore;
use tokio::task::spawn_blocking;
use tokio::time::timeout;
use tracing::warn;

use super::super::{
    ApiError, AppState, FromStr, IntoResponse, Json, MAX_PAGE_OFFSET, ModelTestMode, Path,
    ProviderCredentialTestRequest, ProviderCredentialTestResponse, ProviderId, ProviderList, Query,
    RequiredUser, Response, Router, State, StatusCode, default_page_limit, error, get, post,
};
use crate::diagnostics;

const CREDENTIAL_TEST_TIMEOUT: Duration = Duration::from_secs(30);

/// How long a request waits for ACP agent detection, including the wait for
/// the detection slot, before it answers `503`.
const ACP_DETECTION_TIMEOUT: Duration = Duration::from_secs(5);

/// One ACP agent detection runs at a time. A detection that outlives its
/// request's timeout keeps the slot until it finishes, so a slow or hung
/// `PATH` directory ties up one blocking thread, not one per request.
static ACP_DETECTION_SLOT: Semaphore = Semaphore::const_new(1);

pub(super) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/models", get(list_models))
        .route("/models/{id}/test", post(test_model))
        .route("/providers", get(list_providers))
        .route(
            "/providers/{provider}/credentials/test",
            post(test_provider_credentials),
        )
        .route("/providers/test", post(test_providers))
}

/// The live subscription CLI agent status route, for the real router only.
pub(super) fn acp_agent_routes() -> Router<Arc<AppState>> {
    Router::new().route("/acp-agents", get(list_acp_agents))
}

/// The demo router's stand-in for [`acp_agent_routes`]: it never probes the
/// host, so a demo visitor learns nothing about the machine serving the demo.
pub(super) fn demo_acp_agent_routes() -> Router<Arc<AppState>> {
    Router::new().route("/acp-agents", get(demo_acp_agents_unavailable))
}

#[derive(serde::Deserialize)]
struct ModelListParams {
    #[serde(rename = "page[limit]", default = "default_page_limit")]
    limit:    u32,
    #[serde(rename = "page[offset]", default)]
    offset:   u32,
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    query:    Option<String>,
}

#[derive(serde::Deserialize)]
struct ModelTestParams {
    #[serde(default)]
    mode:             Option<String>,
    #[serde(default)]
    provider:         Option<String>,
    #[serde(default)]
    reasoning_effort: Option<String>,
}

async fn list_models(
    _auth: RequiredUser,
    State(state): State<Arc<AppState>>,
    Query(params): Query<ModelListParams>,
) -> Response {
    let catalog = state.catalog();
    // An unknown provider filter matches nothing rather than erroring.
    let provider_id = params.provider.as_deref().map(|selector| {
        catalog.enabled_provider(selector).map_or_else(
            || ProviderId::new(selector),
            |provider| provider.id().clone(),
        )
    });

    let query = params.query.as_ref().map(|value| value.to_lowercase());
    let limit = params.limit.clamp(1, 100) as usize;
    let offset = params.offset.min(MAX_PAGE_OFFSET) as usize;
    let configured: HashSet<ProviderId> =
        state.ready_llm_provider_ids().await.into_iter().collect();

    let mut data = api::models(&catalog, &configured)
        .into_iter()
        .filter(|model| {
            provider_id
                .as_ref()
                .is_none_or(|provider| &model.provider == provider)
        })
        .filter(|model| match &query {
            Some(query) => {
                model.id.as_str().to_lowercase().contains(query)
                    || model.display_name.to_lowercase().contains(query)
                    || model
                        .aliases
                        .iter()
                        .any(|alias| alias.to_lowercase().contains(query))
            }
            None => true,
        })
        .skip(offset)
        .take(limit + 1)
        .collect::<Vec<_>>();

    let has_more = data.len() > limit;
    data.truncate(limit);

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "data": data,
            "meta": { "has_more": has_more }
        })),
    )
        .into_response()
}

async fn list_providers(_auth: RequiredUser, State(state): State<Arc<AppState>>) -> Response {
    let catalog = state.catalog();
    let configured: HashSet<ProviderId> = state
        .configured_llm_provider_ids()
        .await
        .into_iter()
        .collect();
    let data = api::providers(&catalog, &configured);

    (StatusCode::OK, Json(ProviderList { data })).into_response()
}

/// Report which subscription CLI agents are on the server process's `PATH`.
///
/// Detection is shared with `fabro doctor` and reads file metadata only; it
/// runs on the blocking pool because `PATH` may hold slow or remote
/// directories, one detection at a time and bounded by
/// [`ACP_DETECTION_TIMEOUT`]. The resolved executable paths stay on the server:
/// the response is a projection without them.
async fn list_acp_agents(_auth: RequiredUser, State(state): State<Arc<AppState>>) -> Response {
    let path_var = state.config_env_lookup(EnvVars::PATH);
    let detection = timeout(ACP_DETECTION_TIMEOUT, async move {
        // The semaphore is static and never closed, so `acquire` cannot fail.
        let permit = ACP_DETECTION_SLOT.acquire().await.ok();
        spawn_blocking(move || {
            let _permit = permit;
            acp_agents::detect_acp_agents(path_var.as_deref().map(OsStr::new))
        })
        .await
    })
    .await;
    let detected = match detection {
        Ok(Ok(detected)) => detected,
        Err(_elapsed) => {
            warn!(
                timeout_secs = ACP_DETECTION_TIMEOUT.as_secs(),
                "ACP agent detection timed out"
            );
            return ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "Subscription CLI agent detection timed out.",
            )
            .into_response();
        }
        Ok(Err(err)) => {
            error!(error = %err, "ACP agent detection task failed");
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Subscription CLI agent detection failed.",
            )
            .into_response();
        }
    };

    let data = detected
        .iter()
        .map(|agent| AcpAgentStatus {
            name:         agent.preset.name.to_string(),
            acp_command:  agent.preset.acp_command.to_string(),
            installed:    agent.installed(),
            install_hint: agent.preset.install_hint.to_string(),
            login_hint:   agent.preset.login_hint.to_string(),
        })
        .collect();

    (StatusCode::OK, Json(AcpAgentList { data })).into_response()
}

async fn demo_acp_agents_unavailable(_auth: RequiredUser) -> Response {
    ApiError::new(
        StatusCode::NOT_IMPLEMENTED,
        "Host installation status is unavailable in demo mode.",
    )
    .into_response()
}

async fn test_provider_credentials(
    _auth: RequiredUser,
    State(state): State<Arc<AppState>>,
    Path(provider): Path<String>,
    Json(body): Json<ProviderCredentialTestRequest>,
) -> Response {
    if body.api_key.trim().is_empty() {
        return ApiError::bad_request("api_key is required").into_response();
    }

    let requested_provider = ProviderId::new(provider);
    let catalog = state.catalog();
    let outcome = match probe::probe_provider_with_api_key(
        Catalog::clone(&catalog),
        &requested_provider,
        body.api_key,
        CREDENTIAL_TEST_TIMEOUT,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(ApiKeyProbeError::UnknownProvider(_)) => {
            return ApiError::not_found(format!("Provider not found: {requested_provider}"))
                .into_response();
        }
        Err(err @ (ApiKeyProbeError::NoApiKeyPath(_) | ApiKeyProbeError::NoProbeModel(_))) => {
            return ApiError::bad_request(err.to_string()).into_response();
        }
        Err(ApiKeyProbeError::Setup(err)) => {
            error!(provider = %requested_provider, error = ?err, "Failed to create LLM client for provider credential validation");
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to create LLM client: {err}"),
            )
            .into_response();
        }
    };
    match outcome.status {
        ModelTestStatus::Ok => (
            StatusCode::OK,
            Json(ProviderCredentialTestResponse { ok: true }),
        )
            .into_response(),
        ModelTestStatus::Error => {
            let message = outcome
                .error_message
                .unwrap_or_else(|| "provider credential validation failed".to_string());
            ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, redact_string(&message)).into_response()
        }
    }
}

async fn test_providers(_auth: RequiredUser, State(state): State<Arc<AppState>>) -> Response {
    match diagnostics::test_llm_providers(&state).await {
        Ok(report) => (StatusCode::OK, Json(report)).into_response(),
        Err(err) => {
            error!(error = ?err, "Failed to resolve LLM providers for provider test");
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to resolve LLM providers",
            )
            .into_response()
        }
    }
}

fn parse_query_enum<T: FromStr>(value: Option<&str>, label: &str) -> Result<Option<T>, ApiError> {
    value
        .map(|value| {
            T::from_str(value).map_err(|_| {
                ApiError::new(StatusCode::BAD_REQUEST, format!("invalid {label}: {value}"))
            })
        })
        .transpose()
}

async fn test_model(
    _auth: RequiredUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(params): Query<ModelTestParams>,
) -> Response {
    let mode = match parse_query_enum(params.mode.as_deref(), "model test mode") {
        Ok(mode) => mode.unwrap_or(ModelTestMode::Basic),
        Err(error) => return error.into_response(),
    };
    let reasoning_effort = match params.reasoning_effort.as_deref() {
        Some(value) => match value.parse::<ReasoningEffort>() {
            Ok(effort) => Some(effort),
            Err(_) => {
                return ApiError::new(
                    StatusCode::BAD_REQUEST,
                    format!("invalid reasoning effort: {value}"),
                )
                .into_response();
            }
        },
        None => None,
    };
    let llm_result = match state.resolve_llm_client().await {
        Ok(result) => result,
        Err(err) => {
            error!(error = ?err, "Failed to resolve LLM client");
            return ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to resolve LLM client: {err}"),
            )
            .into_response();
        }
    };
    let selector = params
        .provider
        .map_or_else(|| id.clone(), |provider| format!("{provider}/{id}"));
    let mut options = ProbeOptions::new().tools(mode == ModelTestMode::Deep);
    if let Some(effort) = reasoning_effort {
        options = options.reasoning_effort(effort);
    }
    let mut report = llm_result.client.probe(selector, options).await;
    // Model selection and probe findings belong to lithos. Fabro only owns
    // disclosure of provider diagnostics across its HTTP boundary.
    match &mut report.outcome {
        ProbeOutcome::Failed(error) => {
            error.message = redact_string(&error.message);
            error.provider_code = error.provider_code.as_deref().map(redact_string);
            error.raw_data = None;
            error.source_message = None;
        }
        ProbeOutcome::Incorrect { detail } => *detail = redact_string(detail),
        _ => {}
    }
    Json(report).into_response()
}
