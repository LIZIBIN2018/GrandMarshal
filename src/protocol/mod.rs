//! Protocol module for generals.io Socket.IO communication
//!
//! This module handles the encoding and decoding of messages
//! exchanged with the generals.io game server.

pub mod messages;
pub mod codec;

pub use messages::*;
pub use codec::*;
