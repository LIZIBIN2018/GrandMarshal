//! Rule-based AI strategy
//!
//! Implements a heuristic strategy with priorities:
//! 1. Capture visible enemy generals
//! 2. Attack enemies when advantageous
//! 3. Defend our general
//! 4. Capture neutral cities
//! 5. Expand territory

use std::collections::{HashMap, HashSet, VecDeque};
use tracing::debug;

use crate::game::{GameMap, GameState, Tile};
use super::{Action, ActionPriority, ScoredAction, Strategy};

/// Rule-based AI strategy
pub struct RuleBasedStrategy {
    /// Weight for army advantage when attacking
    attack_advantage_threshold: f64,
    /// Minimum army to leave on tiles when moving
    min_army_reserve: i32,
    /// Priority for capturing cities
    city_priority_boost: f64,
    /// Last move direction to avoid oscillation
    last_move: Option<(usize, usize)>,
}

impl Default for RuleBasedStrategy {
    fn default() -> Self {
        Self {
            attack_advantage_threshold: 1.0,
            min_army_reserve: 1,
            city_priority_boost: 2.0,
            last_move: None,
        }
    }
}

impl RuleBasedStrategy {
    pub fn new() -> Self {
        Self::default()
    }

    /// Find all candidate actions and score them
    fn find_candidates(&self, state: &GameState) -> Vec<ScoredAction> {
        let mut candidates = Vec::new();
        let map = &state.map;
        let player = state.player_index;

        // Get our movable tiles (army > 1)
        let movable = map.movable_tiles(player);
        
        for from_idx in movable {
            let from_tile = match map.get_by_index(from_idx) {
                Some(t) => t,
                None => continue,
            };

            let available_army = from_tile.army - self.min_army_reserve;
            if available_army <= 0 {
                continue;
            }

            // Check all passable neighbors
            for to_idx in map.passable_neighbors(from_idx) {
                let to_tile = match map.get_by_index(to_idx) {
                    Some(t) => t,
                    None => continue,
                };

                // Skip tiles we own with higher army (useless move)
                if to_tile.is_owned_by(player) && to_tile.army >= from_tile.army {
                    continue;
                }

                // Score this move
                if let Some(scored) = self.score_move(state, from_idx, to_idx, from_tile, to_tile) {
                    candidates.push(scored);
                }
            }
        }

        candidates
    }

    /// Score a single move
    fn score_move(
        &self,
        state: &GameState,
        from_idx: usize,
        to_idx: usize,
        from_tile: &Tile,
        to_tile: &Tile,
    ) -> Option<ScoredAction> {
        let player = state.player_index;
        let available = from_tile.army - self.min_army_reserve;

        // Check for enemy general capture (highest priority)
        if to_tile.is_general && to_tile.is_enemy(player) {
            if available > to_tile.army {
                return Some(ScoredAction::new(
                    Action::new(from_idx, to_idx),
                    1000.0 + available as f64,
                    ActionPriority::CaptureGeneral,
                    "Capture enemy general!",
                ));
            }
        }

        // Attack enemy tiles
        if to_tile.is_enemy(player) {
            let advantage = available as f64 / (to_tile.army + 1) as f64;
            if advantage >= self.attack_advantage_threshold {
                let mut score = 10.0 + advantage * 5.0;
                
                // Bonus for cities
                if to_tile.is_city {
                    score += 20.0 * self.city_priority_boost;
                }
                
                // Bonus for tiles near enemy general
                if let Some(gen_idx) = self.find_enemy_general(state) {
                    let dist = state.map.distance(to_idx, gen_idx);
                    score += 50.0 / (dist + 1) as f64;
                }

                return Some(ScoredAction::new(
                    Action::new(from_idx, to_idx),
                    score,
                    ActionPriority::Attack,
                    format!("Attack enemy (advantage: {:.1}x)", advantage),
                ));
            }
        }

        // Capture neutral cities
        if to_tile.is_city && to_tile.is_neutral() {
            if available > to_tile.army {
                let score = 30.0 * self.city_priority_boost - to_tile.army as f64;
                return Some(ScoredAction::new(
                    Action::new(from_idx, to_idx),
                    score,
                    ActionPriority::CaptureCity,
                    "Capture neutral city",
                ));
            }
        }

        // Expand to neutral empty tiles
        if to_tile.is_neutral() && !to_tile.is_city {
            if available > to_tile.army {
                // Prefer expanding toward unexplored areas
                let exploration_bonus = self.exploration_score(state, to_idx);
                let score = 5.0 + exploration_bonus - to_tile.army as f64 * 0.5;
                
                return Some(ScoredAction::new(
                    Action::new(from_idx, to_idx),
                    score,
                    ActionPriority::Expansion,
                    "Expand territory",
                ));
            }
        }

        // Move to own tiles to consolidate army
        if to_tile.is_owned_by(player) {
            // Only consolidate if moving toward front line or general defense
            if self.should_consolidate(state, from_idx, to_idx) {
                let score = 2.0;
                return Some(ScoredAction::new(
                    Action::half(from_idx, to_idx),
                    score,
                    ActionPriority::Defense,
                    "Consolidate army",
                ));
            }
        }

        None
    }

