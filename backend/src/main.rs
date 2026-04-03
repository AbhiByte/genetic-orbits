mod api;
mod optimizer;
mod physics;
mod trajectory;

use std::{collections::HashMap, sync::Arc};

use axum::{
    routing::{delete, get, post},
    Router,
};
use serde::Serialize;
use tokio::sync::{broadcast, Mutex, RwLock};
use tokio_util::sync::CancellationToken;
use tower_http::cors::CorsLayer;
use uuid::Uuid;

use optimizer::{pareto::ParetoFront, runner::{run_optimization, GenerationUpdate, RunConfig}};
use trajectory::trajectory::Trajectory;

// ── Shared app state ──────────────────────────────────────────────────────────

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

struct Inner {
    runs: RwLock<HashMap<Uuid, RunHandle>>,
}

struct RunHandle {
    status:     Arc<Mutex<RunStatus>>,
    tx:         broadcast::Sender<GenerationUpdate>,
    cancel:     CancellationToken,
    pareto:     Arc<Mutex<ParetoFront>>,
    start_time: std::time::Instant,
}

#[derive(Clone, Serialize)]
pub struct RunStatus {
    pub run_id:     Uuid,
    pub status:     String,  // "running" | "completed" | "cancelled" | "error"
    pub generation: usize,
    pub elapsed_ms: u64,
}

impl AppState {
    fn new() -> Self {
        Self(Arc::new(Inner {
            runs: RwLock::new(HashMap::new()),
        }))
    }

    pub async fn start_run(&self, run_id: Uuid, config: RunConfig) {
        let (tx, _rx) = broadcast::channel::<GenerationUpdate>(256);
        let cancel     = CancellationToken::new();
        let pareto     = Arc::new(Mutex::new(ParetoFront::default()));
        let status     = Arc::new(Mutex::new(RunStatus {
            run_id,
            status:     "running".into(),
            generation: 0,
            elapsed_ms: 0,
        }));

        let handle = RunHandle {
            status:     status.clone(),
            tx:         tx.clone(),
            cancel:     cancel.clone(),
            pareto:     pareto.clone(),
            start_time: std::time::Instant::now(),
        };

        self.0.runs.write().await.insert(run_id, handle);

        // Spawn the optimization in a blocking thread (CPU-bound).
        let status_clone = status.clone();
        let pareto_clone = pareto.clone();
        let cancel_clone = cancel.clone();

        tokio::task::spawn_blocking(move || {
            let final_front = run_optimization(
                run_id,
                config,
                cancel_clone.clone(),
                Box::new(move |update| {
                    // Update status
                    let gen = update.generation;
                    let elapsed = update.elapsed_ms;
                    let status_ref = status_clone.clone();
                    tokio::runtime::Handle::current().block_on(async move {
                        let mut s = status_ref.lock().await;
                        s.generation = gen;
                        s.elapsed_ms = elapsed;
                    });
                    // Broadcast to WebSocket subscribers (ignore if no subscribers)
                    let _ = tx.send(update);
                }),
            );

            // Store final Pareto front
            tokio::runtime::Handle::current().block_on(async move {
                let mut p = pareto_clone.lock().await;
                *p = final_front;
                let mut s = status.lock().await;
                s.status = if cancel_clone.is_cancelled() { "cancelled" } else { "completed" }.into();
            });
        });
    }

    pub async fn cancel_run(&self, run_id: Uuid) {
        if let Some(handle) = self.0.runs.read().await.get(&run_id) {
            handle.cancel.cancel();
        }
    }

    pub async fn get_status(&self, run_id: Uuid) -> Option<RunStatus> {
        let (status_arc, start) = {
            let runs = self.0.runs.read().await;
            let h = runs.get(&run_id)?;
            (h.status.clone(), h.start_time)
        };
        let mut s = status_arc.lock().await;
        s.elapsed_ms = start.elapsed().as_millis() as u64;
        Some(s.clone())
    }

    pub async fn get_pareto(&self, run_id: Uuid) -> Option<ParetoFront> {
        let pareto_arc = {
            let runs = self.0.runs.read().await;
            runs.get(&run_id)?.pareto.clone()
        };
        let result = pareto_arc.lock().await.clone();
        Some(result)
    }

    pub async fn get_trajectory(&self, run_id: Uuid, traj_id: Uuid) -> Option<Trajectory> {
        let pareto_arc = {
            let runs = self.0.runs.read().await;
            runs.get(&run_id)?.pareto.clone()
        };
        let front = pareto_arc.lock().await;
        let result = front.trajectories.iter().find(|t| t.id == traj_id).cloned();
        result
    }

    pub async fn subscribe(&self, run_id: Uuid) -> Option<broadcast::Receiver<GenerationUpdate>> {
        let runs = self.0.runs.read().await;
        runs.get(&run_id).map(|h| h.tx.subscribe())
    }
}

// ── Entry point ───────────────────────────────────────────────────────────────

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "genetic_orbits_backend=debug,tower_http=info".parse().unwrap()),
        )
        .init();

    let state = AppState::new();

    let app = Router::new()
        .route("/api/run",                          post(api::rest::start_run))
        .route("/api/run/:id/status",               get(api::rest::get_status))
        .route("/api/run/:id",                      delete(api::rest::stop_run))
        .route("/api/run/:id/pareto",               get(api::rest::get_pareto))
        .route("/api/run/:id/trajectory/:tid",      get(api::rest::get_trajectory))
        .route("/api/run/:id/stream",               get(api::ws::ws_handler))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3001").await.unwrap();
    tracing::info!("Backend listening on http://0.0.0.0:3001");
    axum::serve(listener, app).await.unwrap();
}
