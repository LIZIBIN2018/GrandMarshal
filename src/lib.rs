//! GrandMarshal - A generals.io AI Bot
//!
//! This library provides components for building an AI bot that can:
//! - Connect to generals.io servers and play games
//! - Download and parse game replays for training
//! - Run reinforcement learning models for decision making
//! - Visualize games through a web interface

pub mod protocol;
pub mod game;
pub mod client;
pub mod ai;
pub mod replay;
pub mod web;
pub mod config;

pub use config::Config;
