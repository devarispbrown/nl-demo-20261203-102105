//! Closed-loop mission simulation: build a world, plan, smooth, follow,
//! and record telemetry frames along the way.

pub mod physics;
pub mod tuning;

use serde::Serialize;
use telemetry::{JointState, Pose, TelemetryFrame};

#[derive(Clone, Debug)]
pub struct Mission {
    pub size: usize,
    pub obstacle_density: f64,
    pub seed: u64,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub seed: u64,
    pub reached_goal: bool,
    pub planned_cells: usize,
    pub path_length: f64,
    pub steps: usize,
    pub max_deviation: f64,
    pub frames: usize,
    pub chassis_rest_height: f32,
}

/// Runs one mission. Returns the report and the telemetry frames.
pub fn run(mission: &Mission) -> (Report, Vec<TelemetryFrame>) {
    let goal = (mission.size - 1, mission.size - 1);
    let mut grid = planner::Grid::with_obstacles(mission.size, mission.size, mission.obstacle_density, mission.seed);
    grid.set_blocked((0, 0), false);
    grid.set_blocked(goal, false);

    let Some(cells) = planner::plan(&grid, (0, 0), goal) else {
        let report = Report {
            seed: mission.seed,
            reached_goal: false,
            planned_cells: 0,
            path_length: 0.0,
            steps: 0,
            max_deviation: 0.0,
            frames: 0,
            chassis_rest_height: physics::settle_height(1.0, tuning::SETTLE_STEPS),
        };
        return (report, Vec::new());
    };
    let path = planner::smooth(&cells, tuning::SMOOTHING_ITERATIONS);
    let trace = control::follow(&path, tuning::DT, tuning::MAX_STEPS);

    let frames: Vec<TelemetryFrame> = trace
        .windows(2)
        .enumerate()
        .map(|(i, w)| {
            let heading = w[1] - w[0];
            TelemetryFrame {
                timestamp_us: (i as f64 * tuning::DT * 1e6) as u64,
                pose: Some(Pose { x: w[1].x, y: w[1].y, theta: heading.y.atan2(heading.x) }),
                joints: vec![JointState {
                    name: "drive".into(),
                    position: 0.0,
                    velocity: heading.norm() / tuning::DT,
                }],
            }
        })
        .collect();

    let end = *trace.last().unwrap();
    let report = Report {
        seed: mission.seed,
        reached_goal: (end - path.last().unwrap()).norm() < 0.1,
        planned_cells: cells.len(),
        path_length: planner::path_length(&path),
        steps: trace.len(),
        max_deviation: control::max_deviation(&path, &trace),
        frames: frames.len(),
        chassis_rest_height: physics::settle_height(1.0, tuning::SETTLE_STEPS),
    };
    (report, frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mission_reaches_goal() {
        let (report, frames) = run(&Mission { size: 40, obstacle_density: 0.1, seed: 11 });
        assert!(report.reached_goal, "{report:?}");
        assert_eq!(report.frames, frames.len());
        assert!(frames.windows(2).all(|w| w[0].timestamp_us < w[1].timestamp_us));
    }

    #[test]
    fn missions_are_deterministic() {
        let m = Mission { size: 30, obstacle_density: 0.15, seed: 5 };
        let (a, _) = run(&m);
        let (b, _) = run(&m);
        assert_eq!(a.steps, b.steps);
        assert_eq!(a.path_length, b.path_length);
    }

    #[test]
    fn frames_encode_as_protobuf() {
        let (_, frames) = run(&Mission { size: 20, obstacle_density: 0.0, seed: 1 });
        let bytes = telemetry::encode(&frames[0]);
        assert_eq!(telemetry::decode(&bytes).unwrap(), frames[0]);
    }
}
