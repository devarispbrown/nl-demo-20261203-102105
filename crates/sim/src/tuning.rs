//! Simulation settings. scripts/agent_edit.sh changes REVISION here.

/// Incremented by scripts/agent_edit.sh to simulate an agent's edit.
pub const REVISION: u32 = 0;

/// Control loop period in seconds.
pub const DT: f64 = 0.05;
pub const SMOOTHING_ITERATIONS: usize = 30;
pub const MAX_STEPS: usize = 50_000;
/// Physics steps used to let the chassis settle.
pub const SETTLE_STEPS: usize = 400;
