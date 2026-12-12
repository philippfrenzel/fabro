//! `GET /api/v1/acp-agents` reports the shared ACP agent detection for the
//! server's own `PATH`. These tests hand the router a fixture `PATH` through
//! the app state's environment lookup, so nothing here depends on, or changes,
//! the agents installed on the machine running the tests.

use std::ffi::OsStr;
use std::sync::atomic::AtomicUsize;

use fabro_util::acp_agents;

use super::*;

const AGENT_KEYS: [&str; 5] = [
    "acp_command",
    "install_hint",
    "installed",
    "login_hint",
    "name",
];

/// Stage an empty executable file named `name` in `dir`.
fn stage_executable(dir: &Path, name: &str) {
    let path = dir.join(name);
    std::fs::write(&path, b"").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Build a router whose server process sees `path_var` as its `PATH`.
fn app_with_path(path_var: Option<String>) -> Router {
    let state = test_app_state_with_env_lookup(
        default_test_server_settings(),
        RunLayer::default(),
        5,
        move |name| (name == EnvVars::PATH).then(|| path_var.clone()).flatten(),
    );
    build_test_router(state)
}

fn acp_agents_request() -> Request<Body> {
    Request::builder()
        .method("GET")
        .uri(api("/acp-agents"))
        .body(Body::empty())
        .unwrap()
}

async fn list_acp_agents_json(app: &Router) -> serde_json::Value {
    let response = app.clone().oneshot(acp_agents_request()).await.unwrap();
    response_json!(response, StatusCode::OK).await
}

fn installed_flags(body: &serde_json::Value) -> Vec<bool> {
    body["data"]
        .as_array()
        .expect("data should be an array")
        .iter()
        .map(|agent| agent["installed"].as_bool().expect("installed is a bool"))
        .collect()
}

#[tokio::test]
async fn list_acp_agents_reports_the_catalogue_in_order_for_a_mixed_path() {
    let dir = tempfile::tempdir().unwrap();
    stage_executable(dir.path(), "claude-agent-acp");
    stage_executable(dir.path(), "gemini");
    let path_var = dir.path().to_str().unwrap().to_string();
    let app = app_with_path(Some(path_var));

    let body = list_acp_agents_json(&app).await;

    assert_eq!(
        body,
        json!({
            "data": [
                {
                    "name": "Claude Code",
                    "acp_command": "claude-agent-acp",
                    "installed": true,
                    "install_hint":
                        "install with `npm install -g @agentclientprotocol/claude-agent-acp`",
                    "login_hint": "sign in with `claude auth login`",
                },
                {
                    "name": "OpenAI Codex",
                    "acp_command": "codex-acp",
                    "installed": false,
                    "install_hint": "install with `npm install -g @agentclientprotocol/codex-acp`",
                    "login_hint": "sign in with `codex login`",
                },
                {
                    "name": "Google Antigravity",
                    "acp_command": "agy acp",
                    "installed": false,
                    "install_hint": "install the Antigravity CLI (agy 1.5.0 or later)",
                    "login_hint": "sign in with `agy acp --login`",
                },
                {
                    "name": "Gemini CLI",
                    "acp_command": "gemini --acp",
                    "installed": true,
                    "install_hint": "install with `npm install -g @google/gemini-cli`",
                    "login_hint": "run `gemini` and choose \"Login with Google\"",
                },
            ]
        })
    );
}

#[tokio::test]
async fn list_acp_agents_agrees_with_the_shared_detector_on_the_same_path() {
    let dir = tempfile::tempdir().unwrap();
    stage_executable(dir.path(), "codex-acp");
    stage_executable(dir.path(), "agy");
    let path_var = dir.path().to_str().unwrap().to_string();
    let app = app_with_path(Some(path_var.clone()));

    let body = list_acp_agents_json(&app).await;

    let detected: Vec<bool> = acp_agents::detect_acp_agents(Some(OsStr::new(&path_var)))
        .iter()
        .map(acp_agents::AcpAgentDetection::installed)
        .collect();
    assert_eq!(installed_flags(&body), detected);
    assert_eq!(detected, vec![false, true, true, false]);
}

#[tokio::test]
async fn list_acp_agents_exposes_only_the_documented_fields_and_no_host_path() {
    let dir = tempfile::tempdir().unwrap();
    stage_executable(dir.path(), "claude-agent-acp");
    let path_var = dir.path().to_str().unwrap().to_string();
    let app = app_with_path(Some(path_var.clone()));

    let body = list_acp_agents_json(&app).await;

    for agent in body["data"].as_array().unwrap() {
        let mut keys: Vec<&str> = agent
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, AGENT_KEYS);
    }
    assert!(
        !body.to_string().contains(&path_var),
        "the response must not reveal where the executable was found: {body}"
    );
}

