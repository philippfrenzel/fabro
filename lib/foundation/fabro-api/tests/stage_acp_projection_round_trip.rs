//! `StageProjection.acp`: the API schemas are the canonical `fabro-types`
//! types, and their JSON is the shape `fabro-api.yaml` documents.

use std::any::{TypeId, type_name};

use fabro_api::types::{
    AcpActivity as ApiAcpActivity, AcpActivityKind as ApiAcpActivityKind,
    AcpContextWindow as ApiAcpContextWindow, AcpPlanEntry as ApiAcpPlanEntry,
    AcpPlanEntryPriority as ApiAcpPlanEntryPriority, AcpPlanEntryStatus as ApiAcpPlanEntryStatus,
    AcpToolCall as ApiAcpToolCall, AcpToolContent as ApiAcpToolContent,
    AcpToolContentKind as ApiAcpToolContentKind, AcpToolStatus as ApiAcpToolStatus,
    StageAcpProjection as ApiStageAcpProjection,
};
use fabro_types::{
    AcpActivity, AcpActivityKind, AcpContextWindow, AcpPlanEntry, AcpPlanEntryPriority,
    AcpPlanEntryStatus, AcpToolCall, AcpToolContent, AcpToolContentKind, AcpToolStatus,
    StageAcpProjection, StageContextWindow, StageProjection,
};
use serde_json::json;

#[test]
fn acp_projection_reuses_canonical_types() {
    assert_same_type::<ApiStageAcpProjection, StageAcpProjection>();
    assert_same_type::<ApiAcpActivity, AcpActivity>();
    assert_same_type::<ApiAcpActivityKind, AcpActivityKind>();
    assert_same_type::<ApiAcpToolCall, AcpToolCall>();
    assert_same_type::<ApiAcpToolStatus, AcpToolStatus>();
    assert_same_type::<ApiAcpToolContent, AcpToolContent>();
    assert_same_type::<ApiAcpToolContentKind, AcpToolContentKind>();
    assert_same_type::<ApiAcpPlanEntry, AcpPlanEntry>();
    assert_same_type::<ApiAcpContextWindow, AcpContextWindow>();
    assert_same_type::<ApiAcpPlanEntryStatus, AcpPlanEntryStatus>();
    assert_same_type::<ApiAcpPlanEntryPriority, AcpPlanEntryPriority>();
}

/// A plan keeps its reported order; an entry without a status or priority
/// writes neither, and a projection without a plan writes no `plan`.
#[test]
fn acp_plan_matches_openapi_json_shape() {
    let value = json!({
        "activity": [],
        "plan": [
            { "content": "Read the tests", "status": "completed", "priority": "high" },
            { "content": "Fix the bug", "status": "in_progress", "priority": "medium" },
            { "content": "Write it up", "status": "pending", "priority": "low" },
            { "content": "Maybe more" }
        ]
    });

    let acp: StageAcpProjection = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(acp.plan[1].status, Some(AcpPlanEntryStatus::InProgress));
    assert_eq!(acp.plan[2].priority, Some(AcpPlanEntryPriority::Low));
    assert_eq!(acp.plan[3], AcpPlanEntry {
        content:  "Maybe more".to_string(),
        status:   None,
        priority: None,
    });
    assert_eq!(serde_json::to_value(&acp).unwrap(), value);

    let without = serde_json::to_value(StageAcpProjection::default()).unwrap();
    assert_eq!(without, json!({ "activity": [] }));
    for (value, status) in [
        ("pending", AcpPlanEntryStatus::Pending),
        ("in_progress", AcpPlanEntryStatus::InProgress),
        ("completed", AcpPlanEntryStatus::Completed),
    ] {
        assert_eq!(serde_json::to_value(status).unwrap(), json!(value));
        assert_eq!(status.to_string(), value);
    }
    for (value, priority) in [
        ("high", AcpPlanEntryPriority::High),
        ("medium", AcpPlanEntryPriority::Medium),
        ("low", AcpPlanEntryPriority::Low),
    ] {
        assert_eq!(serde_json::to_value(priority).unwrap(), json!(value));
        assert_eq!(priority.to_string(), value);
    }
}

