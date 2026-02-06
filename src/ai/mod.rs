//! AI decision engine module
//!
//! Provides the Strategy trait and implementations for different
//! AI strategies including rule-based and reinforcement learning.

pub mod action;
pub mod rule_based;
pub mod rl_inference;

pub use action::*;
pub use rule_based::*;
pub use rl_inference::*;

use crate::game::GameState;
use async_trait::async_trait;

/// Strategy trait for AI decision making
#[async_trait]
pub trait Strategy: Send + Sync {
    /// Decide the next action based on current game state
    fn decide(&self, state: &GameState) -> Option<Action>;

    /// Get the strategy name for logging
    fn name(&self) -> &'static str;

    /// Reset strategy state (called at game start)
    fn reset(&mut self) {}
}
