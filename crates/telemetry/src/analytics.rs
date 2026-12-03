//! Log analytics with Polars (lazy API): turn frames into a DataFrame and
//! compute summary statistics an operator asks for after a run.

use crate::TelemetryFrame;
use polars::prelude::*;

pub fn to_dataframe(frames: &[TelemetryFrame]) -> PolarsResult<DataFrame> {
    let ts: Vec<u64> = frames.iter().map(|f| f.timestamp_us).collect();
    let x: Vec<Option<f64>> = frames.iter().map(|f| f.pose.as_ref().map(|p| p.x)).collect();
    let y: Vec<Option<f64>> = frames.iter().map(|f| f.pose.as_ref().map(|p| p.y)).collect();
    let joints: Vec<u32> = frames.iter().map(|f| f.joints.len() as u32).collect();
    df!("timestamp_us" => ts, "x" => x, "y" => y, "joints" => joints)
}

/// Bounding box of all posed frames: (min_x, max_x, min_y, max_y).
pub fn bounding_box(frames: &[TelemetryFrame]) -> PolarsResult<Option<(f64, f64, f64, f64)>> {
    let out = to_dataframe(frames)?
        .lazy()
        .select([
            col("x").min().alias("min_x"),
            col("x").max().alias("max_x"),
            col("y").min().alias("min_y"),
            col("y").max().alias("max_y"),
        ])
        .collect()?;
    let get = |name: &str| -> PolarsResult<Option<f64>> { Ok(out.column(name)?.f64()?.get(0)) };
    Ok(match (get("min_x")?, get("max_x")?, get("min_y")?, get("max_y")?) {
        (Some(a), Some(b), Some(c), Some(d)) => Some((a, b, c, d)),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Pose;

    #[test]
    fn bounding_box_ignores_frames_without_pose() {
        let mut frames: Vec<TelemetryFrame> = (0..5)
            .map(|i| TelemetryFrame {
                timestamp_us: i,
                pose: Some(Pose { x: i as f64, y: -(i as f64), theta: 0.0 }),
                joints: vec![],
            })
            .collect();
        frames.push(TelemetryFrame { timestamp_us: 9, pose: None, joints: vec![] });
        assert_eq!(bounding_box(&frames).unwrap(), Some((0.0, 4.0, -4.0, 0.0)));
    }

    #[test]
    fn dataframe_has_one_row_per_frame() {
        let frames = vec![TelemetryFrame::default(); 3];
        assert_eq!(to_dataframe(&frames).unwrap().height(), 3);
    }
}
