//! Replay file parser for generals.io
//!
//! Parses .gior (generals.io replay) files and extracts game states.

use std::io::{Read, Cursor};
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::game::{GameMap, GameState, Terrain, PlayerInfo};

/// Errors during replay parsing
#[derive(Debug, Error)]
pub enum ParseError {
    #[error("Failed to decompress: {0}")]
    DecompressError(String),
    #[error("Invalid JSON: {0}")]
    JsonError(#[from] serde_json::Error),
    #[error("Invalid replay format: {0}")]
    InvalidFormat(String),
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
}

/// Raw replay data structure (as stored in .gior files)
#[derive(Debug, Clone, Deserialize)]
pub struct RawReplay {
    /// Replay format version
    pub version: Option<i32>,
    /// Replay ID
    pub id: String,
    /// Map width
    #[serde(rename = "mapWidth")]
    pub map_width: usize,
    /// Map height
    #[serde(rename = "mapHeight")]
    pub map_height: usize,
    /// Player usernames
    pub usernames: Vec<Option<String>>,
    /// Star ratings
    pub stars: Option<Vec<f32>>,
    /// City indices
    pub cities: Vec<usize>,
    /// City armies at start
    #[serde(rename = "cityArmies")]
    pub city_armies: Option<Vec<i32>>,
    /// General positions for each player
    pub generals: Vec<i32>,
    /// Mountain indices
    pub mountains: Vec<usize>,
    /// Move list: [turn, player, from, to, is50, ...]
    pub moves: Vec<serde_json::Value>,
    /// Fog observations for each player (2D array)
    #[serde(rename = "afpieces")]
    pub afpieces: Option<Vec<Vec<i32>>>,
    /// Swamp positions
    pub swamps: Option<Vec<usize>>,
    /// Teams
    pub teams: Option<Vec<i8>>,
    /// Map type
    #[serde(rename = "mapType")]
    pub map_type: Option<String>,
    /// Light fog mode
    pub lights: Option<Vec<bool>>,
}

/// A single move in the replay
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayMove {
    /// Turn number when the move was made
    pub turn: u32,
    /// Player who made the move
    pub player: u8,
    /// Source tile index
    pub from: usize,
    /// Destination tile index
    pub to: usize,
    /// Whether it was a half-army move
    pub is_half: bool,
}

/// Parsed replay with full game state history
#[derive(Debug, Clone)]
pub struct ParsedReplay {
    /// Replay ID
    pub id: String,
    /// Map dimensions
    pub width: usize,
    pub height: usize,
    /// Player usernames
    pub usernames: Vec<Option<String>>,
    /// Player star ratings
    pub stars: Vec<f32>,
    /// Teams (if team game)
    pub teams: Option<Vec<i8>>,
    /// Initial map state
    pub initial_map: GameMap,
    /// All moves in order
    pub moves: Vec<ReplayMove>,
    /// Winner player index
    pub winner: Option<u8>,
    /// Total turns
    pub total_turns: u32,
}

impl ParsedReplay {
    /// Number of players in the game
    pub fn num_players(&self) -> usize {
        self.usernames.len()
    }

    /// Get game state at a specific turn
    pub fn state_at_turn(&self, turn: u32) -> GameState {
        let mut state = self.initial_state();
        
        for mov in &self.moves {
            if mov.turn > turn {
                break;
            }
            self.apply_move(&mut state, mov);
            state.turn = mov.turn;
        }
        
        // Apply army increments up to turn
        self.apply_army_growth(&mut state, turn);
        
        state
    }

    /// Get initial game state
    pub fn initial_state(&self) -> GameState {
        let players: Vec<PlayerInfo> = (0..self.num_players())
            .map(|i| {
                let mut p = PlayerInfo::new(i as u8);
                p.username = self.usernames.get(i).cloned().flatten();
                p.stars = self.stars.get(i).copied().unwrap_or(0.0);
                if let Some(teams) = &self.teams {
                    p.team = teams.get(i).copied().unwrap_or(-1);
                }
                p
            })
            .collect();

        GameState {
            turn: 0,
            player_index: 0, // Will be set when iterating
            map: self.initial_map.clone(),
            players,
            replay_id: self.id.clone(),
            game_over: false,
            won: false,
            dead: false,
            chat_room: String::new(),
            game_type: None,
        }
    }

