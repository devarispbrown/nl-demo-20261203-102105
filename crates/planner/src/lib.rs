//! Grid path planning (A*) and path smoothing for a mobile base.

pub mod footprint;
pub mod tuning;

use nalgebra::Vector2;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

pub type Cell = (usize, usize);

/// Occupancy grid. `true` means blocked.
#[derive(Clone, Debug)]
pub struct Grid {
    pub width: usize,
    pub height: usize,
    blocked: Vec<bool>,
}

impl Grid {
    pub fn empty(width: usize, height: usize) -> Self {
        Grid { width, height, blocked: vec![false; width * height] }
    }

    /// Random obstacles from a fixed seed, so runs are reproducible.
    pub fn with_obstacles(width: usize, height: usize, density: f64, seed: u64) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let mut grid = Grid::empty(width, height);
        for cell in grid.blocked.iter_mut() {
            *cell = rng.random::<f64>() < density;
        }
        grid
    }

    pub fn set_blocked(&mut self, cell: Cell, blocked: bool) {
        let i = self.index(cell);
        self.blocked[i] = blocked;
    }

    pub fn is_free(&self, cell: Cell) -> bool {
        cell.0 < self.width && cell.1 < self.height && !self.blocked[self.index(cell)]
    }

    fn index(&self, cell: Cell) -> usize {
        cell.1 * self.width + cell.0
    }

    fn neighbors(&self, cell: Cell) -> impl Iterator<Item = (Cell, f64)> + '_ {
        const STEPS: [(i64, i64, f64); 8] = [
            (1, 0, 1.0), (-1, 0, 1.0), (0, 1, 1.0), (0, -1, 1.0),
            (1, 1, std::f64::consts::SQRT_2), (1, -1, std::f64::consts::SQRT_2),
            (-1, 1, std::f64::consts::SQRT_2), (-1, -1, std::f64::consts::SQRT_2),
        ];
        STEPS.iter().filter_map(move |&(dx, dy, cost)| {
            let x = cell.0 as i64 + dx;
            let y = cell.1 as i64 + dy;
            if x < 0 || y < 0 {
                return None;
            }
            let next = (x as usize, y as usize);
            self.is_free(next).then_some((next, cost))
        })
    }
}

#[derive(PartialEq)]
struct Open {
    f: f64,
    cell: Cell,
}

impl Eq for Open {}

impl Ord for Open {
    fn cmp(&self, other: &Self) -> Ordering {
        // Min-heap on f; ties broken by cell so the order is deterministic.
        other.f.total_cmp(&self.f).then_with(|| other.cell.cmp(&self.cell))
    }
}

impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn heuristic(a: Cell, b: Cell) -> f64 {
    let d = Vector2::new(a.0 as f64 - b.0 as f64, a.1 as f64 - b.1 as f64);
    d.norm()
}

/// A* from `start` to `goal`. Returns the cells on the path, inclusive.
pub fn plan(grid: &Grid, start: Cell, goal: Cell) -> Option<Vec<Cell>> {
    if !grid.is_free(start) || !grid.is_free(goal) {
        return None;
    }
    let mut open = BinaryHeap::new();
    let mut came_from: HashMap<Cell, Cell> = HashMap::new();
    let mut g: HashMap<Cell, f64> = HashMap::new();
    g.insert(start, 0.0);
    open.push(Open { f: heuristic(start, goal), cell: start });

    while let Some(Open { cell, .. }) = open.pop() {
        if cell == goal {
            let mut path = vec![cell];
            let mut current = cell;
            while let Some(&prev) = came_from.get(&current) {
                path.push(prev);
                current = prev;
            }
            path.reverse();
            return Some(path);
        }
        let g_here = g[&cell];
        for (next, cost) in grid.neighbors(cell) {
            let tentative = g_here + cost;
            if tentative < *g.get(&next).unwrap_or(&f64::INFINITY) {
                came_from.insert(next, cell);
                g.insert(next, tentative);
                open.push(Open { f: tentative + heuristic(next, goal), cell: next });
            }
        }
    }
    None
}

/// Plans from `start` to each goal in parallel (rayon). Results keep goal order.
pub fn plan_many(grid: &Grid, start: Cell, goals: &[Cell]) -> Vec<Option<Vec<Cell>>> {
    goals.par_iter().map(|&goal| plan(grid, start, goal)).collect()
}

/// Gradient smoothing of a grid path into continuous waypoints.
pub fn smooth(path: &[Cell], iterations: usize) -> Vec<Vector2<f64>> {
    let original: Vec<Vector2<f64>> =
        path.iter().map(|&(x, y)| Vector2::new(x as f64, y as f64)).collect();
    let mut points = original.clone();
    for _ in 0..iterations {
        for i in 1..points.len().saturating_sub(1) {
            let pull_data = (original[i] - points[i]) * tuning::DATA_WEIGHT;
            let pull_neighbors =
                (points[i - 1] + points[i + 1] - points[i] * 2.0) * tuning::SMOOTHING_WEIGHT;
            points[i] += pull_data + pull_neighbors;
        }
    }
    points
}

pub fn path_length(points: &[Vector2<f64>]) -> f64 {
    points.windows(2).map(|w| (w[1] - w[0]).norm()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    #[test]
    fn straight_line_on_empty_grid() {
        let grid = Grid::empty(10, 10);
        let path = plan(&grid, (0, 0), (9, 0)).unwrap();
        assert_eq!(path.len(), 10);
        assert_relative_eq!(path_length(&smooth(&path, 0)), 9.0);
    }

    #[test]
    fn routes_around_a_wall() {
        let mut grid = Grid::empty(10, 10);
        for y in 0..9 {
            grid.set_blocked((5, y), true);
        }
        let path = plan(&grid, (0, 0), (9, 0)).unwrap();
        assert!(path.iter().all(|&c| grid.is_free(c)));
        assert!(path.contains(&(5, 9)));
    }

    #[test]
    fn no_path_when_goal_is_walled_off() {
        let mut grid = Grid::empty(5, 5);
        for y in 0..5 {
            grid.set_blocked((2, y), true);
        }
        assert!(plan(&grid, (0, 0), (4, 4)).is_none());
    }

    #[test]
    fn smoothing_keeps_endpoints_and_shortens_zigzags() {
        let path = vec![(0, 0), (1, 1), (2, 0), (3, 1), (4, 0)];
        let smoothed = smooth(&path, 50);
        assert_eq!(smoothed[0], Vector2::new(0.0, 0.0));
        assert_eq!(smoothed[4], Vector2::new(4.0, 0.0));
        assert!(path_length(&smoothed) < path_length(&smooth(&path, 0)));
    }

    #[test]
    fn plan_many_matches_sequential() {
        let grid = Grid::with_obstacles(40, 40, 0.2, 9);
        let goals: Vec<Cell> = (0..16).map(|i| (39 - i, 39)).collect();
        let parallel = plan_many(&grid, (0, 0), &goals);
        let sequential: Vec<_> = goals.iter().map(|&g| plan(&grid, (0, 0), g)).collect();
        assert_eq!(parallel, sequential);
    }

    #[test]
    fn obstacles_are_reproducible() {
        let a = Grid::with_obstacles(20, 20, 0.2, 7);
        let b = Grid::with_obstacles(20, 20, 0.2, 7);
        assert_eq!(a.blocked, b.blocked);
    }
}
