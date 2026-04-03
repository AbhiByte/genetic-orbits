use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::Serialize;
use uuid::Uuid;

use crate::AppState;
use crate::optimizer::runner::RunConfig;

// ── POST /api/run ─────────────────────────────────────────────────────────────

pub async fn start_run(
    State(state): State<AppState>,
    Json(config): Json<RunConfig>,
) -> impl IntoResponse {
    let run_id = Uuid::new_v4();
    state.start_run(run_id, config).await;
    (StatusCode::ACCEPTED, Json(serde_json::json!({ "run_id": run_id })))
}

// ── GET /api/run/:id/status ───────────────────────────────────────────────────

#[derive(Serialize)]
pub struct StatusResponse {
    pub run_id:      Uuid,
    pub status:      String,
    pub generation:  usize,
    pub elapsed_ms:  u64,
}

pub async fn get_status(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    if let Some(status) = state.get_status(id).await {
        (StatusCode::OK, Json(status)).into_response()
    } else {
        (StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": "run not found" }))).into_response()
    }
}

// ── DELETE /api/run/:id ───────────────────────────────────────────────────────

pub async fn stop_run(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    state.cancel_run(id).await;
    StatusCode::NO_CONTENT
}

// ── GET /api/run/:id/pareto ───────────────────────────────────────────────────

pub async fn get_pareto(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    if let Some(front) = state.get_pareto(id).await {
        (StatusCode::OK, Json(front)).into_response()
    } else {
        (StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": "run not found" }))).into_response()
    }
}

// ── GET /api/run/:id/trajectory/:tid ─────────────────────────────────────────

pub async fn get_trajectory(
    State(state): State<AppState>,
    Path((run_id, traj_id)): Path<(Uuid, Uuid)>,
) -> impl IntoResponse {
    if let Some(traj) = state.get_trajectory(run_id, traj_id).await {
        (StatusCode::OK, Json(traj)).into_response()
    } else {
        (StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": "trajectory not found" }))).into_response()
    }
}
