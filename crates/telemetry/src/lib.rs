//! Telemetry messages a robot publishes: pose, joint states, and the frame
//! that carries them. Encoded as protobuf (prost) on the wire and as JSON
//! (serde) for humans and the HTTP API.

pub mod analytics;
pub mod tuning;

use prost::Message;
use serde::{Deserialize, Serialize};

/// Planar pose in meters and radians.
#[derive(Clone, PartialEq, Message, Serialize, Deserialize)]
pub struct Pose {
    #[prost(double, tag = "1")]
    pub x: f64,
    #[prost(double, tag = "2")]
    pub y: f64,
    #[prost(double, tag = "3")]
    pub theta: f64,
}

/// One joint's state.
#[derive(Clone, PartialEq, Message, Serialize, Deserialize)]
pub struct JointState {
    #[prost(string, tag = "1")]
    pub name: String,
    #[prost(double, tag = "2")]
    pub position: f64,
    #[prost(double, tag = "3")]
    pub velocity: f64,
}

/// A timestamped telemetry frame.
#[derive(Clone, PartialEq, Message, Serialize, Deserialize)]
pub struct TelemetryFrame {
    #[prost(uint64, tag = "1")]
    pub timestamp_us: u64,
    #[prost(message, optional, tag = "2")]
    pub pose: Option<Pose>,
    #[prost(message, repeated, tag = "3")]
    pub joints: Vec<JointState>,
}

#[derive(Debug, thiserror::Error)]
pub enum TelemetryError {
    #[error("protobuf decode failed: {0}")]
    Decode(#[from] prost::DecodeError),
    #[error("json failed: {0}")]
    Json(#[from] serde_json::Error),
    #[error("frame has {0} joints, limit is {1}")]
    TooManyJoints(usize, usize),
}

/// Encodes a frame to protobuf bytes.
pub fn encode(frame: &TelemetryFrame) -> Vec<u8> {
    frame.encode_to_vec()
}

/// Decodes protobuf bytes and checks the frame against the limits in `tuning`.
pub fn decode(bytes: &[u8]) -> Result<TelemetryFrame, TelemetryError> {
    let frame = TelemetryFrame::decode(bytes)?;
    validate(&frame)?;
    Ok(frame)
}

/// Parses a JSON frame and checks it against the limits in `tuning`.
pub fn from_json(text: &str) -> Result<TelemetryFrame, TelemetryError> {
    let frame: TelemetryFrame = serde_json::from_str(text)?;
    validate(&frame)?;
    Ok(frame)
}

pub fn to_json(frame: &TelemetryFrame) -> Result<String, TelemetryError> {
    Ok(serde_json::to_string(frame)?)
}

fn validate(frame: &TelemetryFrame) -> Result<(), TelemetryError> {
    if frame.joints.len() > tuning::MAX_JOINTS {
        return Err(TelemetryError::TooManyJoints(frame.joints.len(), tuning::MAX_JOINTS));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> TelemetryFrame {
        TelemetryFrame {
            timestamp_us: 1_000,
            pose: Some(Pose { x: 1.0, y: 2.0, theta: 0.5 }),
            joints: vec![JointState { name: "shoulder".into(), position: 0.1, velocity: 0.0 }],
        }
    }

    #[test]
    fn protobuf_round_trip() {
        let frame = sample();
        assert_eq!(decode(&encode(&frame)).unwrap(), frame);
    }

    #[test]
    fn json_round_trip() {
        let frame = sample();
        assert_eq!(from_json(&to_json(&frame).unwrap()).unwrap(), frame);
    }

    #[test]
    fn rejects_too_many_joints() {
        let mut frame = sample();
        frame.joints = vec![JointState::default(); tuning::MAX_JOINTS + 1];
        assert!(matches!(decode(&encode(&frame)), Err(TelemetryError::TooManyJoints(_, _))));
    }
}