#[tokio::test]
async fn list_acp_agents_returns_four_missing_agents_when_none_is_installed() {
    let dir = tempfile::tempdir().unwrap();
    let app = app_with_path(Some(dir.path().to_str().unwrap().to_string()));

    let body = list_acp_agents_json(&app).await;

    assert_eq!(installed_flags(&body), vec![false; 4]);
}

#[tokio::test]
async fn list_acp_agents_returns_four_missing_agents_without_a_path() {
    let app = app_with_path(None);

    let body = list_acp_agents_json(&app).await;

    assert_eq!(installed_flags(&body), vec![false; 4]);
}

#[tokio::test]
async fn list_acp_agents_returns_four_missing_agents_for_an_empty_path() {
    let app = app_with_path(Some(String::new()));

    let body = list_acp_agents_json(&app).await;

    assert_eq!(installed_flags(&body), vec![false; 4]);
}

#[tokio::test]
async fn list_acp_agents_searches_the_directories_beside_empty_path_segments() {
    let dir = tempfile::tempdir().unwrap();
    stage_executable(dir.path(), "codex-acp");
    let app = app_with_path(Some(format!(":{}:", dir.path().to_str().unwrap())));

    let body = list_acp_agents_json(&app).await;

    assert_eq!(installed_flags(&body), vec![false, true, false, false]);
}

#[tokio::test]
async fn list_acp_agents_recomputes_status_on_each_request() {
    let dir = tempfile::tempdir().unwrap();
    let app = app_with_path(Some(dir.path().to_str().unwrap().to_string()));

    let before = list_acp_agents_json(&app).await;
    stage_executable(dir.path(), "codex-acp");
    let after = list_acp_agents_json(&app).await;

    assert_eq!(installed_flags(&before), vec![false; 4]);
    assert_eq!(installed_flags(&after), vec![false, true, false, false]);
}

#[tokio::test]
async fn list_acp_agents_requires_user_auth() {
    let app = build_router(test_app_state(), test_auth_mode());

    let response = app.oneshot(acp_agents_request()).await.unwrap();

    assert_status!(response, StatusCode::UNAUTHORIZED).await;
}

/// A request for the agent list carrying `bearer`, in demo mode when `demo`.
fn bearer_acp_agents_request(bearer: &str, demo: bool) -> Request<Body> {
    let mut request = bearer_request(Method::GET, "/acp-agents", bearer, Body::empty());
    if demo {
        request
            .headers_mut()
            .insert("X-Fabro-Demo", "1".parse().unwrap());
    }
    request
}

#[tokio::test]
async fn list_acp_agents_returns_the_catalogue_to_an_authenticated_user() {
    let (_state, app) = jwt_auth_app();

    let response = app
        .oneshot(bearer_acp_agents_request(&issue_test_user_jwt(), false))
        .await
        .unwrap();

    let body = response_json!(response, StatusCode::OK).await;
    assert_eq!(installed_flags(&body).len(), 4);
}

#[tokio::test]
async fn demo_list_acp_agents_is_unavailable_to_an_authenticated_user() {
    let (_state, app) = jwt_auth_app();

    let response = app
        .oneshot(bearer_acp_agents_request(&issue_test_user_jwt(), true))
        .await
        .unwrap();

    assert_status!(response, StatusCode::NOT_IMPLEMENTED).await;
}

#[tokio::test]
async fn demo_list_acp_agents_requires_user_auth() {
    let app = build_router(test_app_state(), test_auth_mode());

    let response = app.oneshot(demo_acp_agents_request()).await.unwrap();

    assert_status!(response, StatusCode::UNAUTHORIZED).await;
}