#[test]
fn acp_tool_call_activity_matches_openapi_json_shape() {
    let value = json!({
        "kind": "tool_call",
        "session_id": "sess-1",
        "seq": 4,
        "at": "2026-12-12T10:00:02Z",
        "tool_call": {
            "tool_call_id": "call-1",
            "title": "Run tests",
            "tool_kind": "execute",
            "tool_name": "Bash",
            "parent_tool_call_id": "call-0",
            "status": "failed",
            "raw_input": { "command": "cargo test" },
            "raw_output": "exit 1",
            "content": [
                { "kind": "text", "text": "1 failed" },
                { "kind": "diff", "path": "src/a.rs", "old_text": "a", "new_text": "b" }
            ],
            "truncated": true,
            "updated_at": "2026-12-12T10:00:09Z"
        }
    });

    let entry: AcpActivity = serde_json::from_value(value.clone()).unwrap();
    let call = entry.tool_call.as_ref().unwrap();
    assert_eq!(entry.kind, AcpActivityKind::ToolCall);
    assert_eq!(call.status, AcpToolStatus::Failed);
    assert_eq!(call.tool_name.as_deref(), Some("Bash"));
    assert_eq!(call.parent_tool_call_id.as_deref(), Some("call-0"));
    assert_eq!(call.content[1].kind, AcpToolContentKind::Diff);
    assert_eq!(serde_json::to_value(&entry).unwrap(), value);
}

/// A call that reported only its id carries the required fields and
/// nothing else.
#[test]
fn a_bare_acp_tool_call_serializes_only_its_required_fields() {
    let call = AcpToolCall::new("call-1", "2026-12-12T10:00:02Z".parse().unwrap());
    assert_eq!(
        serde_json::to_value(&call).unwrap(),
        json!({
            "tool_call_id": "call-1",
            "status": "pending",
            "updated_at": "2026-12-12T10:00:02Z"
        })
    );
}

#[test]
fn acp_tool_statuses_match_openapi_values() {
    for (value, status, terminal) in [
        ("pending", AcpToolStatus::Pending, false),
        ("running", AcpToolStatus::Running, false),
        ("completed", AcpToolStatus::Completed, true),
        ("failed", AcpToolStatus::Failed, true),
    ] {
        assert_eq!(
            serde_json::from_value::<AcpToolStatus>(json!(value)).unwrap(),
            status
        );
        assert_eq!(serde_json::to_value(status).unwrap(), json!(value));
        assert_eq!(status.is_terminal(), terminal);
    }
}

#[test]
fn acp_text_activity_matches_openapi_json_shape() {
    let value = json!({
        "activity": [
            {
                "kind": "thought",
                "session_id": "sess-1",
                "seq": 1,
                "at": "2026-12-12T10:00:00Z",
                "text": "Look at the tests first."
            },
            {
                "kind": "message",
                "session_id": "sess-1",
                "seq": 3,
                "at": "2026-12-12T10:00:01Z",
                "text": "All  done.\n"
            }
        ]
    });

    let acp: StageAcpProjection = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(acp.activity[0].kind, AcpActivityKind::Thought);
    assert_eq!(acp.activity[1].text.as_deref(), Some("All  done.\n"));
    assert_eq!(serde_json::to_value(&acp).unwrap(), value);
}

#[test]
fn acp_activity_kinds_match_openapi_values() {
    for (value, kind) in [
        ("message", AcpActivityKind::Message),
        ("thought", AcpActivityKind::Thought),
        ("tool_call", AcpActivityKind::ToolCall),
    ] {
        assert_eq!(
            serde_json::from_value::<AcpActivityKind>(json!(value)).unwrap(),
            kind
        );
        assert_eq!(serde_json::to_value(kind).unwrap(), json!(value));
        assert_eq!(kind.to_string(), value);
    }
}

