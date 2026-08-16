SHELL := /usr/bin/env bash

.PHONY: fmt lint test doc audit deny verify run smoke
fmt:
	cargo fmt --all --check
lint:
	cargo clippy --workspace --all-targets --all-features -- -D warnings
test:
	cargo test --workspace --all-features
doc:
	RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
audit:
	cargo audit
deny:
	cargo deny check
verify:
	./scripts/verify.sh
run:
	cargo run -p greenflow-al-service
smoke:
	./scripts/smoke.sh
