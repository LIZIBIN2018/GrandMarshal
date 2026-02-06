//! Client module for Socket.IO connection management
//!
//! Handles connection to generals.io servers, automatic reconnection,
//! and the main bot game loop.

pub mod connection;
pub mod bot;

pub use connection::*;
pub use bot::*;
