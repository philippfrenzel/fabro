use std::any::{TypeId, type_name};

use fabro_api::types::{
    PlanningFile as ApiPlanningFile, PlanningFileProvenance as ApiPlanningFileProvenance,
    PlanningProducer as ApiPlanningProducer,
    PlanningProvenanceRequest as ApiPlanningProvenanceRequest,
    PlanningProvenanceResponse as ApiPlanningProvenanceResponse,
};
use fabro_types::{
    PlanningFile, PlanningFileProvenance, PlanningProducer, PlanningProvenanceRequest,
    PlanningProvenanceResponse,
};
use serde_json::json;

#[test]
fn planning_provenance_reuses_canonical_types() {
    assert_same_type::<ApiPlanningFile, PlanningFile>();
    assert_same_type::<ApiPlanningProvenanceRequest, PlanningProvenanceRequest>();
    assert_same_type::<ApiPlanningProducer, PlanningProducer>();
    assert_same_type::<ApiPlanningFileProvenance, PlanningFileProvenance>();
    assert_same_type::<ApiPlanningProvenanceResponse, PlanningProvenanceResponse>();
}

#[test]
fn planning_provenance_round_trips() {
    let value = json!({
        "files": [{
            "path": "tasks/plan.md",
            "producers": [{
                "run_id": "01M5228EHCT0P73Z4BYGDRWJNS",
                "ended": true,
                "issue": 38,
                "archived": true
            }],
            "other_content": false
        }]
    });
    let response: PlanningProvenanceResponse = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(serde_json::to_value(&response).unwrap(), value);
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
