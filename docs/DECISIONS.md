# Decisions

One entry per decision: date, decision, alternatives, reason, sources.

## 2026-12-01: License stays Apache-2.0

- **Decision:** Keep Apache-2.0.
- **Alternatives:** FSL-1.1-Apache-2.0 to match nativelink-shared-cache.
- **Reason:** Sample code. Users should copy its CI workflow and Bazel setup without restriction. It contains no upstream code. See nativelink-shared-cache `docs/DECISIONS.md` for the full license rationale.
