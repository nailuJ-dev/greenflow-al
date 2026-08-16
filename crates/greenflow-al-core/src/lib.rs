#![forbid(unsafe_code)]
//! Constraint-aware active-learning planner for sustainable flow chemistry.
//!
//! The crate intentionally returns recommendations only. It never communicates
//! with laboratory equipment and therefore preserves a mandatory human review
//! boundary between planning and execution.

use std::collections::{BTreeSet, HashSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

const MAX_CANDIDATES: usize = 10_000;
const MAX_FEATURES: usize = 128;
const MAX_BATCH_SIZE: usize = 64;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CandidateExperiment {
    pub id: String,
    pub solvent: String,
    pub predicted_yield: f64,
    pub uncertainty: f64,
    pub cost: f64,
    pub hazard: f64,
    pub energy: f64,
    pub features: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PlanningConstraints {
    pub budget: f64,
    pub max_hazard: f64,
    pub max_energy: f64,
    #[serde(default)]
    pub allowed_solvents: Vec<String>,
    pub batch_size: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AcquisitionWeights {
    pub exploitation: f64,
    pub exploration: f64,
    pub diversity: f64,
    pub cost_penalty: f64,
    pub hazard_penalty: f64,
    pub energy_penalty: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PlanningRequest {
    pub candidates: Vec<CandidateExperiment>,
    pub constraints: PlanningConstraints,
    pub weights: AcquisitionWeights,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScoreBreakdown {
    pub exploitation: f64,
    pub exploration: f64,
    pub diversity: f64,
    pub penalties: f64,
    pub total: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SuggestedExperiment {
    pub rank: usize,
    pub id: String,
    pub solvent: String,
    pub predicted_yield: f64,
    pub uncertainty: f64,
    pub score: ScoreBreakdown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExperimentPlan {
    pub suggestions: Vec<SuggestedExperiment>,
    pub total_cost: f64,
    pub excluded_by_constraints: usize,
    pub requires_human_approval: bool,
}

#[derive(Debug, Error, PartialEq)]
pub enum GreenFlowError {
    #[error("candidate set must contain 1..={MAX_CANDIDATES} entries")]
    InvalidCandidateCount,
    #[error("batch size must contain 1..={MAX_BATCH_SIZE} entries")]
    InvalidBatchSize,
    #[error("candidate identifiers must be unique and non-empty")]
    InvalidCandidateIdentifier,
    #[error("candidate feature vectors must share a dimension in 1..={MAX_FEATURES}")]
    InvalidFeatureDimension,
    #[error("all numeric values must be finite and satisfy their documented ranges")]
    InvalidNumericValue,
    #[error("acquisition weights must be non-negative and at least one positive reward weight is required")]
    InvalidWeights,
    #[error("no candidate satisfies the configured constraints")]
    NoFeasibleCandidate,
}

/// Selects an ordered experiment batch with a deterministic greedy policy.
///
/// The acquisition score combines predicted yield, epistemic uncertainty,
/// distance from already selected candidates, and explicit environmental and
/// financial penalties. Hard constraints are applied before scoring.
pub fn plan_experiments(request: &PlanningRequest) -> Result<ExperimentPlan, GreenFlowError> {
    validate_request(request)?;

    let allowed = request
        .constraints
        .allowed_solvents
        .iter()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();

    let feasible = request
        .candidates
        .iter()
        .filter(|candidate| {
            candidate.hazard <= request.constraints.max_hazard
                && candidate.energy <= request.constraints.max_energy
                && (allowed.is_empty() || allowed.contains(candidate.solvent.as_str()))
                && candidate.cost <= request.constraints.budget
        })
        .collect::<Vec<_>>();

    if feasible.is_empty() {
        return Err(GreenFlowError::NoFeasibleCandidate);
    }

    let excluded_by_constraints = request.candidates.len() - feasible.len();
    let mut selected = Vec::<&CandidateExperiment>::new();
    let mut suggestions = Vec::new();
    let mut remaining_budget = request.constraints.budget;

    while selected.len() < request.constraints.batch_size {
        let mut best_index: Option<usize> = None;
        let mut best_score: Option<ScoreBreakdown> = None;

        for (index, candidate) in feasible.iter().enumerate() {
            if selected.iter().any(|selected_candidate| {
                selected_candidate.id.as_str() == candidate.id.as_str()
            }) || candidate.cost > remaining_budget
            {
                continue;
            }

            let score = score_candidate(candidate, &selected, &request.weights);
            let is_better = match &best_score {
                None => true,
                Some(current) => {
                    score.total.total_cmp(&current.total).is_gt()
                        || (score.total.total_cmp(&current.total).is_eq()
                            && best_index
                                .map(|current_index| {
                                    candidate.id.as_str()
                                        < feasible[current_index].id.as_str()
                                })
                                .unwrap_or(true))
                }
            };
            if is_better {
                best_index = Some(index);
                best_score = Some(score);
            }
        }

        let (Some(index), Some(score)) = (best_index, best_score) else {
            break;
        };
        let candidate = feasible[index];
        remaining_budget -= candidate.cost;
        selected.push(candidate);
        suggestions.push(SuggestedExperiment {
            rank: suggestions.len() + 1,
            id: candidate.id.clone(),
            solvent: candidate.solvent.clone(),
            predicted_yield: candidate.predicted_yield,
            uncertainty: candidate.uncertainty,
            score,
        });
    }

    if suggestions.is_empty() {
        return Err(GreenFlowError::NoFeasibleCandidate);
    }

    Ok(ExperimentPlan {
        total_cost: request.constraints.budget - remaining_budget,
        suggestions,
        excluded_by_constraints,
        requires_human_approval: true,
    })
}

fn score_candidate(
    candidate: &CandidateExperiment,
    selected: &[&CandidateExperiment],
    weights: &AcquisitionWeights,
) -> ScoreBreakdown {
    let exploitation = weights.exploitation * candidate.predicted_yield;
    let exploration = weights.exploration * candidate.uncertainty;
    let diversity_value = if selected.is_empty() {
        1.0
    } else {
        selected
            .iter()
            .map(|other| normalized_distance(&candidate.features, &other.features))
            .fold(f64::INFINITY, f64::min)
    };
    let diversity = weights.diversity * diversity_value;
    let penalties = weights.cost_penalty * candidate.cost
        + weights.hazard_penalty * candidate.hazard
        + weights.energy_penalty * candidate.energy;

    ScoreBreakdown {
        exploitation,
        exploration,
        diversity,
        penalties,
        total: exploitation + exploration + diversity - penalties,
    }
}

fn normalized_distance(left: &[f64], right: &[f64]) -> f64 {
    let squared = left
        .iter()
        .zip(right)
        .map(|(a, b)| (a - b).powi(2))
        .sum::<f64>();
    (squared / left.len() as f64).sqrt()
}

fn validate_request(request: &PlanningRequest) -> Result<(), GreenFlowError> {
    if request.candidates.is_empty() || request.candidates.len() > MAX_CANDIDATES {
        return Err(GreenFlowError::InvalidCandidateCount);
    }
    if request.constraints.batch_size == 0 || request.constraints.batch_size > MAX_BATCH_SIZE {
        return Err(GreenFlowError::InvalidBatchSize);
    }

    let mut identifiers = HashSet::with_capacity(request.candidates.len());
    let feature_dimension = request.candidates[0].features.len();
    if feature_dimension == 0 || feature_dimension > MAX_FEATURES {
        return Err(GreenFlowError::InvalidFeatureDimension);
    }

    for candidate in &request.candidates {
        if candidate.id.trim().is_empty() || !identifiers.insert(candidate.id.as_str()) {
            return Err(GreenFlowError::InvalidCandidateIdentifier);
        }
        if candidate.features.len() != feature_dimension {
            return Err(GreenFlowError::InvalidFeatureDimension);
        }
        if !candidate.predicted_yield.is_finite()
            || !(0.0..=1.0).contains(&candidate.predicted_yield)
            || !candidate.uncertainty.is_finite()
            || candidate.uncertainty < 0.0
            || !candidate.cost.is_finite()
            || candidate.cost < 0.0
            || !candidate.hazard.is_finite()
            || !(0.0..=1.0).contains(&candidate.hazard)
            || !candidate.energy.is_finite()
            || candidate.energy < 0.0
            || candidate.features.iter().any(|value| !value.is_finite())
        {
            return Err(GreenFlowError::InvalidNumericValue);
        }
    }

    let constraints = &request.constraints;
    if !constraints.budget.is_finite()
        || constraints.budget <= 0.0
        || !constraints.max_hazard.is_finite()
        || !(0.0..=1.0).contains(&constraints.max_hazard)
        || !constraints.max_energy.is_finite()
        || constraints.max_energy < 0.0
    {
        return Err(GreenFlowError::InvalidNumericValue);
    }

    let weights = [
        request.weights.exploitation,
        request.weights.exploration,
        request.weights.diversity,
        request.weights.cost_penalty,
        request.weights.hazard_penalty,
        request.weights.energy_penalty,
    ];
    if weights.iter().any(|weight| !weight.is_finite() || *weight < 0.0)
        || request.weights.exploitation + request.weights.exploration + request.weights.diversity
            <= 0.0
    {
        return Err(GreenFlowError::InvalidWeights);
    }

    Ok(())
}

#[must_use]
pub fn demo_request() -> PlanningRequest {
    PlanningRequest {
        candidates: vec![
            CandidateExperiment {
                id: "exp-a".to_owned(),
                solvent: "ethanol".to_owned(),
                predicted_yield: 0.80,
                uncertainty: 0.08,
                cost: 8.0,
                hazard: 0.18,
                energy: 4.0,
                features: vec![0.1, 0.3, 0.5],
            },
            CandidateExperiment {
                id: "exp-b".to_owned(),
                solvent: "ethyl-acetate".to_owned(),
                predicted_yield: 0.73,
                uncertainty: 0.24,
                cost: 7.0,
                hazard: 0.20,
                energy: 3.0,
                features: vec![0.8, 0.7, 0.2],
            },
            CandidateExperiment {
                id: "exp-c".to_owned(),
                solvent: "dmf".to_owned(),
                predicted_yield: 0.93,
                uncertainty: 0.04,
                cost: 12.0,
                hazard: 0.82,
                energy: 7.0,
                features: vec![0.4, 0.5, 0.5],
            },
        ],
        constraints: PlanningConstraints {
            budget: 20.0,
            max_hazard: 0.50,
            max_energy: 6.0,
            allowed_solvents: vec!["ethanol".to_owned(), "ethyl-acetate".to_owned()],
            batch_size: 2,
        },
        weights: AcquisitionWeights {
            exploitation: 1.0,
            exploration: 1.5,
            diversity: 0.5,
            cost_penalty: 0.01,
            hazard_penalty: 0.2,
            energy_penalty: 0.02,
        },
    }
}
