//! Game map data structure and operations
//!
//! Represents the game board with terrain, armies, and ownership information.

use serde::{Deserialize, Serialize};

/// Terrain types on the map
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Terrain {
    /// Empty conquerable land
    Empty,
    /// Impassable mountain
    Mountain,
    /// Neutral city (generates +1 army/turn when captured)
    City,
    /// Player's general (capture to eliminate player)
    General,
    /// Swamp (slows movement)
    Swamp,
    /// Unknown (in fog of war)
    Fog,
    /// Unknown obstacle in fog
    FogObstacle,
}

impl Default for Terrain {
    fn default() -> Self {
        Terrain::Fog
    }
}

/// A single tile on the map
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Tile {
    /// Terrain type
    pub terrain: Terrain,
    /// Army count on this tile
    pub army: i32,
    /// Owner player index (-1 = neutral/unowned)
    pub owner: i8,
    /// Whether this tile is visible (not in fog)
    pub visible: bool,
    /// Whether this tile is a known city
    pub is_city: bool,
    /// Whether this tile is a known general
    pub is_general: bool,
}

impl Tile {
    /// Create an empty visible tile
    pub fn empty() -> Self {
        Self {
            terrain: Terrain::Empty,
            army: 0,
            owner: -1,
            visible: true,
            is_city: false,
            is_general: false,
        }
    }

    /// Create a mountain tile
    pub fn mountain() -> Self {
        Self {
            terrain: Terrain::Mountain,
            army: 0,
            owner: -1,
            visible: true,
            is_city: false,
            is_general: false,
        }
    }

    /// Create a fog tile
    pub fn fog() -> Self {
        Self {
            terrain: Terrain::Fog,
            army: 0,
            owner: -1,
            visible: false,
            is_city: false,
            is_general: false,
        }
    }

    /// Check if this tile can be moved into
    pub fn is_passable(&self) -> bool {
        !matches!(self.terrain, Terrain::Mountain | Terrain::FogObstacle)
    }

    /// Check if this tile is owned by the given player
    pub fn is_owned_by(&self, player: u8) -> bool {
        self.owner == player as i8
    }

    /// Check if this tile is an enemy tile
    pub fn is_enemy(&self, my_player: u8) -> bool {
        self.owner >= 0 && self.owner != my_player as i8
    }

    /// Check if this tile is neutral
    pub fn is_neutral(&self) -> bool {
        self.owner < 0
    }
}

/// Game map representation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameMap {
    /// Map width
    pub width: usize,
    /// Map height
    pub height: usize,
    /// Flattened tile array (row-major order)
    pub tiles: Vec<Tile>,
    /// Known city positions (tile indices)
    pub cities: Vec<usize>,
    /// Known general positions for each player (-1 = unknown)
    pub generals: Vec<i32>,
    /// Swamp positions (tile indices)
    pub swamps: Vec<usize>,
}

impl GameMap {
    /// Create a new empty map
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            tiles: vec![Tile::fog(); width * height],
            cities: Vec::new(),
            generals: Vec::new(),
            swamps: Vec::new(),
        }
    }

    /// Get tile at (x, y) coordinate
    pub fn get(&self, x: usize, y: usize) -> Option<&Tile> {
        if x < self.width && y < self.height {
            self.tiles.get(y * self.width + x)
        } else {
            None
        }
    }

    /// Get mutable tile at (x, y) coordinate
    pub fn get_mut(&mut self, x: usize, y: usize) -> Option<&mut Tile> {
        if x < self.width && y < self.height {
            self.tiles.get_mut(y * self.width + x)
        } else {
            None
        }
    }

    /// Get tile by flattened index
    pub fn get_by_index(&self, index: usize) -> Option<&Tile> {
        self.tiles.get(index)
    }

    /// Get mutable tile by flattened index
    pub fn get_mut_by_index(&mut self, index: usize) -> Option<&mut Tile> {
        self.tiles.get_mut(index)
    }

    /// Convert (x, y) to flattened index
    pub fn to_index(&self, x: usize, y: usize) -> usize {
        y * self.width + x
    }

    /// Convert flattened index to (x, y)
    pub fn to_coords(&self, index: usize) -> (usize, usize) {
        (index % self.width, index / self.width)
    }

    /// Get all valid neighbor indices for a tile
    pub fn neighbors(&self, index: usize) -> Vec<usize> {
        let (x, y) = self.to_coords(index);
        let mut neighbors = Vec::with_capacity(4);

        // Up
        if y > 0 {
            neighbors.push(self.to_index(x, y - 1));
        }
        // Down
        if y + 1 < self.height {
            neighbors.push(self.to_index(x, y + 1));
        }
        // Left
        if x > 0 {
            neighbors.push(self.to_index(x - 1, y));
        }
        // Right
        if x + 1 < self.width {
            neighbors.push(self.to_index(x + 1, y));
        }

        neighbors
    }

    /// Get passable neighbor indices for a tile
    pub fn passable_neighbors(&self, index: usize) -> Vec<usize> {
        self.neighbors(index)
            .into_iter()
            .filter(|&i| self.tiles.get(i).map(|t| t.is_passable()).unwrap_or(false))
            .collect()
    }

    /// Count tiles owned by a player
    pub fn count_tiles(&self, player: u8) -> usize {
        self.tiles.iter().filter(|t| t.is_owned_by(player)).count()
    }

    /// Sum army for a player
    pub fn total_army(&self, player: u8) -> i32 {
        self.tiles
            .iter()
            .filter(|t| t.is_owned_by(player))
            .map(|t| t.army)
            .sum()
    }

    /// Find the general position for a player
    pub fn find_general(&self, player: u8) -> Option<usize> {
        self.generals
            .get(player as usize)
            .copied()
            .filter(|&g| g >= 0)
            .map(|g| g as usize)
    }

    /// Get all tiles owned by a player
    pub fn owned_tiles(&self, player: u8) -> Vec<usize> {
        self.tiles
            .iter()
            .enumerate()
            .filter(|(_, t)| t.is_owned_by(player))
            .map(|(i, _)| i)
            .collect()
    }

    /// Get tiles with army greater than 1 (can move from)
    pub fn movable_tiles(&self, player: u8) -> Vec<usize> {
        self.tiles
            .iter()
            .enumerate()
            .filter(|(_, t)| t.is_owned_by(player) && t.army > 1)
            .map(|(i, _)| i)
            .collect()
    }

    /// Calculate Manhattan distance between two tiles
    pub fn distance(&self, from: usize, to: usize) -> usize {
        let (x1, y1) = self.to_coords(from);
        let (x2, y2) = self.to_coords(to);
        ((x1 as i32 - x2 as i32).abs() + (y1 as i32 - y2 as i32).abs()) as usize
    }
}

/// Direction for movement
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    /// Get all four directions
    pub fn all() -> [Direction; 4] {
        [Direction::Up, Direction::Down, Direction::Left, Direction::Right]
    }

    /// Apply direction to a coordinate
    pub fn apply(&self, x: usize, y: usize, width: usize, height: usize) -> Option<(usize, usize)> {
        match self {
            Direction::Up if y > 0 => Some((x, y - 1)),
            Direction::Down if y + 1 < height => Some((x, y + 1)),
            Direction::Left if x > 0 => Some((x - 1, y)),
            Direction::Right if x + 1 < width => Some((x + 1, y)),
            _ => None,
        }
    }

    /// Get the opposite direction
    pub fn opposite(&self) -> Direction {
        match self {
            Direction::Up => Direction::Down,
            Direction::Down => Direction::Up,
            Direction::Left => Direction::Right,
            Direction::Right => Direction::Left,
        }
    }
}
