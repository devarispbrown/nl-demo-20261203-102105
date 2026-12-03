//! Forward kinematics of a two-link planar arm described in URDF, using the
//! `k` crate (k 0.32: Chain::from(&urdf_rs::Robot), set_joint_positions,
//! update_transforms, Node::world_transform).

/// Two revolute joints about z, 1 m links, a fixed tool frame at the tip.
pub const ARM_URDF: &str = r#"<?xml version="1.0"?>
<robot name="planar_arm">
  <link name="base"/>
  <link name="upper"/>
  <link name="fore"/>
  <link name="tool"/>
  <joint name="shoulder" type="revolute">
    <parent link="base"/><child link="upper"/>
    <origin xyz="0 0 0" rpy="0 0 0"/><axis xyz="0 0 1"/>
    <limit lower="-3.2" upper="3.2" effort="10" velocity="2"/>
  </joint>
  <joint name="elbow" type="revolute">
    <parent link="upper"/><child link="fore"/>
    <origin xyz="1 0 0" rpy="0 0 0"/><axis xyz="0 0 1"/>
    <limit lower="-3.2" upper="3.2" effort="10" velocity="2"/>
  </joint>
  <joint name="tool_mount" type="fixed">
    <parent link="fore"/><child link="tool"/>
    <origin xyz="1 0 0" rpy="0 0 0"/>
  </joint>
</robot>
"#;

/// Tool position (x, y, z) in the base frame for the given joint angles.
pub fn tool_position(shoulder: f64, elbow: f64) -> Result<[f64; 3], String> {
    let robot = urdf_rs::read_from_string(ARM_URDF).map_err(|e| e.to_string())?;
    let chain: k::Chain<f64> = k::Chain::from(&robot);
    chain.set_joint_positions(&[shoulder, elbow]).map_err(|e| e.to_string())?;
    chain.update_transforms();
    let tool = chain.find("tool_mount").ok_or("no tool_mount joint")?;
    let t = tool.world_transform().ok_or("tool transform not computed")?.translation.vector;
    Ok([t.x, t.y, t.z])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_PI_2;

    fn close(a: [f64; 3], b: [f64; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
    }

    #[test]
    fn straight_arm_reaches_two_meters() {
        assert!(close(tool_position(0.0, 0.0).unwrap(), [2.0, 0.0, 0.0]));
    }

    #[test]
    fn shoulder_quarter_turn_points_up_y() {
        assert!(close(tool_position(FRAC_PI_2, 0.0).unwrap(), [0.0, 2.0, 0.0]));
    }

    #[test]
    fn elbow_quarter_turn() {
        assert!(close(tool_position(0.0, FRAC_PI_2).unwrap(), [1.0, 1.0, 0.0]));
    }
}
