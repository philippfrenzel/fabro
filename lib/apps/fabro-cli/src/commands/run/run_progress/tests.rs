#![expect(
    clippy::disallowed_types,
    reason = "capture the synchronous progress renderer's output in memory"
)]

use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use fabro_types::{
    DirtyStatus, ForkSourceRef, GitContext, GitRunTarget, RunStreamItemKind, StageOutcome,
    fixtures, test_support,
};
use fabro_util::terminal::Styles;
use serde_json::{Value, json};

use super::stage_display::ToolCallStatus;
use super::*;
use crate::commands::run::acp_observer::tests::{acp_item, finished, message, step, text_chunk};
use crate::commands::run::petri_stream::{self, PrettyState};

#[derive(Clone, Default)]
struct Output(Arc<Mutex<Vec<u8>>>);

impl Write for Output {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Output {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

fn visit(seq: u64, event: &str, derived: Value) -> RunStreamItem {
    let mut derived = derived;
    derived["event"] = json!(event);
    RunStreamItem {
        run_id:      fixtures::RUN_1,
        stream_seq:  seq,
        kind:        RunStreamItemKind::Petri,
        id:          seq.to_string(),
        recorded_at: 1_789_706_579_000 + seq * 1000,
        item:        json!({
            "origin": "derived",
            "context": {"invocation": 0, "execution": 0},
            "subject": {
                "node": {"id": 2, "name": "work", "kind": "attractor/x",
                    "meta": {"label": "work", "kind": "agent"}},
                "firing": 2, "visit": 1, "attempt": 1,
                "generation": 0, "branch": {"role": "none"}
            },
            "derived": derived
        }),
    }
}

fn completed(status: &str, executed: bool) -> RunStreamItem {
    visit(
        4,
        "visit.completed",
        json!({
            "outcome": {"status": status},
            "executed": executed,
            "attempts": 1
        }),
    )
}

#[test]
fn progress_and_events_present_stage_outcomes_consistently() {
    let mut cases = Vec::new();
    for (status, executed) in [
        ("skipped", true),
        ("success", false),
        ("success", true),
        ("partial_success", true),
        ("failure", true),
        ("cancelled", true),
        ("unrecognized", true),
    ] {
        let started = visit(1, "visit.started", json!({}));
        let completed = completed(status, executed);
        let raw_before = petri_stream::raw_line(&completed).unwrap();
        let mut progress = Vec::new();
        for verbose in [false, true] {
            let output = Output::default();
            let renderer = ProgressRenderer::new_plain(Box::new(output.clone()), false);
            let mut ui = ProgressUI::with_renderer(renderer, verbose);
            ui.handle_stream_item(&started);
            ui.handle_stream_item(&completed);
            assert!(ui.stage.active_stages.is_empty());
            ui.finish();
            progress.push(output.text());
        }
        let mut state = PrettyState::default();
        let styles = Styles::new(false);
        petri_stream::format_pretty(&started, &styles, &mut state);
        let pretty = petri_stream::format_pretty(&completed, &styles, &mut state).unwrap();
        // Presentation must not change the machine-readable event or turn a
        // stage outcome into the run's terminal result.
        assert_eq!(petri_stream::raw_line(&completed).unwrap(), raw_before);
        assert_eq!(petri_stream::exit_code_of(&completed), None);
        cases.push(json!({
            "status": status, "executed": executed,
            "progress": progress[0], "verbose_progress": progress[1], "events": pretty
        }));
    }
    insta::assert_snapshot!(serde_json::to_string_pretty(&cases).unwrap(), @r#"
    [
      {
        "status": "skipped",
        "executed": true,
        "progress": "    ⊘ work  skipped  3s\n",
        "verbose_progress": "    ⊘ work  skipped  3s\n",
        "events": "04:43:03 ⊘ work  skipped"
      },
      {
        "status": "success",
        "executed": false,
        "progress": "    ⊘ work  skipped  3s\n",
        "verbose_progress": "    ⊘ work  skipped  3s\n",
        "events": "04:43:03 ⊘ work  skipped"
      },
      {
        "status": "success",
        "executed": true,
        "progress": "    ✓ work  3s\n",
        "verbose_progress": "    ✓ work  3s\n",
        "events": "04:43:03 ✓ work  3s"
      },
      {
        "status": "partial_success",
        "executed": true,
        "progress": "    ✓ work  partial  3s\n",
        "verbose_progress": "    ✓ work  partial  3s\n",
        "events": "04:43:03 ✓ work  partial  3s"
      },
      {
        "status": "failure",
        "executed": true,
        "progress": "    ✗ work\n    Error: failure\n",
        "verbose_progress": "    ✗ work\n    Error: failure\n",
        "events": "04:43:03 ✗ work  failure"
      },
      {
        "status": "cancelled",
        "executed": true,
        "progress": "    ✗ work  3s\n",
        "verbose_progress": "    ✗ work  3s\n",
        "events": "04:43:03 ✗ work  cancelled"
      },
      {
        "status": "unrecognized",
        "executed": true,
        "progress": "    ✗ work\n    Error: unrecognized\n",
        "verbose_progress": "    ✗ work\n    Error: unrecognized\n",
        "events": "04:43:03 ✗ work  unrecognized"
      }
    ]
    "#);
}

/// The engine writes a failure and a partial success as `{tag: detail}`, not
/// as a plain string: the reason is shown, never a placeholder.
#[test]
fn a_status_with_a_detail_shows_its_reason_in_progress_and_events() {
    let failure = json!({"failure": {"message": "exit code 1", "class": "x"}});
    for (status, progress, events) in [
        (
            failure.clone(),
            "    ✗ work\n    Error: exit code 1\n",
            "04:43:03 ✗ work  exit code 1",
        ),
        (
            json!({"partial_success": {"underlying": failure}}),
            "    ✓ work  partial  3s\n",
            "04:43:03 ✓ work  partial  3s",
        ),
    ] {
        let started = visit(1, "visit.started", json!({}));
        let completed = visit(
            4,
            "visit.completed",
            json!({"outcome": {"status": status}, "executed": true, "attempts": 1}),
        );
        let output = Output::default();
        let renderer = ProgressRenderer::new_plain(Box::new(output.clone()), false);
        let mut ui = ProgressUI::with_renderer(renderer, false);
        ui.handle_stream_item(&started);
        ui.handle_stream_item(&completed);
        ui.finish();
        assert_eq!(output.text(), progress);

        let mut state = PrettyState::default();
        let styles = Styles::new(false);
        petri_stream::format_pretty(&started, &styles, &mut state);
        assert_eq!(
            petri_stream::format_pretty(&completed, &styles, &mut state).as_deref(),
            Some(events)
        );
    }
}

/// A branch's status is written the same way.
#[test]
fn a_branch_status_with_a_detail_is_named_and_not_a_placeholder() {
    let branch = |status: Value| {
        visit(
            4,
            "branch.completed",
            json!({"result": {"node": {"name": "a"}, "status": status}}),
        )
    };
    let render = |item: &RunStreamItem| {
        petri_stream::format_pretty(item, &Styles::new(false), &mut PrettyState::default())
            .expect("a branch line")
    };
    let failed = branch(json!({"failure": {"message": "boom", "class": "x"}}));
    let partial = branch(json!({"partial_success": {"underlying": null}}));

    assert!(render(&failed).contains("branch a  failure"));
    assert!(render(&partial).contains("branch a  partial_success"));
    assert!(matches!(
        petri::progress_events(&partial, &mut PetriProgressState::default()).as_slice(),
        [ProgressEvent::ParallelBranchCompleted {
            status: StageOutcome::PartiallySucceeded,
            ..
        }]
    ));
}

#[test]
fn skipped_stage_finishes_terminal_progress_with_a_neutral_label() {
    for (status, executed) in [("skipped", true), ("success", false)] {
        for verbose in [false, true] {
            let renderer = ProgressRenderer::new_tty();
            renderer.hide();
            let mut ui = ProgressUI::with_renderer(renderer, verbose);
            ui.handle_stream_item(&visit(1, "visit.started", json!({})));
            let bar = ui.stage.active_stages["work"].spinner.clone();
            ui.handle_stream_item(&completed(status, executed));
            assert_eq!(console::strip_ansi_codes(&bar.message()), "⊘ work");
            assert_eq!(console::strip_ansi_codes(&bar.prefix()), "skipped  3s");
            assert!(bar.is_finished());
            assert!(ui.stage.active_stages.is_empty());
            ui.finish();
        }
    }
}

#[test]
fn skipped_stage_is_dim_in_both_renderers_and_visible_in_plain_replay_without_a_start() {
    let completed = completed("skipped", true);
    let output = Output::default();
    let renderer = ProgressRenderer::new_plain(Box::new(output.clone()), true);
    let mut ui = ProgressUI::with_renderer(renderer, false);
    ui.handle_stream_item(&completed);
    ui.finish();
    let progress = output.text();
    let pretty =
        petri_stream::format_pretty(&completed, &Styles::new(true), &mut PrettyState::default())
            .unwrap();
    for text in [&progress, &pretty] {
        assert!(text.contains("\u{1b}[2m⊘\u{1b}[0m"), "{text:?}");
        assert!(text.contains("\u{1b}[2mskipped\u{1b}[0m"), "{text:?}");
        assert!(!text.contains('✗'), "{text:?}");
    }
    assert_eq!(
        console::strip_ansi_codes(&progress),
        "    ⊘ work  skipped  0ms\n"
    );
}

fn branch_record(base_sha: Option<&str>) -> RunStreamItem {
    RunStreamItem {
        run_id:      fixtures::RUN_1,
        stream_seq:  2,
        kind:        RunStreamItemKind::Platform,
        id:          "2".to_string(),
        recorded_at: 1_789_706_579_000,
        item:        json!({"record": {
            "kind": "run.branch",
            "run_branch": format!("fabro/run/{}", fixtures::RUN_1),
            "base_sha": base_sha
        }}),
    }
}

fn source_spec() -> RunSpec {
    RunSpec {
        git: Some(GitContext {
            origin_url: String::new(),
            branch:     "main".to_string(),
            // The branch-point record, not this creation-time observation,
            // supplies the SHA displayed next to the source branch.
            sha:        Some("1111111111111111111111111111111111111111".to_string()),
            dirty:      DirtyStatus::Clean,
        }),
        ..test_support::test_run_spec()
    }
}

fn render_base(spec: &RunSpec, base_sha: Option<&str>, verbose: bool) -> String {
    let output = Output::default();
    let renderer = ProgressRenderer::new_plain(Box::new(output.clone()), false);
    let mut ui = ProgressUI::with_renderer(renderer, verbose).with_source_spec(spec);
    let record = branch_record(base_sha);
    let raw = petri_stream::raw_line(&record).unwrap();
    ui.handle_stream_item(&record);
    ui.finish();
    assert_eq!(petri_stream::raw_line(&record).unwrap(), raw);
    output.text()
}

#[test]
fn base_header_uses_saved_source_branch_and_recorded_base_commit() {
    let spec = source_spec();
    for verbose in [false, true] {
        insta::allow_duplicates! {
            insta::assert_snapshot!(render_base(&spec, Some("abcdef0123456789"), verbose), @"    Base: main (abcdef012345)");
        }
        assert_eq!(render_base(&spec, None, verbose), "");
    }
}

#[test]
fn base_header_uses_only_the_commit_when_source_branch_is_unknown_or_ambiguous() {
    let mut absent = source_spec();
    absent.git = None;
    let mut empty = source_spec();
    empty.git.as_mut().unwrap().branch = "  ".to_string();
    let mut fork = source_spec();
    fork.fork_source_ref = Some(ForkSourceRef {
        source_run_id:  fixtures::RUN_2,
        checkpoint_sha: "abcdef0123456789".to_string(),
    });
    let mut tag = source_spec();
    tag.target = Some(RunTarget::Git(GitRunTarget {
        repo:   "acme/widgets".to_string(),
        branch: "main".to_string(),
        tag:    Some("v1".to_string()),
        sha:    None,
    }));
    for spec in [absent, empty, fork, tag] {
        for verbose in [false, true] {
            insta::allow_duplicates! {
                insta::assert_snapshot!(render_base(&spec, Some("abcdef0123456789"), verbose), @"    Base: abcdef012345");
            }
        }
    }
}

const ACP_STAGE: (u64, u64) = (0, 2);

/// One ACP attempt as Petri records it: a message, a thought, a tool call
/// that fails, a plan, live usage, closing words and the terminal metrics.
fn acp_attempt() -> Vec<RunStreamItem> {
    vec![
        visit(1, "visit.started", json!({})),
        step(2, ACP_STAGE, 1, "step.started"),
        acp_item(3, ACP_STAGE, 1, "s", 1, &message("I will run ")),
        acp_item(
            4,
            ACP_STAGE,
            1,
            "s",
            2,
            &message("the tests.\nThen report."),
        ),
        acp_item(
            5,
            ACP_STAGE,
            1,
            "s",
            3,
            &text_chunk("agent_thought_chunk", "hidden reasoning"),
        ),
        acp_item(
            6,
            ACP_STAGE,
            1,
            "s",
            4,
            &json!({
                "sessionUpdate": "tool_call", "toolCallId": "t1",
                "title": "Run \u{1b}[31mcargo test\u{1b}[0m", "status": "pending",
            }),
        ),
        acp_item(
            7,
            ACP_STAGE,
            1,
            "s",
            5,
            &json!({
                "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "failed",
            }),
        ),
        acp_item(
            8,
            ACP_STAGE,
            1,
            "s",
            6,
            &json!({
                "sessionUpdate": "plan", "entries": [
                    { "content": "Read the code", "status": "completed" },
                    { "content": "Fix the test", "status": "in_progress" },
                    { "content": "Report" },
                ],
            }),
        ),
        acp_item(
            9,
            ACP_STAGE,
            1,
            "s",
            7,
            &json!({
                "sessionUpdate": "usage_update", "used": 1_500, "size": 200_000,
                "cost": { "amount": 0.25, "currency": "USD" },
            }),
        ),
        acp_item(10, ACP_STAGE, 1, "s", 8, &message("All \u{1b}[2Jdone.")),
        finished(
            11,
            ACP_STAGE,
            1,
            "success",
            &json!({
                "acp.turns": 2,
                "acp.usage": {
                    "tokens": { "input": 1_200, "output": 300, "reasoning": 0,
                                "cache_read": 0, "cache_write": 0 },
                    "cost": { "usd_micros": 250_000, "source": "provider" },
                },
                "acp.context": { "used": 1_500, "size": 200_000 },
            }),
        ),
        visit(
            12,
            "visit.completed",
            json!({
                "outcome": { "status": "success", "metrics": { "custom": {
                    "acp.usage": {
                        "tokens": { "input": 1_200, "output": 300 },
                        "cost": { "usd_micros": 250_000, "source": "provider" },
                    },
                } } },
                "executed": true, "attempts": 1,
            }),
        ),
    ]
}

fn plain_progress(items: &[RunStreamItem], verbose: bool) -> String {
    let output = Output::default();
    let renderer = ProgressRenderer::new_plain(Box::new(output.clone()), false);
    let mut ui = ProgressUI::with_renderer(renderer, verbose);
    for item in items {
        ui.handle_stream_item(item);
    }
    ui.finish();
    output.text()
}

#[test]
fn plain_progress_shows_what_an_acp_agent_reports() {
    let items = acp_attempt();
    insta::assert_snapshot!(plain_progress(&items, false), @r"
          I will run the tests.
          ✗ Run cargo test
          Plan 1/3 · Fix the test
          All done.
          2 turns · 1.2k in / 300 out · $0.25 · context 1.5k / 200.0k (1%)
        ✓ work  $0.25   11s
        ");
    insta::assert_snapshot!(plain_progress(&items, true), @r"
          I will run the tests.
          Then report.
          ✗ Run cargo test
          Plan 1/3 · Fix the test
            [x] Read the code
            [>] Fix the test
            [ ] Report
          All done.
          2 turns · 1.2k in / 300 out · $0.25 · context 1.5k / 200.0k (1%)
        ✓ work  $0.25   11s
        ");
}

#[test]
fn acp_progress_omits_thoughts_and_terminal_escapes() {
    for verbose in [false, true] {
        let text = plain_progress(&acp_attempt(), verbose);
        assert!(!text.contains("hidden reasoning"), "{text}");
        assert!(!text.contains('\u{1b}'), "{text:?}");
    }
}

#[test]
fn terminal_progress_tracks_an_acp_tool_call_and_live_usage() {
    let renderer = ProgressRenderer::new_tty();
    renderer.hide();
    let mut ui = ProgressUI::with_renderer(renderer, true);
    let items = acp_attempt();
    for item in &items[..6] {
        ui.handle_stream_item(item);
    }
    let stage = &ui.stage.active_stages["work"];
    let tool = stage.tool_calls.back().unwrap();
    assert_eq!(tool.tool_call_id, "acp:0:2:s:t1");
    assert_eq!(tool.display_name, "Run cargo test");
    assert!(matches!(tool.status, ToolCallStatus::Running));
    let spinner = stage.spinner.clone();

    for item in &items[6..9] {
        ui.handle_stream_item(item);
    }
    let stage = &ui.stage.active_stages["work"];
    assert!(
        stage
            .tool_calls
            .iter()
            .any(|tool| matches!(tool.status, ToolCallStatus::Failed))
    );
    assert_eq!(
        console::strip_ansi_codes(&spinner.message()),
        "work [$0.25 \u{b7} context 1.5k / 200.0k (1%)]"
    );

    for item in &items[9..] {
        ui.handle_stream_item(item);
    }
    assert!(ui.stage.active_stages.is_empty());
    assert_eq!(
        console::strip_ansi_codes(&spinner.message()),
        "\u{2713} work"
    );
    ui.finish();
}

/// A failed attempt still says what it wrote and reported, and the run's
/// end releases text no later item would.
#[test]
fn a_failed_acp_attempt_and_an_interrupted_one_flush_their_text() {
    let failed = [
        visit(1, "visit.started", json!({})),
        acp_item(2, ACP_STAGE, 1, "s", 1, &message("It broke.")),
        finished(3, ACP_STAGE, 1, "failure", &json!({ "acp.turns": 1 })),
        step(4, ACP_STAGE, 2, "step.started"),
        acp_item(5, ACP_STAGE, 2, "s", 1, &message("Trying again")),
    ];
    insta::assert_snapshot!(plain_progress(&failed, false), @r"
        It broke.
        1 turn
        Trying again
        ");
}

/// A stage whose agent reported no usage shows no usage, and a Pebble
/// stage is drawn as before.
#[test]
fn sparse_acp_stages_and_pebble_stages_invent_nothing() {
    let sparse = [
        visit(1, "visit.started", json!({})),
        acp_item(
            2,
            ACP_STAGE,
            1,
            "s",
            1,
            &json!({
                "sessionUpdate": "tool_call_update", "toolCallId": "t7", "status": "completed",
            }),
        ),
        finished(
            3,
            ACP_STAGE,
            1,
            "success",
            &json!({
                "acp.usage": { "tokens": { "input": 0, "output": 0, "reasoning": 0,
                                           "cache_read": 0, "cache_write": 0 } },
            }),
        ),
        visit(
            4,
            "visit.completed",
            json!({
                "outcome": { "status": "success" }, "executed": true, "attempts": 1,
            }),
        ),
    ];
    insta::assert_snapshot!(plain_progress(&sparse, true), @r"
          ✓ tool
        ✓ work  3s
        ");

    let pebble = [
        visit(1, "visit.started", json!({})),
        finished(
            2,
            ACP_STAGE,
            1,
            "success",
            &json!({
                "pebble.usage": { "tokens": { "input": 10, "output": 5 } },
            }),
        ),
        visit(
            3,
            "visit.completed",
            json!({
                "outcome": { "status": "success", "metrics": { "custom": {
                    "pebble.usage": { "tokens": { "input": 10, "output": 5 } },
                } } },
                "executed": true, "attempts": 1,
            }),
        ),
    ];
    insta::assert_snapshot!(plain_progress(&pebble, true), @r"
            ✓ work  2s  (0 turns, 0 tools, 15 toks)
        ");
}
