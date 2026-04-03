use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    response::IntoResponse,
};
use futures_util::{SinkExt, StreamExt};
use uuid::Uuid;

use crate::AppState;

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    Path(run_id): Path<Uuid>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, state, run_id))
}

async fn handle_socket(socket: WebSocket, state: AppState, run_id: Uuid) {
    let mut rx = match state.subscribe(run_id).await {
        Some(rx) => rx,
        None => {
            let (mut sink, _) = socket.split();
            let msg = serde_json::json!({
                "type": "run_error",
                "run_id": run_id,
                "message": "run not found"
            });
            let _ = sink.send(Message::Text(msg.to_string())).await;
            return;
        }
    };

    let (mut sink, mut stream) = socket.split();

    // Spawn a task to forward incoming WS messages (client close frames, pings)
    let forward_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = stream.next().await {
            if let Message::Close(_) = msg { break; }
        }
    });

    // Stream generation updates to the client
    loop {
        match rx.recv().await {
            Ok(update) => {
                match serde_json::to_string(&update) {
                    Ok(json) => {
                        if sink.send(Message::Text(json)).await.is_err() { break; }
                    }
                    Err(e) => {
                        tracing::error!("Failed to serialize update: {}", e);
                    }
                }
                // Check if run is complete
                if update.generation == 0 { break; } // sentinel for completion
            }
            Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                tracing::warn!("WS client lagged {} messages for run {}", n, run_id);
            }
        }
    }

    forward_task.abort();
}
