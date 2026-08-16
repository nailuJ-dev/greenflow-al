# Contributing

Write a failing behavior test first. Keep domain logic in `greenflow-al-core` and I/O in adapters. Run `make verify`; update the threat model when adding parsers, dependencies, permissions, or trust boundaries. Do not add dynamic plugins, shell execution, hidden telemetry, executable model formats, or direct actuation.
