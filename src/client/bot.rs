//! Bot main loop and game orchestration
//!
//! Coordinates the game flow: connecting, joining games, making moves, and handling game end.

use std::sync::Arc;
use std::time::Duration;
use parking_lot::RwLock;
use tokio::sync::broadcast;
use tracing::{debug, error, info, warn};

use crate::ai::{Action, Strategy};
use crate::config::Config;
use crate::game::{apply_update, GameState};
use crate::protocol::GameStartMessage;

use super::{Connection, ServerEvent};

/// Bot state machine states
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotState {
    /// Bot is idle, not connected
    Idle,
    /// Connecting to server
    Connecting,
    /// Connected, setting up username
    Authenticating,
    /// Waiting in queue for game
    InQueue,
    /// Game is in progress
    Playing,
    /// Game ended, preparing for next
    PostGame,
    /// Bot is shutting down
    Stopping,
}

/// Events emitted by the bot for external subscribers
#[derive(Debug, Clone)]
pub enum BotEvent {
    /// Bot state changed
    StateChanged(BotState),
    /// Game started
    GameStarted { replay_id: String, player_index: u8 },
    /// Game state updated
    GameUpdated(Arc<GameState>),
    /// Action taken
    ActionTaken(Action),
    /// Game ended
    GameEnded { won: bool, replay_id: Option<String> },
    /// Error occurred
    Error(String),
}

/// The main bot controller
pub struct Bot {
    config: Config,
    connection: Connection,
    state: Arc<RwLock<BotState>>,
    game_state: Arc<RwLock<Option<GameState>>>,
    strategy: Arc<RwLock<Box<dyn Strategy>>>,
    event_tx: broadcast::Sender<BotEvent>,
    auto_queue: bool,
}

impl Bot {
    /// Create a new bot with the given configuration and strategy
    pub fn new(config: Config, strategy: Box<dyn Strategy>) -> Self {
        let (event_tx, _) = broadcast::channel(256);
        Self {
            connection: Connection::new(config.clone()),
            config,
            state: Arc::new(RwLock::new(BotState::Idle)),
            game_state: Arc::new(RwLock::new(None)),
            strategy: Arc::new(RwLock::new(strategy)),
            event_tx,
            auto_queue: true,
        }
    }

    /// Subscribe to bot events
    pub fn subscribe(&self) -> broadcast::Receiver<BotEvent> {
        self.event_tx.subscribe()
    }

    /// Get current bot state
    pub fn state(&self) -> BotState {
        *self.state.read()
    }

    /// Get current game state (if in game)
    pub fn game_state(&self) -> Option<GameState> {
        self.game_state.read().clone()
    }

    /// Set whether to automatically queue for next game
    pub fn set_auto_queue(&mut self, auto: bool) {
        self.auto_queue = auto;
    }

    /// Set the AI strategy
    pub fn set_strategy(&mut self, strategy: Box<dyn Strategy>) {
        *self.strategy.write() = strategy;
    }

    /// Start the bot
    pub async fn run(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        info!("Starting GrandMarshal bot...");
        self.set_state(BotState::Connecting);

        // Connect to server
        self.connection.connect().await?;
        
        // Subscribe to server events
        let mut server_events = self.connection.subscribe();

        // Wait for connection confirmation
        tokio::time::sleep(Duration::from_millis(500)).await;

        // Set username
        self.set_state(BotState::Authenticating);
        self.connection.set_username().await?;
        tokio::time::sleep(Duration::from_millis(500)).await;

        // Join game queue
        self.join_queue().await?;

        // Main event loop
        loop {
            match self.state() {
                BotState::Stopping => {
                    info!("Bot stopping...");
                    break;
                }
                _ => {}
            }

            tokio::select! {
                // Handle server events
                event = server_events.recv() => {
                    match event {
                        Ok(server_event) => {
                            self.handle_server_event(server_event).await;
                        }
                        Err(broadcast::error::RecvError::Closed) => {
                            error!("Server event channel closed");
                            break;
                        }
                        Err(broadcast::error::RecvError::Lagged(n)) => {
                            warn!("Missed {} server events", n);
                        }
                    }
                }

                // Periodic tasks (e.g., keep-alive)
                _ = tokio::time::sleep(Duration::from_secs(30)) => {
                    // Connection keep-alive handled by rust_socketio
                }
            }
        }

        // Cleanup
        self.connection.disconnect().await;
        info!("Bot stopped.");
        Ok(())
    }

    /// Stop the bot
    pub fn stop(&self) {
        self.set_state(BotState::Stopping);
    }

