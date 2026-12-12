//! `StageProjection.acp`: the API schemas are the canonical `fabro-types`
//! types, and their JSON is the shape `fabro-api.yaml` documents.

use std::any::{TypeId, type_name};

use fabro_api::types::{
    AcpActivity as ApiAcpActivity, AcpActivityKind as ApiAcpActivityKind,
    StageAcpProjection as ApiStageAcpProjection,
};
use fabro_types::{AcpActivity, AcpActivityKind, StageAcpProjection, StageProjection};
use serde_json::json;

#[test]
fn acp_projection_reuses_canonical_types() {
    assert_same_type::<ApiStageAcpProjection, StageAcpProjection>();
    assert_same_type::<ApiAcpActivity, AcpActivity>();
    assert_same_type::<ApiAcpActivityKind, AcpActivityKind>();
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
    });
    let value = serde_json::to_value(&stage).unwrap();
    assert_eq!(value["acp"]["activity"][0]["text"], json!("hello"));

    let back: StageProjection = serde_json::from_value(value).unwrap();
    assert_eq!(back.acp, stage.acp);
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
