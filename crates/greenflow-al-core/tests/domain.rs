#![allow(clippy::expect_used, clippy::unwrap_used)]

use greenflow_al_core::{GreenFlowError, demo_request, plan_experiments};

#[test]
fn hard_constraints_exclude_hazardous_candidates() {
    let plan = plan_experiments(&demo_request()).expect("demo request must be valid");
    assert_eq!(plan.excluded_by_constraints, 1);
    assert!(plan.suggestions.iter().all(|item| item.id != "exp-c"));
    assert!(plan.requires_human_approval);
}

#[test]
fn exploration_can_prioritize_high_uncertainty_candidates() {
    let mut request = demo_request();
    request.weights.exploitation = 0.1;
    request.weights.exploration = 5.0;
    request.weights.diversity = 0.0;
    let plan = plan_experiments(&request).expect("request must be valid");
    assert_eq!(plan.suggestions[0].id, "exp-b");
}

#[test]
fn selected_batch_respects_budget() {
    let request = demo_request();
    let plan = plan_experiments(&request).expect("request must be valid");
    assert!(plan.total_cost <= request.constraints.budget);
    assert!(plan.suggestions.len() <= request.constraints.batch_size);
}

#[test]
fn impossible_constraints_are_rejected() {
    let mut request = demo_request();
    request.constraints.max_hazard = 0.01;
    assert_eq!(
        plan_experiments(&request),
        Err(GreenFlowError::NoFeasibleCandidate)
    );
}

#[test]
fn bundled_example_is_executable() {
    let request: greenflow_al_core::PlanningRequest = serde_json::from_str(include_str!(
        "../../../examples/request.json"
    ))
    .unwrap();
    assert!(greenflow_al_core::plan_experiments(&request).is_ok());
}
