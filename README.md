# nativelink-demo-rust

A small robotics-style service built with Bazel and rules_rust. It is the demo workspace for [nativelink-shared-cache](https://github.com/devarispbrown/nativelink-shared-cache): CI runners and coding-agent sessions build it against one shared NativeLink cache, and Bazel's disk cache runs beside it as the baseline.

## Crate graph

```mermaid
graph TD
  telemetry["telemetry<br/>prost + serde messages,<br/>Polars log analytics"]
  planner["planner<br/>A* + smoothing (nalgebra),<br/>footprint collision (parry2d), rayon"]
  control["control<br/>PID follower,<br/>URDF arm kinematics (k)"]
  sim["sim (binary + lib)<br/>closed-loop missions,<br/>rigid-body settle check (rapier3d)"]
  api["api (binary + lib)<br/>tokio + axum telemetry ingest,<br/>track PNG (image), tower-http"]
  planner --> control
  control --> sim
  planner --> sim
  telemetry --> sim
  telemetry --> api
```

An arrow points from a crate to the crates that depend on it. `api` does not depend on `planner`, `control`, or `sim`, so an edit to `planner` leaves `telemetry` and `api` untouched.

Third-party crates come from `third_party/Cargo.toml` and a pinned `third_party/Cargo.lock` through `crate_universe` (`crate.from_cargo` in `MODULE.bazel`).

## Pinned versions

| Tool | Version | Where |
|---|---|---|
| Bazel | 9.3.3 | `.bazelversion` |
| rules_rust | 0.75.0 | `MODULE.bazel` |
| Rust toolchain | 1.99.1 (hermetic, downloaded by rules_rust) | `MODULE.bazel` |
| Third-party crates | exact versions in `third_party/Cargo.lock` | |

## Commands

```sh
bazel test //...                              # build everything, run every crate's tests
bazel run //crates/sim -- --missions 3        # one JSON report per mission
bazel run //crates/api                        # serves 127.0.0.1:8088
scripts/agent_edit.sh planner                 # simulate an agent's edit to one crate
scripts/agent_edit.sh --reset                 # undo all simulated edits
scripts/determinism_check.sh                  # two clean builds, compare action digests
```

## Measured

All numbers come from [`.github/workflows/workspace-checks.yml`](.github/workflows/workspace-checks.yml) on GitHub-hosted `ubuntu-latest` runners (4 vCPU).

**Cold build** (`bazel test //...` with every cache off, including toolchain and crate downloads). Final workspace, 2026-12-02:

| Run | Runner | Seconds | Minutes |
|---|---|---|---|
| [46798539583](https://github.com/devarispbrown/nativelink-demo-rust/actions/runs/46798539583) | westus2, D4ads_v6 | 434 | 7:14 |
| [46798539583](https://github.com/devarispbrown/nativelink-demo-rust/actions/runs/46798539583) | WestUS3, D4ads_v6 | 461 | 7:41 |
| [46798539583](https://github.com/devarispbrown/nativelink-demo-rust/actions/runs/46798539583) | westus2, D4ads_v6 | 461 | 7:41 |
| [46800507011](https://github.com/devarispbrown/nativelink-demo-rust/actions/runs/46800507011) | WestUS3, D4ads_v7 | 425 | 7:05 |
| [46800507011](https://github.com/devarispbrown/nativelink-demo-rust/actions/runs/46800507011) | southcentralus, D4ads_v7 | 449 | 7:29 |
| [46800507011](https://github.com/devarispbrown/nativelink-demo-rust/actions/runs/46800507011) | eastus2, D4ads_v6 | 451 | 7:31 |

All six samples are between 7:05 and 7:41. Runner hardware varies: no D4ads_v5 runner was assigned to the final workspace. With Arrow still in the graph, three v5 samples took 636 to 660 s (run [46795972432](https://github.com/devarispbrown/nativelink-demo-rust/actions/runs/46795972432)), so a v5 runner can take longer than the table shows.

**Determinism:** two clean builds in different output bases on one runner: 769 of 769 action digests and 1,205 of 1,205 output digests identical (both runs above).

**Agent edit:** after a cold build, `scripts/agent_edit.sh planner` followed by `bazel build //...` ran Rustc for these targets only, in every sample:

```
//crates/control:control
//crates/control:control_test
//crates/planner:planner
//crates/planner:planner_test
//crates/sim:sim
//crates/sim:sim_lib
//crates/sim:sim_test
```

`telemetry` and `api` did not rebuild.

## Build properties

- **Hermetic Rust.** rules_rust downloads the pinned Rust 1.99.1 toolchain. Actions run with `--sandbox_default_allow_network=false` and `--incompatible_strict_action_env` (`.bazelrc`).
- **Optimization level 1.** Every crate is compiled with `-Copt-level=1` (`.bazelrc`), so planning and simulation run at usable speed. Full `-c opt` measured 845 s cold, over the 10-minute budget.
- **Deterministic.** `scripts/determinism_check.sh` builds twice from nothing in two different output bases and compares every action digest (the remote cache key) and every output digest. Two crates broke this while the workspace was being built. Both compile C with a Cargo build script, and both leaked the absolute output-base path:
  - `zstd-sys` (a `tower-http` compression codec) put it in its link flags. The workspace uses only pure-Rust codecs instead.
  - `psm` (pulled in by Polars through `stacker`) put it in an assembled object file. A `crate.annotation` in `MODULE.bazel` passes `-ffile-prefix-map=${pwd}=.` to its compile.

  This matters for a shared cache: a client whose output base differs from the writer's would otherwise miss every action downstream of such a crate.
- **Not hermetic yet:** the C linker and the C compiler used by `psm`'s build script come from the host. A hermetic C/C++ toolchain is listed under "Not included".

## Simulating an agent's edit

`scripts/agent_edit.sh <crate>` increments the `REVISION` constant in `crates/<crate>/src/tuning.rs`. It is deterministic: the same starting tree gives the same edit. It changes one source file, which is what a small agent change looks like to the build graph: the edited crate and everything that depends on it rebuild, nothing else does.

## Why this shape

- **It looks like a robotics stack.** Messages and logging (`telemetry`), planning (`planner`), control (`control`), simulation (`sim`), and an operator-facing service (`api`) are the layers a robotics team keeps in separate packages. The dependencies are the libraries such teams use: nalgebra, parry and rapier for geometry and physics, URDF for robot descriptions, Polars for log analysis, tokio and axum for services.
- **It is Rust.** The assignment points at an accelerated Rust compiler. Rust builds are compile-heavy and cache well, so they show what a shared cache saves.
- **Its edit pattern is realistic.** A deep chain (`planner` → `control` → `sim`) next to an independent branch (`api`) lets the demo show an edit invalidating only part of the graph.

## Not included

- **A C++ target with Eigen and a hermetic C++ toolchain.** toolchains_llvm 1.13.0's LLVM 23.1.5 archives are 2.0 GB (Linux x86_64) and 1.6 GB (macOS arm64). Downloading and unpacking them would dominate the cold build, and a remote cache does not shorten downloads.
- **Production hardening of `api`.** It binds `127.0.0.1` by default and has no authentication. It sends no CORS headers (`CorsLayer::new()`).

License: Apache-2.0.
