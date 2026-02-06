//! Replay storage and training data export
//!
//! Stores replays and exports training data for reinforcement learning.

use std::path::Path;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::fs;
use tracing::{debug, info, warn};

use super::ParsedReplay;
use crate::ai::rl_inference::StateVector;

/// Storage errors
#[derive(Debug, Error)]
pub enum StorageError {
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
    #[error("Serialization error: {0}")]
    SerdeError(#[from] serde_json::Error),
    #[error("Replay not found: {0}")]
    NotFound(String),
    #[error("Download error: {0}")]
    DownloadError(String),
}

/// A single training sample
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainingSample {
    /// Game state as a flattened vector
    pub state: Vec<f32>,
    /// Map dimensions
    pub width: usize,
    pub height: usize,
    /// Player perspective (whose view this is)
    pub player: u8,
    /// Action taken (from, to, is_half encoded)
    pub action: Option<EncodedAction>,
    /// Reward/outcome (-1=loss, 0=ongoing, 1=win)
    pub outcome: f32,
    /// Turn number
    pub turn: u32,
    /// Metadata
    pub replay_id: String,
}

/// Encoded action for training
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncodedAction {
    pub from: usize,
    pub to: usize,
    pub is_half: bool,
}

/// Training dataset
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainingDataset {
    /// All samples
    pub samples: Vec<TrainingSample>,
    /// Number of games included
    pub num_games: usize,
    /// Total turns across all games
    pub total_turns: usize,
}

impl TrainingDataset {
    pub fn new() -> Self {
        Self {
            samples: Vec::new(),
            num_games: 0,
            total_turns: 0,
        }
    }

    /// Add samples from a parsed replay
    pub fn add_replay(&mut self, replay: &ParsedReplay) {
        let num_players = replay.num_players();
        
        // Generate samples for each player's perspective
        for player in 0..num_players {
            let outcome = if replay.winner == Some(player as u8) {
                1.0
            } else {
                -1.0
            };

            for (turn, state, mov) in replay.iter_states() {
                // Create state from this player's perspective
                let mut player_state = state.clone();
                player_state.player_index = player as u8;

                let state_vec = StateVector::from_game_state(&player_state);

                // Encode action if this player moved
                let action = mov.filter(|m| m.player == player as u8)
                    .map(|m| EncodedAction {
                        from: m.from,
                        to: m.to,
                        is_half: m.is_half,
                    });

                // Calculate intermediate reward based on game progress
                let intermediate_outcome = if turn == replay.total_turns {
                    outcome
                } else {
                    0.0 // Ongoing game
                };

                self.samples.push(TrainingSample {
                    state: state_vec.data,
                    width: replay.width,
                    height: replay.height,
                    player: player as u8,
                    action,
                    outcome: intermediate_outcome,
                    turn,
                    replay_id: replay.id.clone(),
                });
            }
        }

        self.num_games += 1;
        self.total_turns += replay.total_turns as usize;
    }

    /// Save dataset to JSON file
    pub async fn save(&self, path: impl AsRef<Path>) -> Result<(), StorageError> {
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json).await?;
        Ok(())
    }

    /// Save dataset in binary format (more efficient)
    pub async fn save_binary(&self, path: impl AsRef<Path>) -> Result<(), StorageError> {
        let data = bincode_serialize(self)?;
        fs::write(path, data).await?;
        Ok(())
    }

    /// Load dataset from JSON file
    pub async fn load(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let json = fs::read_to_string(path).await?;
        let dataset = serde_json::from_str(&json)?;
        Ok(dataset)
    }

    /// Export to NumPy-compatible format (for Python training)
    pub async fn export_numpy(&self, path: impl AsRef<Path>) -> Result<(), StorageError> {
        // Export as JSON that Python can easily load
        // Python side can convert to numpy arrays
        let export = NumpyExport {
            states: self.samples.iter().map(|s| s.state.clone()).collect(),
            actions: self.samples.iter()
                .map(|s| s.action.as_ref().map(|a| vec![a.from as i32, a.to as i32, a.is_half as i32]))
                .collect(),
            outcomes: self.samples.iter().map(|s| s.outcome).collect(),
            turns: self.samples.iter().map(|s| s.turn as i32).collect(),
            widths: self.samples.iter().map(|s| s.width as i32).collect(),
            heights: self.samples.iter().map(|s| s.height as i32).collect(),
        };

        let json = serde_json::to_string(&export)?;
        fs::write(path, json).await?;
        
        info!("Exported {} samples to numpy-compatible format", self.samples.len());
        Ok(())
    }

