//! Message encoding and decoding for generals.io protocol
//!
//! Handles the differential update format used by the server.

use serde_json::Value;
use thiserror::Error;

/// Codec errors
#[derive(Debug, Error)]
pub enum CodecError {
    #[error("Invalid message format: {0}")]
    InvalidFormat(String),
    #[error("JSON parse error: {0}")]
    JsonError(#[from] serde_json::Error),
    #[error("Missing required field: {0}")]
    MissingField(String),
}

/// Decode a differential (run-length encoded) array update
///
/// generals.io uses a run-length encoding scheme:
/// - Even indices: number of unchanged elements to skip
/// - Odd indices onwards: new values to insert
///
/// # Example
/// ```ignore
/// let diff = [2, 5, 1, 10]; // Skip 2, insert 5, skip 1, insert 10
/// let original = [0, 0, 0, 0, 0];
/// let result = decode_diff(&original, &diff);
/// // result = [0, 0, 5, 0, 10]
/// ```
pub fn decode_diff(original: &[i32], diff: &[i32]) -> Vec<i32> {
    let mut result = original.to_vec();
    let mut i = 0; // Index into diff
    let mut j = 0; // Index into result

    while i < diff.len() {
        if i % 2 == 0 {
            // Even index: skip count
            let skip = diff[i] as usize;
            j += skip;
            i += 1;
        } else {
            // Odd index: value to insert
            if j < result.len() {
                result[j] = diff[i];
            } else {
                result.push(diff[i]);
            }
            j += 1;
            i += 1;
        }
    }

    result
}

/// Parse game start data from JSON array
pub fn parse_game_start(data: &Value) -> Result<super::GameStartMessage, CodecError> {
    let arr = data
        .as_array()
        .ok_or_else(|| CodecError::InvalidFormat("Expected array".into()))?;

    if arr.is_empty() {
        return Err(CodecError::InvalidFormat("Empty game_start data".into()));
    }

    let obj = arr[0]
        .as_object()
        .ok_or_else(|| CodecError::InvalidFormat("Expected object in array".into()))?;

    let player_index = obj
        .get("playerIndex")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| CodecError::MissingField("playerIndex".into()))? as u8;

    let usernames = obj
        .get("usernames")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();

    let replay_id = obj
        .get("replay_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let chat_room = obj
        .get("chat_room")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let teams = obj.get("teams").and_then(|v| {
        v.as_array()
            .map(|arr| arr.iter().filter_map(|v| v.as_i64().map(|n| n as i8)).collect())
    });

    let game_type = obj
        .get("game_type")
        .and_then(|v| v.as_str())
        .map(String::from);

    let swamp = obj.get("swamp").and_then(|v| v.as_bool());
    let light = obj.get("light").and_then(|v| v.as_bool());

    Ok(super::GameStartMessage {
        player_index,
        usernames,
        replay_id,
        chat_room,
        teams,
        game_type,
        swamp,
        light,
    })
}

/// Parse game update data from JSON array
pub fn parse_game_update(data: &Value) -> Result<super::GameUpdateMessage, CodecError> {
    let arr = data
        .as_array()
        .ok_or_else(|| CodecError::InvalidFormat("Expected array".into()))?;

    if arr.is_empty() {
        return Err(CodecError::InvalidFormat("Empty game_update data".into()));
    }

    let obj = arr[0]
        .as_object()
        .ok_or_else(|| CodecError::InvalidFormat("Expected object in array".into()))?;

    let turn = obj
        .get("turn")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| CodecError::MissingField("turn".into()))? as u32;

    let map_diff = parse_i32_array(obj.get("map_diff"))?;
    let cities_diff = parse_i32_array(obj.get("cities_diff")).unwrap_or_default();
    let generals = parse_i32_array(obj.get("generals")).unwrap_or_default();

    let scores = obj
        .get("scores")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| {
                    let obj = v.as_object()?;
                    Some(super::ScoreInfo {
                        tiles: obj.get("tiles")?.as_i64()? as i32,
                        total: obj.get("total")?.as_i64()? as i32,
                        dead: obj.get("dead")?.as_bool().unwrap_or(false),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let stars = obj.get("stars").and_then(|v| {
        v.as_array()
            .map(|arr| arr.iter().filter_map(|v| v.as_f64().map(|n| n as f32)).collect())
    });

    Ok(super::GameUpdateMessage {
        turn,
        map_diff,
        cities_diff,
        generals,
        scores,
        stars,
    })
}

/// Parse an i32 array from JSON value
fn parse_i32_array(value: Option<&Value>) -> Result<Vec<i32>, CodecError> {
    value
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_i64().map(|n| n as i32))
                .collect()
        })
        .ok_or_else(|| CodecError::MissingField("array field".into()))
}

/// Encode an attack command as JSON
pub fn encode_attack(start: usize, end: usize, is50: bool) -> Value {
    serde_json::json!([start, end, is50])
}

/// Encode a join game command based on game mode
pub fn encode_join(user_id: &str, _username: &str, game_mode: &str, custom_id: Option<&str>) -> Vec<Value> {
    match game_mode {
        "join_1v1" => vec![serde_json::json!(user_id)],
        "play" => vec![serde_json::json!(user_id)],
        "join_team" => vec![serde_json::json!([user_id, 1])], // Team 1
        "join_private" => {
            if let Some(id) = custom_id {
                vec![serde_json::json!(id), serde_json::json!(user_id)]
            } else {
                vec![serde_json::json!("grand_marshal_room"), serde_json::json!(user_id)]
            }
        }
        _ => vec![serde_json::json!(user_id)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_diff_simple() {
        let original = vec![0, 0, 0, 0, 0];
        let diff = vec![2, 5, 1, 10];
        let result = decode_diff(&original, &diff);
        assert_eq!(result, vec![0, 0, 5, 0, 10]);
    }

    #[test]
    fn test_decode_diff_empty() {
        let original = vec![1, 2, 3];
        let diff = vec![];
        let result = decode_diff(&original, &diff);
        assert_eq!(result, vec![1, 2, 3]);
    }

    #[test]
    fn test_decode_diff_all_new() {
        let original = vec![0, 0, 0];
        let diff = vec![0, 1, 0, 2, 0, 3];
        let result = decode_diff(&original, &diff);
        assert_eq!(result, vec![1, 2, 3]);
    }
}
