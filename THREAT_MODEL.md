# Threat Model

## Boundaries
Untrusted JSON crosses into a bounded parser, validated domain data enters the effect-free core, and results cross into responses or downstream storage. CI/CD and cluster configuration form a separate administrative boundary.

## Controls
- unknown fields and non-finite values rejected;
- body, concurrency, time, counts, and dimensions bounded;
- optional bearer authentication and generic public errors;
- no request-body logging, unsafe Rust, dynamic code loading, shell execution, or actuation;
- non-root read-only containers with no capabilities or service-account token.

## Domain limits
- 10000 candidates
- 128 embedding features
- 64 selected experiments
- recommendation-only API

## Residual risks
Valid but adversarial data can still mislead a scientific estimator. Operators must protect datasets, ledgers, profiles, constraints, calibration material, and reports. This scaffold is not a certification.
