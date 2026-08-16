# GreenFlow-AL

Constraint-aware active-learning planner for sustainable flow-chemistry experiments.

Secure deterministic reference implementation inspired by **arXiv:2506.07619**. It is an engineering foundation for research reproduction, benchmarking, and integrations—not a certified controller, clinical system, laboratory automation system, or autonomous safety decision system.

## Included
- pure `greenflow-al-core` domain library with strict bounds and explainable output;
- `greenflow` CLI with built-in demo and bounded JSON file input;
- Axum service exposing `POST /v1/suggest`, health, readiness, and Prometheus text metrics;
- optional `APP_API_KEY` bearer authentication, body/concurrency/time limits, JSON tracing, request IDs, panic catching, and graceful shutdown;
- distroless non-root image, hardened Compose, Kubernetes Deployment/Service/NetworkPolicy;
- CI for format, Clippy, tests, docs, audit, license policy, OCI build, SBOM, provenance, and GHCR release.

## Quick start
```bash
cargo run -p greenflow-al-cli
cargo run -p greenflow-al-cli -- --input examples/request.json
cargo test --workspace --all-features
APP_BIND=127.0.0.1:8080 cargo run -p greenflow-al-service
curl --fail --silent -H 'content-type: application/json' --data @examples/request.json http://127.0.0.1:8080/v1/suggest
```

Authentication is enabled when `APP_API_KEY` is set; send `Authorization: Bearer <value>` on domain requests.

## Runtime variables
| Variable | Default | Bounds |
|---|---:|---:|
| `APP_BIND` | `0.0.0.0:8080` | socket address |
| `APP_MAX_BODY_BYTES` | `1048576` | `1..=16777216` |
| `APP_MAX_CONCURRENCY` | `32` | `1..=1024` |
| `APP_REQUEST_TIMEOUT_SECONDS` | `30` | `1..=300` |
| `APP_API_KEY` | unset | `1..=256` bytes |
| `RUST_LOG` | `info` | tracing filter |

## Domain limits
- 10000 candidates
- 128 embedding features
- 64 selected experiments
- recommendation-only API

## Deployment
```bash
docker compose up --build
kubectl apply -f deploy/kubernetes/deployment.yaml
```
The Kubernetes API-key Secret is optional and named `greenflow-al-api-key` with key `api-key`. Protect `/metrics` and ingress using your platform policy.

## Verification
```bash
cargo generate-lockfile
make verify
docker build .
```

## Research attribution
The cited paper is authoritative for research claims and experimental results. This repository supplies an independent bounded reference implementation and production scaffold.

## License
MIT OR Apache-2.0.
