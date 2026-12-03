//! Controller gains. scripts/agent_edit.sh changes REVISION here.

/// Incremented by scripts/agent_edit.sh to simulate an agent's edit.
pub const REVISION: u32 = 0;

pub const KP: f64 = 1.2;
pub const KI: f64 = 0.05;
pub const KD: f64 = 0.1;
/// Top speed of the base, in cells per second.
pub const MAX_SPEED: f64 = 2.0;