/// A stage stored before ACP activity was projected has no `acp` key, and
/// a stage without ACP activity writes none.
#[test]
fn a_stage_without_acp_round_trips_without_the_field() {
    let stage = StageProjection::new(std::num::NonZeroU32::new(1).unwrap());
    let value = serde_json::to_value(&stage).unwrap();
    assert!(value.get("acp").is_none());

    let back: StageProjection = serde_json::from_value(value).unwrap();
    assert!(back.acp.is_none());
}

#[test]
fn a_stage_carries_its_acp_projection() {
    let mut stage = StageProjection::new(std::num::NonZeroU32::new(1).unwrap());
    stage.acp = Some(StageAcpProjection {
        activity: vec![AcpActivity::text(
            AcpActivityKind::Message,
            "sess-1",
            2,
            "2026-12-12T10:00:00Z".parse().unwrap(),
            "hello",
        )],
        ..StageAcpProjection::default()
    });
    let value = serde_json::to_value(&stage).unwrap();
    assert_eq!(value["acp"]["activity"][0]["text"], json!("hello"));

    let back: StageProjection = serde_json::from_value(value).unwrap();
    assert_eq!(back.acp, stage.acp);
}

/// Turns are absent until the attempt finishes, and a reported zero is
/// written.
#[test]
fn acp_turns_match_openapi_json_shape() {
    let value = json!({ "activity": [], "turns": 0 });
    let acp: StageAcpProjection = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(acp.turns, Some(0));
    assert_eq!(serde_json::to_value(&acp).unwrap(), value);

    let running: StageAcpProjection = serde_json::from_value(json!({ "activity": [] })).unwrap();
    assert_eq!(running.turns, None);
    assert!(
        serde_json::to_value(&running)
            .unwrap()
            .get("turns")
            .is_none()
    );
}

/// The reported context window is its two figures, zero included, and is
/// absent until the agent reports one.
#[test]
fn acp_context_matches_openapi_json_shape() {
    let value = json!({ "activity": [], "context": { "used": 0, "size": 200_000 } });
    let acp: StageAcpProjection = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(
        acp.context,
        Some(AcpContextWindow {
            used: 0,
            size: 200_000,
        })
    );
    assert_eq!(serde_json::to_value(&acp).unwrap(), value);

    let without = serde_json::to_value(StageAcpProjection::default()).unwrap();
    assert!(without.get("context").is_none());
}

/// The context-window response for an ACP stage carries the two reported
/// figures, nulls for what the agent does not supply, and a percentage
/// only for a window of positive size.
#[test]
fn an_acp_context_window_response_matches_openapi_json_shape() {
    let window =
        StageContextWindow::reported_by_acp("build@1".parse().unwrap(), AcpContextWindow {
            used: 50_000,
            size: 200_000,
        });
    assert_eq!(
        serde_json::to_value(&window).unwrap(),
        json!({
            "stage_id": "build@1",
            "available": true,
            "unavailable_reason": null,
            "provider": null,
            "model": null,
            "context_window_tokens": 200_000,
            "input_tokens": 50_000,
            "usage_percent": 25.0,
            "count_method": null,
            "staleness": "live",
            "generated_at": null,
            "event_seq": null,
            "breakdown": [],
            "warnings": []
        })
    );

    let empty = StageContextWindow::reported_by_acp("build@1".parse().unwrap(), AcpContextWindow {
        used: 3,
        size: 0,
    });
    assert_eq!(empty.usage_percent, None);
    assert_eq!(empty.input_tokens, Some(3));
    assert_eq!(empty.context_window_tokens, Some(0));
}

fn assert_same_type<T: 'static, U: 'static>() {
    assert_eq!(
        TypeId::of::<T>(),
        TypeId::of::<U>(),
        "{} should be the same type as {}",
        type_name::<T>(),
        type_name::<U>()
    );
}