    /// Calculate exploration score for a tile
    fn exploration_score(&self, state: &GameState, idx: usize) -> f64 {
        let map = &state.map;
        let mut fog_count = 0;
        
        for neighbor in map.neighbors(idx) {
            if let Some(tile) = map.get_by_index(neighbor) {
                if !tile.visible {
                    fog_count += 1;
                }
            }
        }
        
        fog_count as f64 * 2.0
    }

    /// Find a known enemy general position
    fn find_enemy_general(&self, state: &GameState) -> Option<usize> {
        for (i, &gen) in state.map.generals.iter().enumerate() {
            if i as u8 != state.player_index && gen >= 0 {
                if let Some(tile) = state.map.get_by_index(gen as usize) {
                    if tile.visible && tile.is_enemy(state.player_index) {
                        return Some(gen as usize);
                    }
                }
            }
        }
        None
    }

    /// Check if we should consolidate army from from_idx to to_idx
    fn should_consolidate(&self, state: &GameState, from_idx: usize, to_idx: usize) -> bool {
        let map = &state.map;
        let player = state.player_index;

        // Check if to_idx is closer to an enemy or border
        let from_enemy_dist = self.min_enemy_distance(state, from_idx);
        let to_enemy_dist = self.min_enemy_distance(state, to_idx);

        // Move toward enemies
        if to_enemy_dist < from_enemy_dist {
            return true;
        }

        // Move toward our general if under threat
        if let Some(gen_idx) = map.find_general(player) {
            let from_gen_dist = map.distance(from_idx, gen_idx);
            let to_gen_dist = map.distance(to_idx, gen_idx);
            
            // If there's a nearby enemy, consolidate toward general
            if let Some(threat_dist) = self.closest_threat_distance(state, gen_idx) {
                if threat_dist < 10 && to_gen_dist < from_gen_dist {
                    return true;
                }
            }
        }

        false
    }

    /// Find minimum distance to any enemy tile
    fn min_enemy_distance(&self, state: &GameState, idx: usize) -> usize {
        let map = &state.map;
        let player = state.player_index;
        
        map.tiles
            .iter()
            .enumerate()
            .filter(|(_, t)| t.is_enemy(player) && t.visible)
            .map(|(i, _)| map.distance(idx, i))
            .min()
            .unwrap_or(usize::MAX)
    }

    /// Find distance to closest threatening enemy (army > threshold)
    fn closest_threat_distance(&self, state: &GameState, idx: usize) -> Option<usize> {
        let map = &state.map;
        let player = state.player_index;
        
        map.tiles
            .iter()
            .enumerate()
            .filter(|(_, t)| t.is_enemy(player) && t.visible && t.army > 5)
            .map(|(i, _)| map.distance(idx, i))
            .min()
    }

    /// Path finding using BFS
    #[allow(dead_code)]
    fn find_path(&self, map: &GameMap, from: usize, to: usize) -> Option<Vec<usize>> {
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        let mut parent: HashMap<usize, usize> = HashMap::new();

        queue.push_back(from);
        visited.insert(from);

        while let Some(current) = queue.pop_front() {
            if current == to {
                // Reconstruct path
                let mut path = vec![to];
                let mut node = to;
                while let Some(&p) = parent.get(&node) {
                    path.push(p);
                    node = p;
                }
                path.reverse();
                return Some(path);
            }

            for neighbor in map.passable_neighbors(current) {
                if !visited.contains(&neighbor) {
                    visited.insert(neighbor);
                    parent.insert(neighbor, current);
                    queue.push_back(neighbor);
                }
            }
        }

        None
    }
}

impl Strategy for RuleBasedStrategy {
    fn decide(&self, state: &GameState) -> Option<Action> {
        if state.dead || state.game_over {
            return None;
        }

        // Find all candidate moves
        let mut candidates = self.find_candidates(state);

        if candidates.is_empty() {
            debug!("No valid moves found");
            return None;
        }

        // Sort by priority and score
        candidates.sort_by(|a, b| {
            // First by priority (higher = better)
            match b.priority.cmp(&a.priority) {
                std::cmp::Ordering::Equal => {
                    // Then by score (higher = better)
                    b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal)
                }
                other => other,
            }
        });

        // Pick the best move, avoiding oscillation
        for candidate in &candidates {
            // Avoid repeating the exact reverse of last move
            if let Some((last_from, last_to)) = self.last_move {
                if candidate.action.from == last_to && candidate.action.to == last_from {
                    continue;
                }
            }

            debug!(
                "Selected: {} -> {} ({:?}, score: {:.1}, reason: {})",
                candidate.action.from,
                candidate.action.to,
                candidate.priority,
                candidate.score,
                candidate.reason
            );

            return Some(candidate.action);
        }

        // If all moves would oscillate, just pick the best one anyway
        candidates.first().map(|c| c.action)
    }

    fn name(&self) -> &'static str {
        "RuleBased"
    }

    fn reset(&mut self) {
        self.last_move = None;
    }
}

/// Random strategy for testing
pub struct RandomStrategy;

impl Strategy for RandomStrategy {
    fn decide(&self, state: &GameState) -> Option<Action> {
        use rand::seq::SliceRandom;

        if state.dead || state.game_over {
            return None;
        }

        let movable = state.map.movable_tiles(state.player_index);
        let from = *movable.choose(&mut rand::thread_rng())?;
        
        let neighbors = state.map.passable_neighbors(from);
        let to = *neighbors.choose(&mut rand::thread_rng())?;

        Some(Action::new(from, to))
    }

    fn name(&self) -> &'static str {
        "Random"
    }
}