    /// Get statistics about the dataset
    pub fn stats(&self) -> DatasetStats {
        let win_samples = self.samples.iter().filter(|s| s.outcome > 0.0).count();
        let loss_samples = self.samples.iter().filter(|s| s.outcome < 0.0).count();
        let ongoing_samples = self.samples.iter().filter(|s| s.outcome == 0.0).count();
        let samples_with_action = self.samples.iter().filter(|s| s.action.is_some()).count();

        DatasetStats {
            total_samples: self.samples.len(),
            num_games: self.num_games,
            total_turns: self.total_turns,
            win_samples,
            loss_samples,
            ongoing_samples,
            samples_with_action,
        }
    }
}

/// Dataset statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetStats {
    pub total_samples: usize,
    pub num_games: usize,
    pub total_turns: usize,
    pub win_samples: usize,
    pub loss_samples: usize,
    pub ongoing_samples: usize,
    pub samples_with_action: usize,
}

/// Export format for Python/NumPy
#[derive(Debug, Serialize)]
struct NumpyExport {
    states: Vec<Vec<f32>>,
    actions: Vec<Option<Vec<i32>>>,
    outcomes: Vec<f32>,
    turns: Vec<i32>,
    widths: Vec<i32>,
    heights: Vec<i32>,
}

/// Replay storage manager
pub struct ReplayStorage {
    replay_dir: String,
    training_dir: String,
}

impl ReplayStorage {
    pub fn new(replay_dir: impl Into<String>, training_dir: impl Into<String>) -> Self {
        Self {
            replay_dir: replay_dir.into(),
            training_dir: training_dir.into(),
        }
    }

    /// Process all replays and generate training dataset
    pub async fn process_all_replays(&self) -> Result<TrainingDataset, StorageError> {
        use super::{parse_replay, ReplayDownloader};
        
        let mut dataset = TrainingDataset::new();
        let downloader = ReplayDownloader::new(&self.replay_dir);

        // List all downloaded replays
        let replay_ids = downloader.list_downloaded().await
            .map_err(|e| StorageError::DownloadError(e.to_string()))?;
        info!("Found {} replays to process", replay_ids.len());

        for replay_id in replay_ids {
            let file_path = format!("{}/{}.gior", self.replay_dir, replay_id);
            
            match fs::read(&file_path).await {
                Ok(data) => {
                    match parse_replay(&data) {
                        Ok(parsed) => {
                            dataset.add_replay(&parsed);
                            debug!("Processed replay: {}", replay_id);
                        }
                        Err(e) => {
                            warn!("Failed to parse replay {}: {}", replay_id, e);
                        }
                    }
                }
                Err(e) => {
                    warn!("Failed to read replay {}: {}", replay_id, e);
                }
            }
        }

        let stats = dataset.stats();
        info!(
            "Generated training dataset: {} samples from {} games ({} turns)",
            stats.total_samples, stats.num_games, stats.total_turns
        );

        Ok(dataset)
    }

    /// Save training dataset
    pub async fn save_dataset(&self, dataset: &TrainingDataset, name: &str) -> Result<String, StorageError> {
        fs::create_dir_all(&self.training_dir).await?;
        
        let path = format!("{}/{}.json", self.training_dir, name);
        dataset.save(&path).await?;
        
        // Also export numpy format
        let numpy_path = format!("{}/{}_numpy.json", self.training_dir, name);
        dataset.export_numpy(&numpy_path).await?;
        
        info!("Saved dataset to: {}", path);
        Ok(path)
    }
}

// Helper function for binary serialization
fn bincode_serialize<T: Serialize>(value: &T) -> Result<Vec<u8>, StorageError> {
    // For simplicity, use JSON. In production, use bincode crate
    let json = serde_json::to_vec(value)?;
    Ok(json)
}

impl Default for TrainingDataset {
    fn default() -> Self {
        Self::new()
    }
}
