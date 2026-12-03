//! API settings. scripts/agent_edit.sh changes REVISION here.

/// Incremented by scripts/agent_edit.sh to simulate an agent's edit.
pub const REVISION: u32 = 0;

/// Largest request body accepted, in bytes.
pub const MAX_BODY_BYTES: usize = 1 << 20;
/// Positions kept for /track.png.
pub const TRACK_POINTS: usize = 10_000;
/// Width and height of /track.png in pixels.
pub const TRACK_IMAGE_SIZE: u32 = 256;
