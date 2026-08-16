# Reproducibility

Pin Rust 1.85.0, generate and commit `Cargo.lock` on a network-enabled machine, and record OS, architecture, toolchain, Git commit, input hash, and configuration. Run:

```bash
cargo generate-lockfile
make verify
cargo run -p greenflow-al-cli -- --input examples/request.json
docker build --pull --no-cache .
```
