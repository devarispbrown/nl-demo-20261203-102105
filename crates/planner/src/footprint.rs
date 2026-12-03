//! Robot footprint collision checks with parry2d (f64). The base is a disc;
//! each blocked grid cell is a unit square. A cell is usable only when the
//! disc centered on it touches no blocked cell.

use crate::{Cell, Grid};
use parry2d_f64::math::{Pose, Vector};
use parry2d_f64::query;
use parry2d_f64::shape::{Ball, Cuboid};

/// True when a disc of `radius` centered on `cell` overlaps no blocked cell.
pub fn footprint_free(grid: &Grid, cell: Cell, radius: f64) -> bool {
    if !grid.is_free(cell) {
        return false;
    }
    let robot = Ball::new(radius);
    let robot_pose = Pose::translation(cell.0 as f64, cell.1 as f64);
    let block = Cuboid::new(Vector::new(0.5, 0.5));
    let reach = radius.ceil() as i64 + 1;
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            let (x, y) = (cell.0 as i64 + dx, cell.1 as i64 + dy);
            if x < 0 || y < 0 || x as usize >= grid.width || y as usize >= grid.height {
                continue;
            }
            let other = (x as usize, y as usize);
            if grid.is_free(other) {
                continue;
            }
            let pose = Pose::translation(x as f64, y as f64);
            if query::intersection_test(&robot_pose, &robot, &pose, &block).unwrap_or(true) {
                return false;
            }
        }
    }
    true
}

/// A grid where every cell the footprint cannot occupy is blocked.
pub fn inflate(grid: &Grid, radius: f64) -> Grid {
    let mut out = grid.clone();
    for y in 0..grid.height {
        for x in 0..grid.width {
            if !footprint_free(grid, (x, y), radius) {
                out.set_blocked((x, y), true);
            }
        }
    }
    out
}

/// A* for a disc-shaped base of `radius`.
pub fn plan_with_footprint(grid: &Grid, start: Cell, goal: Cell, radius: f64) -> Option<Vec<Cell>> {
    crate::plan(&inflate(grid, radius), start, goal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_robot_passes_a_one_cell_gap_but_wide_robot_does_not() {
        let mut grid = Grid::empty(9, 9);
        for y in 0..9 {
            if y != 4 {
                grid.set_blocked((4, y), true);
            }
        }
        assert!(crate::plan(&grid, (0, 4), (8, 4)).is_some());
        assert!(plan_with_footprint(&grid, (0, 4), (8, 4), 0.8).is_none());
    }

    #[test]
    fn open_space_is_free() {
        let grid = Grid::empty(10, 10);
        assert!(footprint_free(&grid, (5, 5), 1.5));
    }
}
