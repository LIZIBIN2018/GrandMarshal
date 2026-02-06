//! Socket.IO message types for generals.io protocol
//!
//! Defines all message types exchanged with the game server.

use serde::{Deserialize, Serialize};

/// Server -> Client: Game has started
#[derive(Debug, Clone, Deserialize)]
pub struct GameStartMessage {
    /// Index of the player in the game (0-7)
    pub player_index: u8,
    /// Array of usernames for all players
    pub usernames: Vec<Option<String>>,
    /// Replay ID for this game
    pub replay_id: String,
    /// Chat room name
    pub chat_room: String,
    /// Team assignments (for team games)
    pub teams: Option<Vec<i8>>,
    /// Game type identifier
    pub game_type: Option<String>,
    /// Swamp flag (indicates if swamps are enabled)
    pub swamp: Option<bool>,
    /// Light fog mode
    pub light: Option<bool>,
}

/// Server -> Client: Game state update (sent every ~500ms)
#[derive(Debug, Clone, Deserialize)]
pub struct GameUpdateMessage {
    /// Current turn number
    pub turn: u32,
    /// Differential map update (terrain + armies + ownership)
    pub map_diff: Vec<i32>,
    /// Differential cities update
    pub cities_diff: Vec<i32>,
    /// Differential generals update (general positions)
    pub generals: Vec<i32>,
    /// Scores for each player [tiles, army, dead?]
    pub scores: Vec<ScoreInfo>,
    /// Star counts for each player (ranking indicator)
    pub stars: Option<Vec<f32>>,
}

/// Player score information
#[derive(Debug, Clone, Deserialize)]
pub struct ScoreInfo {
    /// Total tiles controlled
    pub tiles: i32,
    /// Total army count
    pub total: i32,
    /// Whether the player is dead
    pub dead: bool,
}

/// Server -> Client: Game has ended
#[derive(Debug, Clone, Deserialize)]
pub struct GameOverMessage {
    /// Replay ID for watching the replay
    pub replay_id: Option<String>,
}

/// Server -> Client: Game was lost
#[derive(Debug, Clone, Deserialize)]
pub struct GameLostMessage {
    /// Killer player index (who captured your general)
    pub killer: Option<u8>,
}

/// Server -> Client: Game was won
#[derive(Debug, Clone, Deserialize)]
pub struct GameWonMessage {
    /// Replay ID
    pub replay_id: Option<String>,
}

/// Server -> Client: Queue update (waiting for game)
#[derive(Debug, Clone, Deserialize)]
pub struct QueueUpdateMessage {
    /// Number of players in queue
    #[serde(rename = "numPlayers")]
    pub num_players: Option<i32>,
    /// Number of players needed to start
    #[serde(rename = "numForce")]
    pub num_force: Option<i32>,
    /// Whether the game is about to start
    #[serde(rename = "isForcing")]
    pub is_forcing: Option<bool>,
}

/// Server -> Client: Chat message
#[derive(Debug, Clone, Deserialize)]
pub struct ChatMessage {
    /// Chat room name
    pub chat_room: String,
    /// Message text
    pub text: String,
    /// Sender username
    pub username: Option<String>,
}

/// Client -> Server: Set username
#[derive(Debug, Clone, Serialize)]
pub struct SetUsernameMessage {
    pub user_id: String,
    pub username: String,
}

/// Client -> Server: Attack command
#[derive(Debug, Clone, Serialize)]
pub struct AttackMessage {
    /// Source tile index (flattened)
    pub start: usize,
    /// Destination tile index (flattened)
    pub end: usize,
    /// Whether to move only 50% of army
    pub is50: bool,
}

/// Client -> Server: Clear moves queue
#[derive(Debug, Clone, Serialize)]
pub struct ClearMovesMessage;

/// Client -> Server: Leave game
#[derive(Debug, Clone, Serialize)]
pub struct LeaveGameMessage;

/// Client -> Server: Ping (heartbeat)
#[derive(Debug, Clone, Serialize)]
pub struct PingMessage;

/// Socket.IO event names
pub mod events {
    // Server -> Client events
    pub const GAME_START: &str = "game_start";
    pub const GAME_UPDATE: &str = "game_update";
    pub const GAME_OVER: &str = "game_over";
    pub const GAME_LOST: &str = "game_lost";
    pub const GAME_WON: &str = "game_won";
    pub const QUEUE_UPDATE: &str = "queue_update";
    pub const CHAT_MESSAGE: &str = "chat_message";
    pub const PRE_GAME_START: &str = "pre_game_start";
    pub const ERROR: &str = "error_set_username";

    // Client -> Server events
    pub const SET_USERNAME: &str = "set_username";
    pub const ATTACK: &str = "attack";
    pub const CLEAR_MOVES: &str = "clear_moves";
    pub const LEAVE_GAME: &str = "leave_game";
    pub const PING: &str = "ping_tile";
    pub const STARS_AND_RANK: &str = "stars_and_rank";

    // Join events (game mode specific)
    pub const JOIN_1V1: &str = "join_1v1";
    pub const JOIN_FFA: &str = "play";
    pub const JOIN_TEAM: &str = "join_team";
    pub const JOIN_PRIVATE: &str = "join_private";
    pub const SET_FORCE_START: &str = "set_force_start";
}

/// Tile types in the game
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum TileType {
    /// Empty land (conquerable)
    Empty = -1,
    /// Mountain (impassable)
    Mountain = -2,
    /// Fog of war (unknown)
    Fog = -3,
    /// Fog over obstacle (mountain or city)
    FogObstacle = -4,
    /// Neutral city (index >= 0 means owned by player)
    City = -5,
    /// Swamp tile
    Swamp = -6,
}

impl TileType {
    /// Check if a terrain value represents a specific tile type
    pub fn from_terrain(value: i32) -> TileType {
        match value {
            -1 => TileType::Empty,
            -2 => TileType::Mountain,
            -3 => TileType::Fog,
            -4 => TileType::FogObstacle,
            v if v >= 0 => TileType::Empty, // Owned by player v
            _ => TileType::Empty,
        }
    }

    /// Check if terrain is passable
    pub fn is_passable(terrain: i32) -> bool {
        terrain != -2 && terrain != -4 // Not mountain or fog obstacle
    }

    /// Check if terrain is visible
    pub fn is_visible(terrain: i32) -> bool {
        terrain != -3 && terrain != -4 // Not fog
    }
}
