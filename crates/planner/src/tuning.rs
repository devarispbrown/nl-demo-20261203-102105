//! Planner tuning. scripts/agent_edit.sh changes REVISION here.

/// Incremented by scripts/agent_edit.sh to simulate an agent's edit.
pub const REVISION: u32 = 0;

/// Weight that pulls a smoothed point toward its neighbors.
pub const SMOOTHING_WEIGHT: f64 = 0.3;

/// Weight that keeps a smoothed point near the original path.
pub const DATA_WEIGHT: f64 = 0.5;