    /// Join the game queue
    async fn join_queue(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        self.set_state(BotState::InQueue);
        self.connection.join_game().await?;
        info!("Joined {} queue", self.config.game_mode.display_name());
        Ok(())
    }

    /// Handle incoming server events
    async fn handle_server_event(&mut self, event: ServerEvent) {
        match event {
            ServerEvent::Connected => {
                info!("Connected to server");
            }
            
            ServerEvent::Disconnected => {
                warn!("Disconnected from server");
                self.set_state(BotState::Idle);
                // TODO: Implement reconnection logic
            }
            
            ServerEvent::PreGameStart => {
                debug!("Pre-game start, waiting for full game start...");
            }
            
            ServerEvent::GameStart(msg) => {
                self.handle_game_start(*msg).await;
            }
            
            ServerEvent::GameUpdate(msg) => {
                self.handle_game_update(*msg).await;
            }
            
            ServerEvent::GameOver { replay_id } => {
                self.handle_game_over(replay_id, false).await;
            }
            
            ServerEvent::GameLost { killer } => {
                info!("We were eliminated by player {:?}", killer);
            }
            
            ServerEvent::GameWon { replay_id } => {
                self.handle_game_over(replay_id, true).await;
            }
            
            ServerEvent::QueueUpdate { num_players, is_forcing } => {
                debug!("Queue: {:?} players, forcing: {:?}", num_players, is_forcing);
            }
            
            ServerEvent::Chat { text, username } => {
                debug!("Chat from {:?}: {}", username, text);
            }
            
            ServerEvent::Error(msg) => {
                error!("Server error: {}", msg);
                let _ = self.event_tx.send(BotEvent::Error(msg));
            }
        }
    }

    /// Handle game start
    async fn handle_game_start(&mut self, msg: GameStartMessage) {
        info!(
            "Game started! Replay: {}, Player index: {}, Players: {:?}",
            msg.replay_id, msg.player_index, msg.usernames
        );

        self.set_state(BotState::Playing);

        // Initialize game state
        let state = GameState::from_start_message(&msg);
        *self.game_state.write() = Some(state);

        // Reset strategy state
        self.strategy.write().reset();

        let _ = self.event_tx.send(BotEvent::GameStarted {
            replay_id: msg.replay_id.clone(),
            player_index: msg.player_index,
        });
    }

    /// Handle game update
    async fn handle_game_update(&mut self, msg: crate::protocol::GameUpdateMessage) {
        let mut game_state_guard = self.game_state.write();
        
        if let Some(state) = game_state_guard.as_mut() {
            // Apply update to game state
            apply_update(state, &msg);

            debug!(
                "Turn {}: tiles={}, army={}",
                state.turn,
                state.me().map(|p| p.tiles).unwrap_or(0),
                state.me().map(|p| p.total_army).unwrap_or(0)
            );

            // Make a decision
            let state_clone = state.clone();
            drop(game_state_guard);

            if let Some(action) = self.strategy.read().decide(&state_clone) {
                // Execute the action
                if let Err(e) = self.connection.attack(action.from, action.to, action.is_half).await {
                    error!("Failed to send attack: {}", e);
                } else {
                    debug!("Attack: {} -> {} (half: {})", action.from, action.to, action.is_half);
                    let _ = self.event_tx.send(BotEvent::ActionTaken(action));
                }
            }

            // Broadcast updated state
            let _ = self.event_tx.send(BotEvent::GameUpdated(Arc::new(state_clone)));
        }
    }

    /// Handle game over
    async fn handle_game_over(&mut self, replay_id: Option<String>, won: bool) {
        self.set_state(BotState::PostGame);

        if won {
            info!("Victory! Replay: {:?}", replay_id);
        } else {
            info!("Game over. Replay: {:?}", replay_id);
        }

        let _ = self.event_tx.send(BotEvent::GameEnded { won, replay_id: replay_id.clone() });

        // Clear game state
        *self.game_state.write() = None;

        // Auto-queue for next game if enabled
        if self.auto_queue {
            tokio::time::sleep(Duration::from_secs(2)).await;
            if let Err(e) = self.join_queue().await {
                error!("Failed to rejoin queue: {}", e);
            }
        }
    }

    /// Set bot state and emit event
    fn set_state(&self, new_state: BotState) {
        let old_state = *self.state.read();
        if old_state != new_state {
            *self.state.write() = new_state;
            let _ = self.event_tx.send(BotEvent::StateChanged(new_state));
            info!("Bot state: {:?} -> {:?}", old_state, new_state);
        }
    }
}
