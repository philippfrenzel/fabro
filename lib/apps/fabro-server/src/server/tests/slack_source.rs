//! Every Slack message about a run opens with the repository and the GitHub
//! issue the run belongs to. These tests create runs over the API and send
//! their messages to a local stand-in for Slack's Web API.

use axum::extract::Path as UrlPath;
use axum::routing::post;
use axum::{Json, Router};
use fabro_types::{InterviewOption, PendingInterviewRecord, RunProjection};
use serde_json::Value;

use super::*;

const NOTIFYING_WORKFLOW: &str = r##"
_version = 1

[run.notifications.runs]
enabled = true
provider = "slack"
events = ["run.started", "run.completed", "run.failed"]

[run.notifications.runs.slack]
channel = "#runs"
"##;

/// A local Slack Web API: accepts every call and keeps `(method, body)`.
struct FakeSlack {
    service: SlackService,
    calls:   StdArc<StdMutex<Vec<(String, Value)>>>,
}

impl FakeSlack {
    async fn start() -> Self {
        let calls = StdArc::new(StdMutex::new(Vec::new()));
        let recorded = StdArc::clone(&calls);
        let app = Router::new().route(
            "/{method}",
            post(
                move |UrlPath(method): UrlPath<String>, Json(body): Json<Value>| async move {
                    let mut calls = recorded.lock().unwrap();
                    calls.push((method, body));
                    Json(json!({ "ok": true, "channel": "C1", "ts": calls.len().to_string() }))
                },
            ),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let mut service = SlackService::new("xoxb-test".into(), "xapp-test".into(), None);
        service.client = SlackClient::with_api_base_and_http(
            "xoxb-test".into(),
            base,
            fabro_http::test_http_client().unwrap(),
        );
        Self { service, calls }
    }

    /// The calls since the last look.
    fn take(&self) -> Vec<(String, Value)> {
        std::mem::take(&mut *self.calls.lock().unwrap())
    }

    /// Send the lifecycle notification a run's `transition` record causes.
    async fn notify(&self, state: &AppState, run_id: RunId, transition: RunLifecycleKind) {
        let details = slack_lifecycle_details(&RunLifecycleRecord::new(transition)).unwrap();
        self.service
            .handle_lifecycle(state, run_id, &details, Some(&run_url(run_id)))
            .await;
    }

    async fn ask(&self, run_id: RunId, projection: &RunProjection) {
        self.service
            .send_question(
                "#reviews",
                run_id,
                "q-1",
                projection,
                Some(&run_url(run_id)),
            )
            .await;
    }
}

fn run_url(run_id: RunId) -> String {
    format!("https://fabro.test/runs/{run_id}")
}

fn header(body: &Value) -> &str {
    body["blocks"][0]["text"]["text"].as_str().unwrap()
}

fn expected_header(repo: &str, issue: &str) -> String {
    format!("*Repository:* <https://github.com/{repo}|{repo}>  ·  *Issue:* {issue}")
}

async fn create_source_run(
    state: &AppState,
    app: &Router,
    repo: &str,
    labels: Value,
    parent_id: Option<RunId>,
) -> RunId {
    let workflow_version_id =
        store_workflow_version(state, MINIMAL_DOT, Some(NOTIFYING_WORKFLOW)).await;
    let mut intent = json!({
        "workflow_version_id": workflow_version_id,
        "target": { "kind": "git", "repo": repo, "branch": "main" },
        "args": { "labels": labels },
    });
    if let Some(parent_id) = parent_id {
        intent["parent_id"] = json!(parent_id);
    }
    let body = post_run_intent(app, intent).await;
    body["id"].as_str().unwrap().parse().unwrap()
}

fn issue_labels(repo: &str, number: u64, title: &str) -> Value {
    json!({
        "github.issue.url": format!("https://github.com/{repo}/issues/{number}"),
        "github.issue.title": title,
    })
}

/// The run's stored projection, waiting at a human gate.
async fn projection_with_question(state: &AppState, run_id: RunId) -> RunProjection {
    let mut projection = RunProjection::clone(&state.load_run_projection(&run_id).await.unwrap());
    projection
        .pending_interviews
        .insert("q-1".to_string(), PendingInterviewRecord {
            question:   InterviewQuestionRecord {
                id:              "q-1".to_string(),
                text:            "Approve the plan?".to_string(),
                stage:           "approve@1".to_string(),
                question_type:   QuestionType::MultipleChoice,
                options:         vec![InterviewOption {
                    key:         "A".to_string(),
                    label:       "Approve".to_string(),
                    description: None,
                    preview:     None,
                }],
                allow_freeform:  false,
                timeout_seconds: None,
                context_display: None,
                review_target:   None,
            },
            started_at: Utc::now(),
        });
    projection
}

#[tokio::test]
async fn messages_of_two_runs_with_the_same_issue_number_name_their_own_source() {
    let state = test_app_state();
    let app = build_test_router(StdArc::clone(&state));
    let slack = FakeSlack::start().await;

    let mut runs = Vec::new();
    for (repo, title) in [
        ("acme/widgets", "Add export validation"),
        ("acme/gadgets", "Fix the login"),
    ] {
        let labels = issue_labels(repo, 42, title);
        let run_id = create_source_run(&state, &app, repo, labels, None).await;
        let issue = format!("<https://github.com/{repo}/issues/42|#42 – {title}>");
        runs.push((run_id, expected_header(repo, &issue)));
    }
    let (first, second) = (&runs[0], &runs[1]);

    // Both runs ask before either is answered.
    let first_projection = projection_with_question(&state, first.0).await;
    let second_projection = projection_with_question(&state, second.0).await;
    tokio::join!(
        slack.ask(first.0, &first_projection),
        slack.ask(second.0, &second_projection),
    );
    let asked = slack.take();
    assert_eq!(asked.len(), 2);

    for (run_id, expected) in &runs {
        let (method, question) = asked
            .iter()
            .find(|(_, body)| body.to_string().contains(&run_url(*run_id)))
            .unwrap();
        assert_eq!(method, "chat.postMessage");
        assert_eq!(header(question), expected);
        let blocks = question["blocks"].as_array().unwrap();
        assert!(blocks[1].to_string().contains("Approve the plan?"));
        assert_eq!(blocks.last().unwrap()["type"], "actions");

        slack
            .service
            .finish_interview(*run_id, "q-1", "Approve the plan?", "Approve")
            .await;
        let answered = slack.take();
        assert_eq!(answered[0].0, "chat.update");
        assert_eq!(header(&answered[0].1), expected);

        for transition in [
            RunLifecycleKind::Running,
            RunLifecycleKind::Succeeded,
            RunLifecycleKind::Failed,
        ] {
            slack.notify(&state, *run_id, transition).await;
            let sent = slack.take();
            assert_eq!(sent.len(), 1, "{transition:?}");
            assert_eq!(header(&sent[0].1), expected, "{transition:?}");
            assert!(sent[0].1.to_string().contains(&run_url(*run_id)));
        }
    }
}

#[tokio::test]
async fn a_run_without_an_issue_says_so_and_links_none() {
    let state = test_app_state();
    let app = build_test_router(StdArc::clone(&state));
    let slack = FakeSlack::start().await;

    // A bare number is not enough to name an issue.
    for labels in [json!({}), json!({ "github.issue.url": "42" })] {
        let run_id = create_source_run(&state, &app, "acme/widgets", labels, None).await;
        slack
            .notify(&state, run_id, RunLifecycleKind::Running)
            .await;
        let sent = slack.take();
        assert_eq!(
            header(&sent[0].1),
            expected_header("acme/widgets", "_not linked_")
        );
        assert!(!sent[0].1.to_string().contains("/issues/"));
    }
}

#[tokio::test]
async fn a_retried_run_keeps_the_issue_and_links_itself() {
    let state = test_app_state();
    let app = build_test_router(StdArc::clone(&state));
    let slack = FakeSlack::start().await;
    let labels = issue_labels("acme/widgets", 42, "Add export validation");
    let source = create_source_run(&state, &app, "acme/widgets", labels, None).await;
    for (transition, status) in [
        (RunLifecycleKind::Runnable, RunStatus::Runnable),
        (RunLifecycleKind::Starting, RunStatus::Starting),
        (RunLifecycleKind::Running, RunStatus::Running),
        (RunLifecycleKind::Failed, RunStatus::Failed {
            reason: FailureReason::WorkflowError,
        }),
    ] {
        let record = run_records::transition(transition, status);
        run_records::lifecycle(&state, source, record)
            .await
            .unwrap();
    }

    let response = app
        .oneshot(json_request(
            Method::POST,
            &format!("/runs/{source}/retry"),
            &json!({}),
        ))
        .await
        .unwrap();
    let body = response_json!(response, StatusCode::CREATED).await;
    let retried: RunId = body["id"].as_str().unwrap().parse().unwrap();
    assert_ne!(retried, source);

    slack
        .notify(&state, retried, RunLifecycleKind::Running)
        .await;
    let sent = slack.take();
    assert_eq!(
        header(&sent[0].1),
        expected_header(
            "acme/widgets",
            "<https://github.com/acme/widgets/issues/42|#42 – Add export validation>"
        )
    );
    assert!(sent[0].1.to_string().contains(&run_url(retried)));
    assert!(!sent[0].1.to_string().contains(&source.to_string()));
}

#[tokio::test]
async fn a_child_run_carries_its_parents_issue() {
    let state = test_app_state();
    let app = build_test_router(StdArc::clone(&state));
    let labels = issue_labels("acme/widgets", 42, "Add export validation");
    let parent = create_source_run(&state, &app, "acme/widgets", labels, None).await;
    let child = create_source_run(&state, &app, "acme/gadgets", json!({}), Some(parent)).await;

    let projection = state.load_run_projection(&child).await.unwrap();
    let source = RunSource::from_spec(&projection.spec);
    assert_eq!(source.repository.unwrap().to_string(), "acme/gadgets");
    assert_eq!(
        source.issue.unwrap().url(),
        "https://github.com/acme/widgets/issues/42"
    );
}