    /// Apply a move to the game state
    fn apply_move(&self, state: &mut GameState, mov: &ReplayMove) {
        let from_tile = state.map.get_by_index(mov.from).cloned();
        let to_tile = state.map.get_by_index(mov.to).cloned();

        if let (Some(from), Some(to)) = (from_tile, to_tile) {
            let move_army = if mov.is_half {
                from.army / 2
            } else {
                from.army - 1
            };

            // Update source tile
            if let Some(tile) = state.map.get_mut_by_index(mov.from) {
                tile.army -= move_army;
            }

            // Update destination tile
            if let Some(tile) = state.map.get_mut_by_index(mov.to) {
                if tile.owner == mov.player as i8 {
                    // Moving to own tile - add armies
                    tile.army += move_army;
                } else if tile.owner < 0 {
                    // Capturing neutral
                    if move_army > tile.army {
                        tile.army = move_army - tile.army;
                        tile.owner = mov.player as i8;
                    } else {
                        tile.army -= move_army;
                    }
                } else {
                    // Attacking enemy
                    if move_army > tile.army {
                        tile.army = move_army - tile.army;
                        tile.owner = mov.player as i8;
                        
                        // Check if captured general
                        if tile.is_general {
                            let dead_player = to.owner as usize;
                            if let Some(player) = state.players.get_mut(dead_player) {
                                player.dead = true;
                            }
                            // Convert captured general to city
                            tile.is_general = false;
                            tile.is_city = true;
                            tile.terrain = Terrain::City;
                        }
                    } else {
                        tile.army -= move_army;
                    }
                }
            }
        }
    }

    /// Apply army growth for turns
    fn apply_army_growth(&self, state: &mut GameState, up_to_turn: u32) {
        // Army grows every 2 turns on owned tiles
        // Cities and generals give +1 every turn
        for turn in 1..=up_to_turn {
            for tile in &mut state.map.tiles {
                if tile.owner >= 0 {
                    // General and city: +1 every turn
                    if tile.is_general || tile.is_city {
                        tile.army += 1;
                    }
                    // All tiles: +1 every 50 turns (turn 50, 100, 150...)
                    if turn % 50 == 0 {
                        tile.army += 1;
                    }
                }
            }
        }
    }

    /// Iterate through all game states
    pub fn iter_states(&self) -> ReplayStateIterator<'_> {
        ReplayStateIterator {
            replay: self,
            current_state: self.initial_state(),
            move_index: 0,
            current_turn: 0,
        }
    }
}

/// Iterator over game states in a replay
pub struct ReplayStateIterator<'a> {
    replay: &'a ParsedReplay,
    current_state: GameState,
    move_index: usize,
    current_turn: u32,
}

impl<'a> Iterator for ReplayStateIterator<'a> {
    type Item = (u32, GameState, Option<ReplayMove>);

    fn next(&mut self) -> Option<Self::Item> {
        if self.current_turn > self.replay.total_turns {
            return None;
        }

        let turn = self.current_turn;
        let state = self.current_state.clone();
        
        // Get move for this turn (if any)
        let mov = if self.move_index < self.replay.moves.len() {
            let m = &self.replay.moves[self.move_index];
            if m.turn == turn {
                self.move_index += 1;
                // Apply move to current state
                self.replay.apply_move(&mut self.current_state, m);
                Some(m.clone())
            } else {
                None
            }
        } else {
            None
        };

        self.current_turn += 1;
        self.current_state.turn = self.current_turn;

        // Apply army growth every turn
        self.replay.apply_army_growth(&mut self.current_state, 1);

        Some((turn, state, mov))
    }
}

/// Parse a .gior replay file
pub fn parse_replay(data: &[u8]) -> Result<ParsedReplay, ParseError> {
    // Try to decompress (gzip)
    let json_data = decompress_gior(data)?;
    
    // Parse JSON
    let raw: RawReplay = serde_json::from_slice(&json_data)?;
    
    // Convert to parsed replay
    convert_raw_replay(raw)
}

/// Decompress .gior data
fn decompress_gior(data: &[u8]) -> Result<Vec<u8>, ParseError> {
    // Check if data is gzip compressed (magic bytes 1f 8b)
    if data.len() >= 2 && data[0] == 0x1f && data[1] == 0x8b {
        let mut decoder = GzDecoder::new(Cursor::new(data));
        let mut decompressed = Vec::new();
        decoder.read_to_end(&mut decompressed)
            .map_err(|e| ParseError::DecompressError(e.to_string()))?;
        Ok(decompressed)
    } else {
        // Not compressed, return as-is
        Ok(data.to_vec())
    }
}

