//! Game state management
//!
//! Maintains the complete game state including map, players, and game metadata.

use serde::{Deserialize, Serialize};
use super::GameMap;
use crate::protocol::GameStartMessage;

/// Player information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerInfo {
    /// Player index (0-7)
    pub index: u8,
    /// Player username
    pub username: Option<String>,
    /// Total tiles controlled
    pub tiles: i32,
    /// Total army count
    pub total_army: i32,
    /// Whether player is eliminated
    pub dead: bool,
    /// Star rating
    pub stars: f32,
    /// Team index (for team games)
    pub team: i8,
}

impl PlayerInfo {
    pub fn new(index: u8) -> Self {
        Self {
            index,
            username: None,
            tiles: 0,
            total_army: 0,
            dead: false,
            stars: 0.0,
            team: -1,
        }
    }
}

/// Complete game state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameState {
    /// Current turn number
    pub turn: u32,
    /// Our player index in this game
    pub player_index: u8,
    /// Game map
    pub map: GameMap,
    /// All players in the game
    pub players: Vec<PlayerInfo>,
    /// Replay ID for this game
    pub replay_id: String,
    /// Whether the game has ended
    pub game_over: bool,
    /// Whether we won
    pub won: bool,
    /// Whether we are dead
    pub dead: bool,
    /// Chat room name
    pub chat_room: String,
    /// Game type (1v1, ffa, etc.)
    pub game_type: Option<String>,
}

impl GameState {
    /// Create initial game state from game_start message
    pub fn from_start_message(msg: &GameStartMessage) -> Self {
        let num_players = msg.usernames.len();
        let mut players: Vec<PlayerInfo> = (0..num_players)
            .map(|i| {
                let mut p = PlayerInfo::new(i as u8);
                p.username = msg.usernames.get(i).cloned().flatten();
                p
            })
            .collect();

        // Set teams if available
        if let Some(teams) = &msg.teams {
            for (i, &team) in teams.iter().enumerate() {
                if let Some(p) = players.get_mut(i) {
                    p.team = team;
                }
            }
        }

        Self {
            turn: 0,
            player_index: msg.player_index,
            map: GameMap::new(0, 0), // Will be populated on first update
            players,
            replay_id: msg.replay_id.clone(),
            game_over: false,
            won: false,
            dead: false,
            chat_room: msg.chat_room.clone(),
            game_type: msg.game_type.clone(),
        }
    }

    /// Get our player info
    pub fn me(&self) -> Option<&PlayerInfo> {
        self.players.get(self.player_index as usize)
    }

    /// Get our player info (mutable)
    pub fn me_mut(&mut self) -> Option<&mut PlayerInfo> {
        self.players.get_mut(self.player_index as usize)
    }

    /// Get list of alive enemy players
    pub fn alive_enemies(&self) -> Vec<&PlayerInfo> {
        self.players
            .iter()
            .filter(|p| p.index != self.player_index && !p.dead)
            .collect()
    }

    /// Get total number of alive players
    pub fn alive_count(&self) -> usize {
        self.players.iter().filter(|p| !p.dead).count()
    }

    /// Check if we are winning (have most tiles)
    pub fn is_winning(&self) -> bool {
        if let Some(me) = self.me() {
            self.players.iter().all(|p| p.dead || p.tiles <= me.tiles)
        } else {
            false
        }
    }

    /// Get the leading player
    pub fn leader(&self) -> Option<&PlayerInfo> {
        self.players
            .iter()
            .filter(|p| !p.dead)
            .max_by_key(|p| p.total_army)
    }

    /// Check if game is in early phase (first 50 turns)
    pub fn is_early_game(&self) -> bool {
        self.turn < 50
    }

    /// Check if game is in mid phase (turns 50-200)
    pub fn is_mid_game(&self) -> bool {
        self.turn >= 50 && self.turn < 200
    }

    /// Check if game is in late phase (after turn 200)
    pub fn is_late_game(&self) -> bool {
        self.turn >= 200
    }
}

/// Game statistics for analysis
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GameStats {
    /// Turns survived
    pub turns_played: u32,
    /// Final placement (1 = winner)
    pub placement: u8,
    /// Maximum tiles controlled
    pub max_tiles: i32,
    /// Maximum army
    pub max_army: i32,
    /// Cities captured
    pub cities_captured: i32,
    /// Enemy generals captured
    pub generals_captured: i32,
}
