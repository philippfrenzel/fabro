use std::any::{TypeId, type_name};

use fabro_api::types::WorkflowCatalogSource;
use fabro_config::project::WorkflowSource;
use serde_json::json;

#[test]
fn workflow_catalog_source_reuses_canonical_type() {
    assert_same_type::<WorkflowCatalogSource, WorkflowSource>();
}

#[test]
fn workflow_catalog_source_round_trips_as_snake_case_strings() {
    for (source, wire) in [
        (WorkflowSource::Project, "project"),
        (WorkflowSource::User, "user"),
    ] {
        assert_eq!(serde_json::to_value(source).unwrap(), json!(wire));
        let parsed: WorkflowSource = serde_json::from_value(json!(wire)).unwrap();
        assert_eq!(parsed, source);
    }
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
