//! Rigid-body check with rapier3d: drop the robot chassis onto the floor and
//! see where it comes to rest. Uses the rapier3d 0.32 step API
//! (src/pipeline/physics_pipeline.rs: PhysicsPipeline::step).

use rapier3d::prelude::*;

/// Chassis half-extents in meters (x, y, z).
pub const CHASSIS: (f32, f32, f32) = (0.4, 0.15, 0.3);
/// Floor top surface height.
pub const FLOOR_TOP: f32 = 0.0;

/// Drops the chassis from `drop_height` and returns its center height after
/// `steps` physics steps.
pub fn settle_height(drop_height: f32, steps: usize) -> f32 {
    let mut bodies = RigidBodySet::new();
    let mut colliders = ColliderSet::new();
    colliders.insert(ColliderBuilder::cuboid(50.0, 0.1, 50.0).translation(Vector::new(0.0, FLOOR_TOP - 0.1, 0.0)).build());

    let chassis = bodies.insert(RigidBodyBuilder::dynamic().translation(Vector::new(0.0, drop_height, 0.0)).build());
    colliders.insert_with_parent(
        ColliderBuilder::cuboid(CHASSIS.0, CHASSIS.1, CHASSIS.2).build(),
        chassis,
        &mut bodies,
    );

    let mut pipeline = PhysicsPipeline::new();
    let params = IntegrationParameters::default();
    let mut islands = IslandManager::new();
    let mut broad_phase = DefaultBroadPhase::new();
    let mut narrow_phase = NarrowPhase::default();
    let mut impulse_joints = ImpulseJointSet::new();
    let mut multibody_joints = MultibodyJointSet::new();
    let mut ccd = CCDSolver::new();
    let gravity = Vector::new(0.0, -9.81, 0.0);

    for _ in 0..steps {
        pipeline.step(
            gravity,
            &params,
            &mut islands,
            &mut broad_phase,
            &mut narrow_phase,
            &mut bodies,
            &mut colliders,
            &mut impulse_joints,
            &mut multibody_joints,
            &mut ccd,
            &(),
            &(),
        );
    }
    bodies[chassis].translation().y
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chassis_comes_to_rest_on_the_floor() {
        let y = settle_height(2.0, 600);
        assert!((y - (FLOOR_TOP + CHASSIS.1)).abs() < 0.05, "resting height {y}");
    }
}
