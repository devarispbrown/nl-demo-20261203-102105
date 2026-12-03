//! HTTP ingest for robot telemetry: robots POST JSON frames, operators read
//! a summary.

pub mod tuning;

use axum::extract::{DefaultBodyLimit, State};
use axum::http::{header, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use telemetry::TelemetryFrame;
use tower_http::compression::CompressionLayer;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;

#[derive(Default)]
struct Store {
    frames: u64,
    last: Option<TelemetryFrame>,
    /// Recent (x, y) positions, oldest first, at most tuning::TRACK_POINTS.
    track: VecDeque<(f64, f64)>,
}

#[derive(Clone, Default)]
pub struct AppState(Arc<Mutex<Store>>);

#[derive(Debug, Serialize, serde::Deserialize, PartialEq)]
pub struct Summary {
    pub frames: u64,
    pub last_timestamp_us: Option<u64>,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/telemetry", post(ingest))
        .route("/summary", get(summary))
        .route("/track.png", get(track_png))
        .layer(DefaultBodyLimit::max(tuning::MAX_BODY_BYTES))
        .layer(CompressionLayer::new())
        // No cross-origin access: robots and operators call this API directly.
        .layer(CorsLayer::new())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn ingest(State(state): State<AppState>, body: String) -> Result<StatusCode, (StatusCode, String)> {
    let frame = telemetry::from_json(&body).map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    tracing::debug!(timestamp_us = frame.timestamp_us, "frame received");
    let mut store = state.0.lock().unwrap();
    store.frames += 1;
    if let Some(pose) = &frame.pose {
        if store.track.len() == tuning::TRACK_POINTS {
            store.track.pop_front();
        }
        store.track.push_back((pose.x, pose.y));
    }
    store.last = Some(frame);
    Ok(StatusCode::ACCEPTED)
}

async fn summary(State(state): State<AppState>) -> Json<Summary> {
    let store = state.0.lock().unwrap();
    Json(Summary { frames: store.frames, last_timestamp_us: store.last.as_ref().map(|f| f.timestamp_us) })
}

/// Renders the recent track as a PNG: one white pixel per position, scaled to fit.
pub fn render_track(track: &[(f64, f64)], size: u32) -> Vec<u8> {
    let mut img = image::RgbImage::new(size, size);
    if !track.is_empty() {
        let (min_x, max_x) = track.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.0), hi.max(p.0)));
        let (min_y, max_y) = track.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
        let span = (max_x - min_x).max(max_y - min_y).max(1e-9);
        let scale = (size - 1) as f64 / span;
        for &(x, y) in track {
            let px = ((x - min_x) * scale) as u32;
            let py = (size - 1) - ((y - min_y) * scale) as u32;
            img.put_pixel(px, py, image::Rgb([255, 255, 255]));
        }
    }
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).expect("PNG encode to memory");
    out.into_inner()
}

async fn track_png(State(state): State<AppState>) -> impl IntoResponse {
    let track: Vec<(f64, f64)> = state.0.lock().unwrap().track.iter().copied().collect();
    ([(header::CONTENT_TYPE, "image/png")], render_track(&track, tuning::TRACK_IMAGE_SIZE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{to_bytes, Body};
    use axum::http::Request;
    use tower::ServiceExt;

    async fn call(app: Router, req: Request<Body>) -> (StatusCode, Vec<u8>) {
        let resp = app.oneshot(req).await.unwrap();
        let status = resp.status();
        (status, to_bytes(resp.into_body(), usize::MAX).await.unwrap().to_vec())
    }

    #[tokio::test]
    async fn health() {
        let (status, body) = call(router(AppState::default()), Request::get("/healthz").body(Body::empty()).unwrap()).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, b"ok");
    }

    #[tokio::test]
    async fn ingest_then_summary() {
        let state = AppState::default();
        let frame = r#"{"timestamp_us":42,"pose":{"x":1.0,"y":2.0,"theta":0.0},"joints":[]}"#;
        let (status, _) = call(router(state.clone()), Request::post("/telemetry").body(Body::from(frame)).unwrap()).await;
        assert_eq!(status, StatusCode::ACCEPTED);
        let (status, body) = call(router(state), Request::get("/summary").body(Body::empty()).unwrap()).await;
        assert_eq!(status, StatusCode::OK);
        let summary: Summary = serde_json::from_slice(&body).unwrap();
        assert_eq!(summary, Summary { frames: 1, last_timestamp_us: Some(42) });
    }

    #[test]
    fn track_renders_as_png() {
        let png = render_track(&[(0.0, 0.0), (1.0, 1.0), (2.0, 0.5)], 64);
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!((img.width(), img.height()), (64, 64));
    }

    #[tokio::test]
    async fn rejects_bad_json() {
        let (status, _) = call(router(AppState::default()), Request::post("/telemetry").body(Body::from("nope")).unwrap()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
}
