//! Configuration management for GrandMarshal bot

use serde::{Deserialize, Serialize};

/// Bot configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Bot username displayed in game
    pub bot_name: String,

    /// User ID for authentication (optional)
    pub user_id: Option<String>,

    /// Game server WebSocket URL
    pub server_url: String,

    /// Game mode to join
    pub game_mode: GameMode,

    /// Custom game ID (for private games)
    pub custom_game_id: Option<String>,

    /// AI strategy to use
    pub ai_strategy: AiStrategy,

    /// Path to ONNX model file (for RL strategy)
    pub model_path: Option<String>,

    /// Web visualization server port
    pub web_port: u16,

    /// Enable web visualization
    pub enable_web: bool,

    /// Replay data directory
    pub replay_dir: String,

    /// Training data output directory
    pub training_data_dir: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            bot_name: "GrandMarshal".to_string(),
            user_id: None,
            server_url: "wss://ws.generals.io".to_string(),
            game_mode: GameMode::Ffa,
            custom_game_id: None,
            ai_strategy: AiStrategy::RuleBased,
            model_path: None,
            web_port: 8080,
            enable_web: true,
            replay_dir: "data/replays".to_string(),
            training_data_dir: "data/training".to_string(),
        }
    }
}

/// Available game modes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GameMode {
    /// 1v1 ranked match
    Duel,
    /// Free-for-all (up to 8 players)
    #[default]
    Ffa,
    /// 2v2 team match
    Team2v2,
    /// Custom private game
    Custom,
}

impl GameMode {
    /// Get the Socket.IO event name for joining this mode
    pub fn join_event(&self) -> &'static str {
        match self {
            GameMode::Duel => "join_1v1",
            GameMode::Ffa => "play",
            GameMode::Team2v2 => "join_team",
            GameMode::Custom => "join_private",
        }
    }

    /// Get display name for this mode
    pub fn display_name(&self) -> &'static str {
        match self {
            GameMode::Duel => "1v1 Duel",
            GameMode::Ffa => "FFA",
            GameMode::Team2v2 => "2v2 Teams",
            GameMode::Custom => "Custom Game",
        }
    }
}

/// AI strategy options
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AiStrategy {
    /// Rule-based strategy (expansion, defense, attack priorities)
    #[default]
    RuleBased,
    /// Reinforcement learning model
    RlModel,
    /// Random moves (for testing)
    Random,
}
