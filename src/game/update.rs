//! Game state update logic
//!
//! Handles applying server differential updates to the game state.

use crate::protocol::{decode_diff, GameUpdateMessage, ScoreInfo};
use super::{GameMap, GameState, Terrain, Tile};

/// Apply a game update to the current state
pub fn apply_update(state: &mut GameState, update: &GameUpdateMessage) {
    state.turn = update.turn;

    // First update: initialize map dimensions
    if state.map.width == 0 {
        initialize_map(state, update);
    } else {
        // Apply differential updates
        apply_map_diff(state, update);
    }

    // Update generals
    update_generals(state, &update.generals);

    // Update cities
    update_cities(state, update);

    // Update player scores
    update_scores(state, &update.scores, update.stars.as_deref());
}

/// Initialize map from first update
fn initialize_map(state: &mut GameState, update: &GameUpdateMessage) {
    let map_diff = &update.map_diff;
    if map_diff.len() < 2 {
        return;
    }

    // First two elements are width and height
    let width = map_diff[0] as usize;
    let height = map_diff[1] as usize;
    let size = width * height;

    state.map = GameMap::new(width, height);
    state.map.generals = vec![-1; state.players.len()];

    // Parse the initial map data
    // Format: [width, height, ...terrain, ...armies]
    // The data after dimensions is split: first half is terrain, second half is armies
    let data = &map_diff[2..];

    // Apply the terrain and army data
    let mut terrain = vec![-1i32; size];
    let mut armies = vec![0i32; size];

    // Decode the packed format
    let mut idx = 0;
    let mut pos = 0;

    while idx < data.len() && pos < size * 2 {
        if idx % 2 == 0 && idx < data.len() {
            // Run length: number of values to skip/copy
            let run = data[idx] as usize;
            idx += 1;

            if idx < data.len() {
                // Value to repeat
                let val = data[idx];
                idx += 1;

                // Fill in the appropriate array
                if pos < size {
                    for _ in 0..run.min(size - pos) {
                        if pos < size {
                            armies[pos] = val;
                            pos += 1;
                        }
                    }
                } else {
                    let terrain_pos = pos - size;
                    for _ in 0..run.min(size - terrain_pos) {
                        if terrain_pos + (pos - size) < size {
                            terrain[terrain_pos] = val;
                            pos += 1;
                        }
                    }
                }
            }
        } else {
            idx += 1;
        }
    }

    // Apply terrain to tiles
    for (i, tile) in state.map.tiles.iter_mut().enumerate() {
        let t = terrain.get(i).copied().unwrap_or(-3);
        let army = armies.get(i).copied().unwrap_or(0);

        update_tile_from_raw(tile, t, army);
    }
}

/// Apply differential map update
fn apply_map_diff(state: &mut GameState, update: &GameUpdateMessage) {
    let size = state.map.width * state.map.height;
    if size == 0 {
        return;
    }

    // Current map as flat arrays
    let mut armies: Vec<i32> = state.map.tiles.iter().map(|t| t.army).collect();
    let mut terrain: Vec<i32> = state.map.tiles.iter().map(|t| tile_to_terrain(t)).collect();

    // Combined data: armies + terrain
    let mut combined: Vec<i32> = armies.clone();
    combined.extend(terrain.clone());

    // Apply diff
    let updated = decode_diff(&combined, &update.map_diff);

    // Split back
    if updated.len() >= size * 2 {
        armies = updated[..size].to_vec();
        terrain = updated[size..size * 2].to_vec();
    } else if updated.len() >= size {
        armies = updated[..size].to_vec();
    }

    // Update tiles
    for (i, tile) in state.map.tiles.iter_mut().enumerate() {
        let t = terrain.get(i).copied().unwrap_or(-3);
        let army = armies.get(i).copied().unwrap_or(0);
        update_tile_from_raw(tile, t, army);
    }
}

/// Convert tile terrain to raw value for diffing
fn tile_to_terrain(tile: &Tile) -> i32 {
    if !tile.visible {
        if matches!(tile.terrain, Terrain::Mountain | Terrain::City) {
            -4 // Fog obstacle
        } else {
            -3 // Fog
        }
    } else {
        match tile.terrain {
            Terrain::Mountain => -2,
            Terrain::Empty | Terrain::City | Terrain::General | Terrain::Swamp => {
                if tile.owner >= 0 {
                    tile.owner as i32
                } else {
                    -1
                }
            }
            Terrain::Fog => -3,
            Terrain::FogObstacle => -4,
        }
    }
}

/// Update a tile from raw terrain and army values
fn update_tile_from_raw(tile: &mut Tile, terrain: i32, army: i32) {
    tile.army = army;

    match terrain {
        -1 => {
            // Empty/neutral
            tile.terrain = if tile.is_city { Terrain::City } else { Terrain::Empty };
            tile.owner = -1;
            tile.visible = true;
        }
        -2 => {
            // Mountain
            tile.terrain = Terrain::Mountain;
            tile.owner = -1;
            tile.visible = true;
        }
        -3 => {
            // Fog
            tile.terrain = Terrain::Fog;
            tile.visible = false;
        }
        -4 => {
            // Fog obstacle
            tile.terrain = Terrain::FogObstacle;
            tile.visible = false;
        }
        owner if owner >= 0 => {
            // Owned by player
            tile.terrain = if tile.is_city { Terrain::City } else { Terrain::Empty };
            tile.owner = owner as i8;
            tile.visible = true;
        }
        _ => {}
    }
}

/// Update general positions
fn update_generals(state: &mut GameState, generals: &[i32]) {
    state.map.generals = generals.to_vec();

    // Mark general tiles
    for (_player_idx, &gen_pos) in generals.iter().enumerate() {
        if gen_pos >= 0 {
            if let Some(tile) = state.map.get_mut_by_index(gen_pos as usize) {
                tile.is_general = true;
                tile.terrain = Terrain::General;
            }
        }
    }
}

/// Update city positions from differential
fn update_cities(state: &mut GameState, update: &GameUpdateMessage) {
    // Apply cities diff
    let cities_i32: Vec<i32> = state.map.cities.iter().map(|&c| c as i32).collect();
    let updated = decode_diff(&cities_i32, &update.cities_diff);

    let city_positions: Vec<usize> = updated.iter().map(|&c| c as usize).collect();
    state.map.cities = city_positions.clone();

    // Mark city tiles
    for city_pos in city_positions {
        if let Some(tile) = state.map.get_mut_by_index(city_pos) {
            tile.is_city = true;
            if tile.visible && !tile.is_general {
                tile.terrain = Terrain::City;
            }
        }
    }
}

/// Update player scores
fn update_scores(state: &mut GameState, scores: &[ScoreInfo], stars: Option<&[f32]>) {
    for (i, score) in scores.iter().enumerate() {
        if let Some(player) = state.players.get_mut(i) {
            player.tiles = score.tiles;
            player.total_army = score.total;
            player.dead = score.dead;
        }
    }

    if let Some(stars) = stars {
        for (i, &star) in stars.iter().enumerate() {
            if let Some(player) = state.players.get_mut(i) {
                player.stars = star;
            }
        }
    }

    // Check if we're dead
    if let Some(me) = state.players.get(state.player_index as usize) {
        state.dead = me.dead;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tile_terrain_roundtrip() {
        let mut tile = Tile::empty();
        tile.owner = 0;
        assert_eq!(tile_to_terrain(&tile), 0);

        tile.owner = -1;
        assert_eq!(tile_to_terrain(&tile), -1);

        tile.terrain = Terrain::Mountain;
        assert_eq!(tile_to_terrain(&tile), -2);
    }
}
