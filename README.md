# GreenFlow-AL

[![CI](https://github.com/nailuJ-dev/greenflow-al/actions/workflows/ci.yml/badge.svg)](https://github.com/nailuJ-dev/greenflow-al/actions/workflows/ci.yml)
![Rust](https://img.shields.io/badge/Rust-1.85%2B-orange)
![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)
![Domain](https://img.shields.io/badge/domain-active%20learning%20for%20chemistry-2b6cb0)

**Choose the next experiment for information value — without ignoring cost, hazard, energy, or diversity.**

GreenFlow-AL is a constrained experiment-planning engine for chemistry and process-development workflows. It ranks candidate experiments using an explicit acquisition function that balances exploitation, exploration, diversity, and operational penalties, then selects a batch that respects hard constraints.

The project is built around a practical idea: an optimizer is only useful in the lab if it understands that some experiments are too dangerous, too expensive, too energy-intensive, or simply redundant.

> **Design principle:** optimization should make constraints visible rather than burying them inside a model.

## Why this matters

A prediction model can tell you which experiment looks promising. It cannot, by itself, answer the operational question:

```text
Which experiments should I run next, given my budget and constraints?
```

GreenFlow-AL turns candidate predictions into a decision layer.

Each candidate can carry:

- predicted yield;
- uncertainty;
- monetary cost;
- hazard score;
- energy cost;
- solvent identity;
- feature vector for diversity.

The planner filters impossible candidates, scores the rest, and builds a bounded batch.

## What is implemented

The current engine provides:

- up to 10,000 candidate experiments;
- up to 128 features per candidate;
- batch sizes up to 64;
- budget constraints;
- maximum hazard constraints;
- maximum energy constraints;
- solvent allow-lists;
- weighted exploitation term;
- weighted exploration term;
- diversity reward;
- cost, hazard, and energy penalties;
- deterministic candidate ordering and batch construction;
- score breakdown for every selected experiment;
- aggregate plan cost;
- CLI demo and JSON planning;
- HTTP suggestion service;
- optional bearer API key;
- bounded body size, concurrency, and execution time;
- health, readiness, metrics, structured logs, and graceful shutdown;
- hardened Docker/Kubernetes assets.

## Acquisition model

At a high level, each feasible candidate receives a transparent score:

```text
score = exploitation_weight * predicted_yield
      + exploration_weight  * uncertainty
      + diversity_weight    * diversity
      - cost_penalty        * cost
      - hazard_penalty      * hazard
      - energy_penalty      * energy
```

Hard constraints are applied before ranking. A candidate that violates a solvent, hazard, or energy constraint is not “penalized into compliance”; it is excluded.

This distinction matters when the engine is used around real laboratory processes.

## Architecture

```text
greenflow-al/
├── crates/
│   ├── greenflow-al-core/       # validation, feasibility, scoring, batch selection
│   ├── greenflow-al-cli/        # demo and JSON planner
│   └── greenflow-al-service/    # bounded Axum API
├── examples/request.json
├── scripts/
├── deploy/kubernetes/
├── .github/workflows/
├── Dockerfile
├── docker-compose.yml
├── SECURITY.md
├── THREAT_MODEL.md
└── REPRODUCIBILITY.md
```

## Quick start

```bash
cargo generate-lockfile
make verify
cargo run -p greenflow-al-cli --
```

Run the included experiment set:

```bash
cargo run -p greenflow-al-cli -- --input examples/request.json
```

The example intentionally contains a high-yield candidate that violates the configured hazard/solvent constraints, making it easy to inspect whether the planner respects hard limits rather than blindly maximizing yield.

## Example request

```json
{
  "candidates": [
    {
      "id": "exp-a",
      "solvent": "ethanol",
      "predicted_yield": 0.80,
      "uncertainty": 0.08,
      "cost": 8.0,
      "hazard": 0.18,
      "energy": 4.0,
      "features": [0.1, 0.3, 0.5]
    },
    {
      "id": "exp-b",
      "solvent": "ethyl-acetate",
      "predicted_yield": 0.73,
      "uncertainty": 0.24,
      "cost": 7.0,
      "hazard": 0.20,
      "energy": 3.0,
      "features": [0.8, 0.7, 0.2]
    }
  ],
  "constraints": {
    "budget": 20.0,
    "max_hazard": 0.50,
    "max_energy": 6.0,
    "allowed_solvents": ["ethanol", "ethyl-acetate"],
    "batch_size": 2
  },
  "weights": {
    "exploitation": 1.0,
    "exploration": 1.5,
    "diversity": 0.5,
    "cost_penalty": 0.01,
    "hazard_penalty": 0.2,
    "energy_penalty": 0.02
  }
}
```

## HTTP service

```bash
cargo run -p greenflow-al-service
```

```text
GET  /healthz
GET  /readyz
GET  /metrics
POST /v1/suggest
```

Optional API key:

```bash
export APP_API_KEY='replace-me'
```

## Decision transparency

Each selected candidate includes a score breakdown. This is intentional: a scientist should be able to see whether an experiment was selected because of predicted performance, uncertainty, diversity, or simply low operational cost.

That makes the planner easier to challenge, tune, and audit than a single opaque acquisition score.

## Safety boundary

GreenFlow-AL **recommends experiments; it does not control laboratory equipment**.

The repository includes no direct pump, reactor, robot, PLC, or synthesis hardware interface. A production system should place explicit human approval and equipment-specific safety interlocks between planning and execution.

Additional safeguards include:

- forbidden unsafe code in the core;
- strict finite-value checks;
- unique candidate identifiers;
- bounded candidate/feature/batch sizes;
- hard feasibility filtering;
- optional API authentication;
- request timeouts and concurrency limits;
- non-root containers and hardened Kubernetes settings.

See [`SECURITY.md`](SECURITY.md) and [`THREAT_MODEL.md`](THREAT_MODEL.md).

## Where it can create value

Potential applications include:

- flow-chemistry campaign planning;
- reaction optimization;
- formulation screening;
- catalyst exploration;
- solvent/process optimization;
- materials experiments;
- automated laboratory decision support;
- sustainability-aware experimental design.

## Productization paths

The current deterministic planner is a good foundation for:

1. Bayesian optimization backends;
2. Gaussian-process or ensemble uncertainty adapters;
3. multi-objective Pareto optimization;
4. time-series process variables;
5. inventory and reagent constraints;
6. carbon/solvent environmental metrics;
7. closed-loop result ingestion;
8. human approval and experiment queues;
9. laboratory information-system integrations;
10. batch campaign dashboards and provenance.

## Project status

GreenFlow-AL is a **production-oriented constrained planning reference implementation**. Its current acquisition function is deliberately explicit and lightweight. It establishes the safety, explainability, service, and deployment contracts required before connecting more sophisticated active-learning models.

It is not a chemistry-safety authority and does not replace expert review, SDS handling, or equipment interlocks.

## Runtime configuration

| Variable | Default | Bounds / purpose |
|---|---:|---|
| `APP_BIND` | `0.0.0.0:8080` | HTTP bind address |
| `APP_MAX_BODY_BYTES` | `1048576` | `1..=16777216` |
| `APP_MAX_CONCURRENCY` | `32` | `1..=1024` |
| `APP_REQUEST_TIMEOUT_SECONDS` | `30` | `1..=300` |
| `APP_API_KEY` | unset | optional bearer token, `1..=256` bytes |
| `RUST_LOG` | `info` | tracing filter |

## Deployment

```bash
docker compose up --build
kubectl apply -f deploy/kubernetes/deployment.yaml
```

## Verification

```bash
make verify
make smoke
cargo audit
cargo deny check
```

## License

MIT OR Apache-2.0.
