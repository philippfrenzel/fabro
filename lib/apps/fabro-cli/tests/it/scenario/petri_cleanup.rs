//! The mandatory workspace cleanup through a real server and its worker: a
//! run of a project hides what a finished run of it left behind, blocks on
//! what it cannot prove stale, and runs again once that is cleared up.

#![expect(
    clippy::disallowed_methods,
    reason = "these scenarios start a real server subprocess and build a repository with git"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

use fabro_test::test_context;

use super::petri::{
    RunningServer, cli, run_detached, run_json, wait_for_status, wait_for_success,
    write_petri_workflow,
};

/// One node that works only when no plan is in sight, then writes its own.
const PLAN_DOT: &str = "digraph Plan {\n  graph [goal=\"Plan the work\", default_max_retries=0]\n  \
                        start [shape=Mdiamond]\n  exit [shape=Msquare]\n  plan \
                        [shape=parallelogram, goal_gate=true, script=\"test ! -e tasks/plan.md && \
                        mkdir -p tasks && echo plan > tasks/plan.md\"]\n  start -> plan -> \
                        exit\n}\n";

fn git(repository: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .current_dir(repository)
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The project: a repository holding the workflow, the target of every run.
fn project(context: &fabro_test::TestContext) -> PathBuf {
    let folder = write_petri_workflow(context, PLAN_DOT);
    git(&folder, &["init", "-q", "-b", "main"]);
    git(&folder, &["add", "-A"]);
    git(&folder, &["commit", "-q", "-m", "initial"]);
    folder
}

/// Commit `content` as the project's plan.
fn commit_plan(folder: &Path, content: &str) {
    std::fs::create_dir_all(folder.join("tasks")).expect("the directory creates");
    std::fs::write(folder.join("tasks/plan.md"), content).expect("the plan writes");
    git(folder, &["add", "-A"]);
    git(folder, &["commit", "-q", "-m", "plan"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_later_run_hides_a_finished_plan_and_blocks_on_a_changed_one() {
    let context = test_context!();
    let server = RunningServer::start().await;
    let folder = project(&context);

    let first = run_detached(&context, &server, &folder);
    wait_for_success(&server, &first).await;

    // The first run's plan reaches the project, as a merge would bring it.
    commit_plan(&folder, "plan\n");
    let second = run_detached(&context, &server, &folder);
    wait_for_success(&server, &second).await;

    commit_plan(&folder, "edited by hand\n");
    let blocked = run_detached(&context, &server, &folder);
    let status = wait_for_status(&server, &blocked, &["succeeded", "failed"]).await;
    assert_eq!(status, "failed");
    let state = run_json(&server, &format!("runs/{blocked}/state"))
        .await
        .to_string();
    assert!(
        state.contains("workspace cleanup blocked the run"),
        "{state}"
    );
    assert!(state.contains("content_changed"), "{state}");
    let events = cli(&context, &server, &["events", "--pretty", &blocked]);
    let events = String::from_utf8_lossy(&events.stdout);
    assert!(
        events.contains("start  workspace cleanup blocked the run"),
        "the stage names the reason: {events}"
    );

    git(&folder, &["rm", "-q", "tasks/plan.md"]);
    git(&folder, &["commit", "-q", "-m", "drop the plan"]);
    let again = run_detached(&context, &server, &folder);
    wait_for_success(&server, &again).await;
    server.shutdown();
}