/// Convert raw replay to parsed format
fn convert_raw_replay(raw: RawReplay) -> Result<ParsedReplay, ParseError> {
    let width = raw.map_width;
    let height = raw.map_height;
    let size = width * height;

    // Build initial map
    let mut map = GameMap::new(width, height);
    map.generals = raw.generals.clone();
    map.cities = raw.cities.clone();
    if let Some(swamps) = &raw.swamps {
        map.swamps = swamps.clone();
    }

    // Set terrain
    for &mountain in &raw.mountains {
        if mountain < size {
            if let Some(tile) = map.tiles.get_mut(mountain) {
                tile.terrain = Terrain::Mountain;
                tile.visible = true;
            }
        }
    }

    for (i, &city) in raw.cities.iter().enumerate() {
        if city < size {
            if let Some(tile) = map.tiles.get_mut(city) {
                tile.terrain = Terrain::City;
                tile.is_city = true;
                tile.visible = true;
                // Set initial city army
                if let Some(armies) = &raw.city_armies {
                    tile.army = armies.get(i).copied().unwrap_or(40);
                } else {
                    tile.army = 40; // Default city army
                }
            }
        }
    }

    for (player, &gen) in raw.generals.iter().enumerate() {
        if gen >= 0 && (gen as usize) < size {
            if let Some(tile) = map.tiles.get_mut(gen as usize) {
                tile.terrain = Terrain::General;
                tile.is_general = true;
                tile.owner = player as i8;
                tile.army = 1; // Generals start with 1 army
                tile.visible = true;
            }
        }
    }

    // Set swamps
    if let Some(swamps) = &raw.swamps {
        for &swamp in swamps {
            if swamp < size {
                if let Some(tile) = map.tiles.get_mut(swamp) {
                    tile.terrain = Terrain::Swamp;
                }
            }
        }
    }

    // Parse moves
    let moves = parse_moves(&raw.moves)?;
    let total_turns = moves.last().map(|m| m.turn).unwrap_or(0);

    // Determine winner
    let winner = determine_winner(&raw, &moves);

    let stars = raw.stars.unwrap_or_else(|| vec![0.0; raw.usernames.len()]);

    Ok(ParsedReplay {
        id: raw.id,
        width,
        height,
        usernames: raw.usernames,
        stars,
        teams: raw.teams,
        initial_map: map,
        moves,
        winner,
        total_turns,
    })
}

/// Parse move array from raw replay
fn parse_moves(raw_moves: &[serde_json::Value]) -> Result<Vec<ReplayMove>, ParseError> {
    let mut moves = Vec::new();
    let mut i = 0;

    while i < raw_moves.len() {
        // Format: [turn, player, from, to, is50?, ...]
        // Each move is 4 or 5 elements
        if i + 3 >= raw_moves.len() {
            break;
        }

        let turn = raw_moves[i].as_u64()
            .ok_or_else(|| ParseError::InvalidFormat("Invalid turn number".into()))? as u32;
        let player = raw_moves[i + 1].as_u64()
            .ok_or_else(|| ParseError::InvalidFormat("Invalid player index".into()))? as u8;
        let from = raw_moves[i + 2].as_u64()
            .ok_or_else(|| ParseError::InvalidFormat("Invalid from index".into()))? as usize;
        let to = raw_moves[i + 3].as_u64()
            .ok_or_else(|| ParseError::InvalidFormat("Invalid to index".into()))? as usize;
        
        // is50 is optional (defaults to false)
        let is_half = if i + 4 < raw_moves.len() {
            raw_moves[i + 4].as_bool().unwrap_or(false)
        } else {
            false
        };

        moves.push(ReplayMove {
            turn,
            player,
            from,
            to,
            is_half,
        });

        // Move to next entry (5 elements if is50 present, 4 otherwise)
        i += if i + 4 < raw_moves.len() && raw_moves[i + 4].is_boolean() { 5 } else { 4 };
    }

    Ok(moves)
}

/// Determine the winner from the replay
fn determine_winner(_raw: &RawReplay, _moves: &[ReplayMove]) -> Option<u8> {
    // The last surviving player is the winner
    // This would require simulating the game, so for now return None
    // A full implementation would track eliminations
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_moves() {
        let raw_moves = vec![
            serde_json::json!(1),
            serde_json::json!(0),
            serde_json::json!(10),
            serde_json::json!(11),
            serde_json::json!(false),
        ];

        let moves = parse_moves(&raw_moves).unwrap();
        assert_eq!(moves.len(), 1);
        assert_eq!(moves[0].turn, 1);
        assert_eq!(moves[0].player, 0);
        assert_eq!(moves[0].from, 10);
        assert_eq!(moves[0].to, 11);
        assert!(!moves[0].is_half);
    }
}
