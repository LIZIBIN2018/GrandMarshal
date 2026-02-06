//! Action definitions for bot moves
//!
//! Defines the possible actions a bot can take during gameplay.

use serde::{Deserialize, Serialize};
use crate::game::Direction;

/// A move action in the game
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Action {
    /// Source tile index (flattened)
    pub from: usize,
    /// Destination tile index (flattened)
    pub to: usize,
    /// Whether to move only half the army
    pub is_half: bool,
}

impl Action {
    /// Create a new full army move
    pub fn new(from: usize, to: usize) -> Self {
        Self {
            from,
            to,
            is_half: false,
        }
    }

    /// Create a half army move
    pub fn half(from: usize, to: usize) -> Self {
        Self {
            from,
            to,
            is_half: true,
        }
    }
}

/// Priority levels for actions
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ActionPriority {
    /// Lowest priority - random expansion
    Expansion = 0,
    /// Capture neutral cities
    CaptureCity = 1,
    /// Defensive moves
    Defense = 2,
    /// Attack enemy tiles
    Attack = 3,
    /// Capture enemy general (highest priority)
    CaptureGeneral = 4,
}

/// A scored action candidate
#[derive(Debug, Clone)]
pub struct ScoredAction {
    /// The action to take
    pub action: Action,
    /// Score for this action (higher = better)
    pub score: f64,
    /// Priority category
    pub priority: ActionPriority,
    /// Reasoning for this action (for debugging)
    pub reason: String,
}

impl ScoredAction {
    pub fn new(action: Action, score: f64, priority: ActionPriority, reason: impl Into<String>) -> Self {
        Self {
            action,
            score,
            priority,
            reason: reason.into(),
        }
    }
}

/// Movement direction from a tile
#[derive(Debug, Clone, Copy)]
pub struct Move {
    pub from: usize,
    pub direction: Direction,
    pub to: usize,
}

impl Move {
    pub fn to_action(self, is_half: bool) -> Action {
        Action {
            from: self.from,
            to: self.to,
            is_half,
        }
    }
}
