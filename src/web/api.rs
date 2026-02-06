//! REST API endpoints
//!
//! Provides HTTP endpoints for bot status, game state, and replay management.

use std::sync::Arc;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::Serialize;
use tracing::info;

use crate::replay::{ReplayDownloader, parse_replay, ParsedReplay};
use super::AppState;

/// Bot status response
#[derive(Debug, Serialize)]
pub struct StatusResponse {
    pub status: String,
    pub version: String,
    pub in_game: bool,
    pub current_turn: Option<u32>,
    pub replay_id: Option<String>,
}

/// Get bot status
pub async fn get_status(
    State(state): State<Arc<AppState>>,
) -> Json<StatusResponse> {
    let game = state.current_game.read();
    
    Json(StatusResponse {
        status: "running".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        in_game: game.is_some(),
        current_turn: game.as_ref().map(|g| g.turn),
        replay_id: game.as_ref().map(|g| g.replay_id.clone()),
    })
}

/// Get current game state
pub async fn get_game_state(
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    match state.current_game.read().clone() {
        Some(game) => Json(GameStateResponse {
            success: true,
            game: Some(game),
            error: None,
        }).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(GameStateResponse {
                success: false,
                game: None,
                error: Some("No active game".to_string()),
            }),
        ).into_response(),
    }
}

#[derive(Debug, Serialize)]
pub struct GameStateResponse {
    pub success: bool,
    pub game: Option<crate::game::GameState>,
    pub error: Option<String>,
}

/// List available replays
pub async fn list_replays(
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    let downloader = ReplayDownloader::new(&state.replay_dir);
    
    match downloader.list_downloaded().await {
        Ok(replays) => Json(ReplayListResponse {
            success: true,
            replays,
            error: None,
        }).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ReplayListResponse {
                success: false,
                replays: vec![],
                error: Some(e.to_string()),
            }),
        ).into_response(),
    }
}

#[derive(Debug, Serialize)]
pub struct ReplayListResponse {
    pub success: bool,
    pub replays: Vec<String>,
    pub error: Option<String>,
}

/// Get replay data
pub async fn get_replay(
    State(state): State<Arc<AppState>>,
    Path(replay_id): Path<String>,
) -> impl IntoResponse {
    let file_path = format!("{}/{}.gior", state.replay_dir, replay_id);
    
    match tokio::fs::read(&file_path).await {
        Ok(data) => {
            match parse_replay(&data) {
                Ok(parsed) => Json(ReplayResponse {
                    success: true,
                    replay: Some(ReplayData::from_parsed(&parsed)),
                    error: None,
                }).into_response(),
                Err(e) => (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ReplayResponse {
                        success: false,
                        replay: None,
                        error: Some(format!("Failed to parse replay: {}", e)),
                    }),
                ).into_response(),
            }
        }
        Err(_) => (
            StatusCode::NOT_FOUND,
            Json(ReplayResponse {
                success: false,
                replay: None,
                error: Some("Replay not found".to_string()),
            }),
        ).into_response(),
    }
}

#[derive(Debug, Serialize)]
pub struct ReplayResponse {
    pub success: bool,
    pub replay: Option<ReplayData>,
    pub error: Option<String>,
}

/// Simplified replay data for API response
#[derive(Debug, Serialize)]
pub struct ReplayData {
    pub id: String,
    pub width: usize,
    pub height: usize,
    pub usernames: Vec<Option<String>>,
    pub total_turns: u32,
    pub moves: Vec<MoveData>,
    pub initial_map: MapData,
}

#[derive(Debug, Serialize)]
pub struct MoveData {
    pub turn: u32,
    pub player: u8,
    pub from: usize,
    pub to: usize,
    pub is_half: bool,
}

#[derive(Debug, Serialize)]
pub struct MapData {
    pub width: usize,
    pub height: usize,
    pub terrain: Vec<i8>,
    pub armies: Vec<i32>,
    pub cities: Vec<usize>,
    pub generals: Vec<i32>,
    pub mountains: Vec<usize>,
}

impl ReplayData {
    pub fn from_parsed(replay: &ParsedReplay) -> Self {
        let map = &replay.initial_map;
        
        // Extract terrain as simple values
        let terrain: Vec<i8> = map.tiles.iter().map(|t| {
            match t.terrain {
                crate::game::Terrain::Empty => 0,
                crate::game::Terrain::Mountain => -2,
                crate::game::Terrain::City => -1,
                crate::game::Terrain::General => 1,
                crate::game::Terrain::Swamp => -3,
                crate::game::Terrain::Fog => -4,
                crate::game::Terrain::FogObstacle => -5,
            }
        }).collect();
        
        let armies: Vec<i32> = map.tiles.iter().map(|t| t.army).collect();
        
        // Find mountains
        let mountains: Vec<usize> = map.tiles.iter()
            .enumerate()
            .filter(|(_, t)| matches!(t.terrain, crate::game::Terrain::Mountain))
            .map(|(i, _)| i)
            .collect();

        Self {
            id: replay.id.clone(),
            width: replay.width,
            height: replay.height,
            usernames: replay.usernames.clone(),
            total_turns: replay.total_turns,
            moves: replay.moves.iter().map(|m| MoveData {
                turn: m.turn,
                player: m.player,
                from: m.from,
                to: m.to,
                is_half: m.is_half,
            }).collect(),
            initial_map: MapData {
                width: map.width,
                height: map.height,
                terrain,
                armies,
                cities: map.cities.clone(),
                generals: map.generals.clone(),
                mountains,
            },
        }
    }
}

/// Download a replay
pub async fn download_replay(
    State(state): State<Arc<AppState>>,
    Path(replay_id): Path<String>,
) -> impl IntoResponse {
    let downloader = ReplayDownloader::new(&state.replay_dir);
    
    match downloader.download_to_file(&replay_id).await {
        Ok(path) => {
            info!("Downloaded replay {} to {}", replay_id, path);
            Json(DownloadResponse {
                success: true,
                path: Some(path),
                error: None,
            }).into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(DownloadResponse {
                success: false,
                path: None,
                error: Some(e.to_string()),
            }),
        ).into_response(),
    }
}

#[derive(Debug, Serialize)]
pub struct DownloadResponse {
    pub success: bool,
    pub path: Option<String>,
    pub error: Option<String>,
}
