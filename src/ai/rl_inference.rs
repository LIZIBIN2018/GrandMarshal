//! ONNX model inference for reinforcement learning
//!
//! Loads trained ONNX models and performs inference for decision making.

use ndarray::Array2;
use thiserror::Error;
use tracing::{info, warn};

use crate::game::GameState;
use super::{Action, Strategy};

/// Errors during model inference
#[derive(Debug, Error)]
pub enum InferenceError {
    #[error("Failed to load model: {0}")]
    LoadError(String),
    #[error("Inference failed: {0}")]
    InferenceFailed(String),
    #[error("Invalid model output shape")]
    InvalidOutputShape,
}

/// State vector representation for RL model input
#[derive(Debug, Clone)]
pub struct StateVector {
    /// Flattened state representation
    pub data: Vec<f32>,
    /// Width of the map
    pub width: usize,
    /// Height of the map
    pub height: usize,
}

impl StateVector {
    /// Create state vector from game state
    pub fn from_game_state(state: &GameState) -> Self {
        let map = &state.map;
        let width = map.width;
        let height = map.height;
        let size = width * height;
        let player = state.player_index as i8;

        // Create multi-channel representation:
        // Channel 0: Terrain (normalized)
        // Channel 1: Army count (normalized, log scale)
        // Channel 2: Ownership (1=ours, -1=enemy, 0=neutral/fog)
        // Channel 3: Is city
        // Channel 4: Is general
        // Channel 5: Visibility
        let channels = 6;
        let mut data = vec![0.0f32; size * channels];

        for (i, tile) in map.tiles.iter().enumerate() {
            let base = i;
            
            // Channel 0: Terrain
            data[base] = match tile.terrain {
                crate::game::Terrain::Empty => 0.0,
                crate::game::Terrain::Mountain => 1.0,
                crate::game::Terrain::City => 0.5,
                crate::game::Terrain::General => 0.75,
                crate::game::Terrain::Swamp => 0.25,
                crate::game::Terrain::Fog => -1.0,
                crate::game::Terrain::FogObstacle => -0.5,
            };

            // Channel 1: Army (log-normalized)
            data[base + size] = if tile.army > 0 {
                (tile.army as f32).ln() / 10.0
            } else {
                0.0
            };

            // Channel 2: Ownership
            data[base + size * 2] = if tile.owner == player {
                1.0
            } else if tile.owner >= 0 {
                -1.0
            } else {
                0.0
            };

            // Channel 3: Is city
            data[base + size * 3] = if tile.is_city { 1.0 } else { 0.0 };

            // Channel 4: Is general
            data[base + size * 4] = if tile.is_general { 1.0 } else { 0.0 };

            // Channel 5: Visibility
            data[base + size * 5] = if tile.visible { 1.0 } else { 0.0 };
        }

        Self { data, width, height }
    }

    /// Get as ndarray for ONNX input
    #[allow(dead_code)]
    pub fn to_array(&self) -> Array2<f32> {
        let channels = 6;
        let size = self.width * self.height;
        Array2::from_shape_vec((channels, size), self.data.clone())
            .expect("Invalid shape for state vector")
    }
}

/// Action space for RL model output
#[derive(Debug, Clone)]
pub struct ActionSpace {
    /// Width of the map
    pub width: usize,
    /// Height of the map  
    pub height: usize,
}

impl ActionSpace {
    /// Total number of possible actions
    /// Each tile can move to 4 neighbors, with half or full army
    #[allow(dead_code)]
    pub fn size(&self) -> usize {
        self.width * self.height * 4 * 2
    }

    /// Decode action index to Action
    #[allow(dead_code)]
    pub fn decode(&self, action_idx: usize, state: &GameState) -> Option<Action> {
        let map = &state.map;
        let size = self.width * self.height;
        
        // Decode: action_idx = from * 8 + direction * 2 + is_half
        let from = action_idx / 8;
        let remainder = action_idx % 8;
        let direction = remainder / 2;
        let is_half = remainder % 2 == 1;

        if from >= size {
            return None;
        }

        let (x, y) = map.to_coords(from);
        let to = match direction {
            0 if y > 0 => map.to_index(x, y - 1),           // Up
            1 if y + 1 < self.height => map.to_index(x, y + 1), // Down
            2 if x > 0 => map.to_index(x - 1, y),           // Left
            3 if x + 1 < self.width => map.to_index(x + 1, y), // Right
            _ => return None,
        };

        Some(Action { from, to, is_half })
    }

    /// Encode Action to action index
    #[allow(dead_code)]
    pub fn encode(&self, action: &Action, map_width: usize) -> Option<usize> {
        let from = action.from;
        let to = action.to;
        
        let (fx, fy) = (from % map_width, from / map_width);
        let (tx, ty) = (to % map_width, to / map_width);

        let direction = if ty < fy {
            0 // Up
        } else if ty > fy {
            1 // Down
        } else if tx < fx {
            2 // Left
        } else if tx > fx {
            3 // Right
        } else {
            return None;
        };

        let is_half = if action.is_half { 1 } else { 0 };
        
        Some(from * 8 + direction * 2 + is_half)
    }
}

/// RL model inference strategy
/// 
/// Note: This is a simplified implementation. Full ONNX integration requires
/// proper setup of the ort crate with the ONNX runtime library.
pub struct RlStrategy {
    /// Model file path
    model_path: String,
    /// Whether model is loaded
    model_loaded: bool,
    /// Action space
    _action_space: ActionSpace,
    /// Temperature for action sampling (0 = greedy, higher = more random)
    _temperature: f32,
    /// Fallback to rule-based if model fails
    fallback: super::RuleBasedStrategy,
}

impl RlStrategy {
    /// Create a new RL strategy
    pub fn new(model_path: impl Into<String>) -> Self {
        Self {
            model_path: model_path.into(),
            model_loaded: false,
            _action_space: ActionSpace { width: 0, height: 0 },
            _temperature: 0.1,
            fallback: super::RuleBasedStrategy::default(),
        }
    }

    /// Load the ONNX model
    /// 
    /// Note: Currently returns an error as ONNX runtime integration
    /// requires additional setup. Use rule-based strategy as fallback.
    pub fn load_model(&mut self) -> Result<(), InferenceError> {
        info!("Attempting to load ONNX model from: {}", self.model_path);
        
        // Check if model file exists
        if std::path::Path::new(&self.model_path).exists() {
            // TODO: Implement actual ONNX loading when ort crate is properly configured
            // For now, mark as loaded to avoid repeated warnings
            warn!("ONNX model loading not yet implemented, using rule-based fallback");
            self.model_loaded = false;
            Err(InferenceError::LoadError(
                "ONNX runtime not configured. Using rule-based strategy.".into()
            ))
        } else {
            Err(InferenceError::LoadError(format!(
                "Model file not found: {}", self.model_path
            )))
        }
    }
}

impl Strategy for RlStrategy {
    fn decide(&self, state: &GameState) -> Option<Action> {
        if state.dead || state.game_over {
            return None;
        }

        // Check if model is loaded
        if !self.model_loaded {
            // Use fallback strategy
            return self.fallback.decide(state);
        }

        // TODO: Implement actual inference when ONNX runtime is configured
        // For now, always use fallback
        self.fallback.decide(state)
    }

    fn name(&self) -> &'static str {
        "RLModel"
    }

    fn reset(&mut self) {
        self._action_space = ActionSpace { width: 0, height: 0 };
        self.fallback.reset();
    }
}
