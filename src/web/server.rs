//! HTTP server for web visualization
//!
//! Provides static file serving, WebSocket endpoints, and REST API.

use std::net::SocketAddr;
use std::sync::Arc;
use axum::{
    Router,
    routing::{get, post},
};
use tower_http::cors::{CorsLayer, Any};
use tower_http::services::ServeDir;
use tokio::sync::broadcast;
use tracing::info;

use crate::client::BotEvent;
use crate::game::GameState;

use super::{api, ws_handler};

/// Shared state for the web server
pub struct AppState {
    /// Bot event receiver for broadcasting to WebSocket clients
    pub bot_events: broadcast::Sender<BotEvent>,
    /// Current game state (if any)
    pub current_game: Arc<parking_lot::RwLock<Option<GameState>>>,
    /// Replay directory
    pub replay_dir: String,
}

impl AppState {
    pub fn new(
        bot_events: broadcast::Sender<BotEvent>,
        current_game: Arc<parking_lot::RwLock<Option<GameState>>>,
        replay_dir: String,
    ) -> Self {
        Self {
            bot_events,
            current_game,
            replay_dir,
        }
    }
}

/// Web server configuration
pub struct WebServer {
    port: u16,
    static_dir: String,
}

impl WebServer {
    pub fn new(port: u16, static_dir: impl Into<String>) -> Self {
        Self {
            port,
            static_dir: static_dir.into(),
        }
    }

    /// Start the web server
    pub async fn run(
        self,
        bot_events: broadcast::Sender<BotEvent>,
        current_game: Arc<parking_lot::RwLock<Option<GameState>>>,
        replay_dir: String,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let state = Arc::new(AppState::new(bot_events, current_game, replay_dir));

        let app = Router::new()
            // WebSocket endpoint for real-time updates
            .route("/ws", get(ws_handler::websocket_handler))
            // REST API endpoints
            .route("/api/status", get(api::get_status))
            .route("/api/game", get(api::get_game_state))
            .route("/api/replays", get(api::list_replays))
            .route("/api/replays/:id", get(api::get_replay))
            .route("/api/replays/:id/download", post(api::download_replay))
            // Static files (HTML, CSS, JS)
            .nest_service("/", ServeDir::new(&self.static_dir))
            // CORS for development
            .layer(CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any))
            .with_state(state);

        let addr = SocketAddr::from(([0, 0, 0, 0], self.port));
        info!("Web server listening on http://{}", addr);

        let listener = tokio::net::TcpListener::bind(addr).await?;
        axum::serve(listener, app).await?;

        Ok(())
    }
}
