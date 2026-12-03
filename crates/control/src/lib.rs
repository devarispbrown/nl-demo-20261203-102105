//! Path following: a PID controller steering a point robot along a
//! waypoint path produced by `planner`.

pub mod arm;
pub mod tuning;

use nalgebra::Vector2;

/// Scalar PID controller.
#[derive(Clone, Debug)]
pub struct Pid {
    kp: f64,
    ki: f64,
    kd: f64,
    integral: f64,
    prev_error: Option<f64>,
}

impl Pid {
    pub fn new(kp: f64, ki: f64, kd: f64) -> Self {
        Pid { kp, ki, kd, integral: 0.0, prev_error: None }
    }

    pub fn from_tuning() -> Self {
        Pid::new(tuning::KP, tuning::KI, tuning::KD)
    }

    pub fn step(&mut self, error: f64, dt: f64) -> f64 {
        self.integral += error * dt;
        let derivative = self.prev_error.map_or(0.0, |prev| (error - prev) / dt);
        self.prev_error = Some(error);
        self.kp * error + self.ki * self.integral + self.kd * derivative
    }
}

/// Drives toward each waypoint in turn. Returns the positions visited.
pub fn follow(path: &[Vector2<f64>], dt: f64, max_steps: usize) -> Vec<Vector2<f64>> {
    let Some(&start) = path.first() else { return Vec::new() };
    let mut position = start;
    let mut pid = Pid::from_tuning();
    let mut target = 1;
    let mut trace = vec![position];
    for _ in 0..max_steps {
        if target >= path.len() {
            break;
        }
        let offset = path[target] - position;
        let distance = offset.norm();
        if distance < 0.05 {
            target += 1;
            continue;
        }
        let speed = pid.step(distance, dt).clamp(0.0, tuning::MAX_SPEED);
        position += offset / distance * (speed * dt).min(distance);
        trace.push(position);
    }
    trace
}

/// Cross-track error: largest distance from any visited position to the path.
pub fn max_deviation(path: &[Vector2<f64>], trace: &[Vector2<f64>]) -> f64 {
    trace
        .iter()
        .map(|p| path.iter().map(|q| (p - q).norm()).fold(f64::INFINITY, f64::min))
        .fold(0.0, f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;
    use planner::{plan, smooth, Grid};

    #[test]
    fn pid_proportional_term() {
        let mut pid = Pid::new(2.0, 0.0, 0.0);
        assert_relative_eq!(pid.step(1.5, 0.1), 3.0);
    }

    #[test]
    fn reaches_the_goal_of_a_planned_path() {
        let grid = Grid::with_obstacles(30, 30, 0.15, 3);
        let cells = plan(&grid, (0, 0), (29, 29)).or_else(|| plan(&Grid::empty(30, 30), (0, 0), (29, 29))).unwrap();
        let path = smooth(&cells, 20);
        let trace = follow(&path, 0.05, 20_000);
        assert!((trace.last().unwrap() - path.last().unwrap()).norm() < 0.1);
        assert!(max_deviation(&path, &trace) < 1.0);
    }

    #[test]
    fn empty_path_gives_empty_trace() {
        assert!(follow(&[], 0.1, 10).is_empty());
    }
}
