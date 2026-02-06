//! WebSocket handler for real-time game updates
//!
//! Manages WebSocket connections and broadcasts game state updates.

use std::sync::Arc;
use axum::{
    extract::{State, WebSocketUpgrade, ws::{WebSocket, Message}},
    response::IntoResponse,
};
use futures::{SinkExt, StreamExt};
use serde::{Serialize, Deserialize};
use tokio::sync::broadcast;
use tracing::{debug, error, info, warn};

use crate::client::BotEvent;
use crate::game::GameState;
use super::AppState;

/// Message types sent to WebSocket clients
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WsOutMessage {
    /// Current game state
    GameState {
        state: GameState,
    },
    /// Game started
    GameStarted {
        replay_id: String,
        player_index: u8,
    },
    /// Game ended
    GameEnded {
        won: bool,
        replay_id: Option<String>,
    },
    /// Action taken by bot
    ActionTaken {
        from: usize,
        to: usize,
        is_half: bool,
    },
    /// Bot state changed
    BotStateChanged {
        state: String,
    },
    /// Error
    Error {
        message: String,
    },
    /// Pong response
    Pong,
}

/// Message types received from WebSocket clients
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WsInMessage {
    /// Subscribe to updates
    Subscribe,
    /// Request current state
    GetState,
    /// Ping
    Ping,
}

/// Handle WebSocket upgrade request
pub async fn websocket_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

/// Handle an individual WebSocket connection
async fn handle_socket(socket: WebSocket, state: Arc<AppState>) {
    let (mut sender, mut receiver) = socket.split();
    
    // Subscribe to bot events
    let mut bot_rx = state.bot_events.subscribe();

    info!("WebSocket client connected");

    // Send current game state if available
    {
        let game_state = state.current_game.read().clone();
        if let Some(gs) = game_state {
            let msg = WsOutMessage::GameState { state: gs };
            if let Ok(json) = serde_json::to_string(&msg) {
                let _ = sender.send(Message::Text(json)).await;
            }
        }
    }

    // Use channels for communication between tasks
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(100);
    let tx_clone = tx.clone();
    
    // Spawn task to forward bot events
    let event_task = tokio::spawn(async move {
        loop {
            match bot_rx.recv().await {
                Ok(event) => {
                    let msg = match event {
                        BotEvent::GameUpdated(state) => {
                            WsOutMessage::GameState { state: (*state).clone() }
                        }
                        BotEvent::GameStarted { replay_id, player_index } => {
                            WsOutMessage::GameStarted { replay_id, player_index }
                        }
                        BotEvent::GameEnded { won, replay_id } => {
                            WsOutMessage::GameEnded { won, replay_id }
                        }
                        BotEvent::ActionTaken(action) => {
                            WsOutMessage::ActionTaken {
                                from: action.from,
                                to: action.to,
                                is_half: action.is_half,
                            }
                        }
                        BotEvent::StateChanged(bot_state) => {
                            WsOutMessage::BotStateChanged {
                                state: format!("{:?}", bot_state),
                            }
                        }
                        BotEvent::Error(message) => {
                            WsOutMessage::Error { message }
                        }
                    };

                    if let Ok(json) = serde_json::to_string(&msg) {
                        if tx_clone.send(json).await.is_err() {
                            break;
                        }
                    }
                }
                Err(broadcast::error::RecvError::Closed) => {
                    break;
                }
                Err(broadcast::error::RecvError::Lagged(n)) => {
                    warn!("WebSocket lagged {} events", n);
                }
            }
        }
    });

    // Spawn task to send messages to client
    let send_task = tokio::spawn(async move {
        while let Some(json) = rx.recv().await {
            if sender.send(Message::Text(json)).await.is_err() {
                break;
            }
        }
    });

    // Handle incoming messages
    while let Some(result) = receiver.next().await {
        match result {
            Ok(Message::Text(text)) => {
                match serde_json::from_str::<WsInMessage>(&text) {
                    Ok(msg) => {
                        let response = match msg {
                            WsInMessage::Subscribe => {
                                debug!("Client subscribed to updates");
                                None
                            }
                            WsInMessage::GetState => {
                                let gs = state.current_game.read().clone();
                                gs.map(|s| WsOutMessage::GameState { state: s })
                            }
                            WsInMessage::Ping => {
                                Some(WsOutMessage::Pong)
                            }
                        };

                        if let Some(response) = response {
                            if let Ok(json) = serde_json::to_string(&response) {
                                if tx.send(json).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                    Err(e) => {
                        debug!("Invalid WebSocket message: {}", e);
                    }
                }
            }
            Ok(Message::Close(_)) => {
                info!("WebSocket client disconnected");
                break;
            }
            Ok(Message::Ping(_data)) => {
                if tx.send(serde_json::to_string(&WsOutMessage::Pong).unwrap_or_default()).await.is_err() {
                    break;
                }
            }
            Err(e) => {
                error!("WebSocket error: {}", e);
                break;
            }
            _ => {}
        }
    }

    // Clean up
    event_task.abort();
    send_task.abort();
    info!("WebSocket connection closed");
}