#[tokio::test]
async fn list_acp_agents_rejects_worker_tokens() {
    let (_state, app) = jwt_auth_app();
    let run_id = create_run_with_bearer(&app, &issue_test_user_jwt()).await;
    let worker = issue_test_worker_token(&run_id);
    let run_tools_worker = issue_test_run_tools_worker_token(&run_id);

    // The token is a valid worker credential: its own run accepts it.
    let response = app
        .clone()
        .oneshot(bearer_request(
            Method::GET,
            &format!("/runs/{run_id}/state"),
            &worker,
            Body::empty(),
        ))
        .await
        .unwrap();
    assert_status!(response, StatusCode::OK).await;

    for bearer in [&worker, &run_tools_worker] {
        for demo in [false, true] {
            let response = app
                .clone()
                .oneshot(bearer_acp_agents_request(bearer, demo))
                .await
                .unwrap();
            // `RequiredUser` answers every non-user principal with 401.
            assert_status!(response, StatusCode::UNAUTHORIZED).await;
        }
    }
}

/// With the web UI disabled the demo header selects nothing: the request
/// reaches the live route, which still authenticates it.
#[tokio::test]
async fn demo_header_does_not_bypass_auth_when_web_is_disabled() {
    let app = build_router_with_options(jwt_auth_state(), &jwt_auth_mode(), RouterOptions {
        web_enabled: false,
        ..RouterOptions::default()
    });

    let anonymous = app
        .clone()
        .oneshot(demo_acp_agents_request())
        .await
        .unwrap();
    assert_status!(anonymous, StatusCode::UNAUTHORIZED).await;

    let authenticated = app
        .oneshot(bearer_acp_agents_request(&issue_test_user_jwt(), true))
        .await
        .unwrap();
    let body = response_json!(authenticated, StatusCode::OK).await;
    assert_eq!(installed_flags(&body).len(), 4);
}

/// Build a router that counts how often the server reads its `PATH`.
///
/// The fixture `PATH` holds an installed agent, so a handler that probed the
/// host would have something to find.
fn app_counting_path_lookups() -> (Router, StdArc<AtomicUsize>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    stage_executable(dir.path(), "claude-agent-acp");
    let path_var = dir.path().to_str().unwrap().to_string();
    let lookups = StdArc::new(AtomicUsize::new(0));
    let counter = StdArc::clone(&lookups);
    let state = test_app_state_with_env_lookup(
        default_test_server_settings(),
        RunLayer::default(),
        5,
        move |name| {
            if name != EnvVars::PATH {
                return None;
            }
            counter.fetch_add(1, Ordering::SeqCst);
            Some(path_var.clone())
        },
    );
    (build_test_router(state), lookups, dir)
}

fn demo_acp_agents_request() -> Request<Body> {
    Request::builder()
        .method("GET")
        .uri(api("/acp-agents"))
        .header("X-Fabro-Demo", "1")
        .body(Body::empty())
        .unwrap()
}

#[tokio::test]
async fn list_acp_agents_reads_the_server_path_once_per_request() {
    let (app, lookups, _dir) = app_counting_path_lookups();

    let body = list_acp_agents_json(&app).await;

    assert_eq!(installed_flags(&body), vec![true, false, false, false]);
    assert_eq!(lookups.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn demo_list_acp_agents_is_unavailable_and_never_probes_the_host() {
    let (app, lookups, _dir) = app_counting_path_lookups();

    let response = app.oneshot(demo_acp_agents_request()).await.unwrap();

    assert!(
        response.headers().contains_key("x-request-id"),
        "the 501 response documents an x-request-id header"
    );
    let body = response_json!(response, StatusCode::NOT_IMPLEMENTED).await;
    assert_eq!(
        body["errors"][0]["detail"],
        "Host installation status is unavailable in demo mode."
    );
    assert!(
        body.get("data").is_none(),
        "demo must not report agents: {body}"
    );
    assert_eq!(
        lookups.load(Ordering::SeqCst),
        0,
        "demo mode must not read the server PATH"
    );
}
