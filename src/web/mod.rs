//! Web visualization module
//!
//! Provides HTTP server for static files, WebSocket for real-time
//! game state updates, and REST API for replay management.

pub mod server;
pub mod ws_handler;
pub mod api;

pub use server::*;
pub use ws_handler::*;
pub use api::*;
