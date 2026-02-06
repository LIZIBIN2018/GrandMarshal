//! GrandMarshal - A generals.io AI Bot
//!
//! Main entry point for the bot application.

use std::sync::Arc;
use clap::{Parser, Subcommand};
use parking_lot::RwLock;
use tokio::sync::broadcast;
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;

use grand_marshal::{
    ai::{RuleBasedStrategy, RlStrategy, Strategy},
    client::{Bot, BotEvent},
    config::{AiStrategy, Config, GameMode},
    game::GameState,
    replay::{ReplayDownloader, ReplayStorage, parse_replay},
    web::WebServer,
};

/// GrandMarshal - generals.io AI Bot
#[derive(Parser)]
#[command(name = "grand_marshal")]
#[command(about = "A generals.io AI bot with reinforcement learning support", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the bot and join games
    Play {
        /// Bot name to display in game
        #[arg(short, long, default_value = "GrandMarshal")]
        name: String,

        /// Game mode: duel, ffa, team, custom
        #[arg(short, long, default_value = "ffa")]
        mode: String,

        /// Custom game room ID (for custom mode)
        #[arg(short, long)]
        room: Option<String>,

        /// AI strategy: rule, rl, random
        #[arg(short, long, default_value = "rule")]
        strategy: String,

        /// Path to ONNX model (for rl strategy)
        #[arg(long)]
        model: Option<String>,

        /// Web UI port
        #[arg(short, long, default_value = "8080")]
        port: u16,

        /// Disable web UI
        #[arg(long)]
        no_web: bool,
    },

    /// Download game replays
    Replay {
        #[command(subcommand)]
        action: ReplayAction,
    },

    /// Train AI model from replays
    Train {
        /// Output directory for training data
        #[arg(short, long, default_value = "data/training")]
        output: String,

        /// Replay directory
        #[arg(short, long, default_value = "data/replays")]
        replays: String,
    },

    /// Start web visualization server only
    Web {
        /// Port to listen on
        #[arg(short, long, default_value = "8080")]
        port: u16,
    },
}

#[derive(Subcommand)]
enum ReplayAction {
    /// Download a specific replay
    Download {
        /// Replay ID(s) to download
        #[arg(required = true)]
        ids: Vec<String>,

        /// Output directory
        #[arg(short, long, default_value = "data/replays")]
        output: String,
    },

    /// List downloaded replays
    List {
        /// Replay directory
        #[arg(short, long, default_value = "data/replays")]
        dir: String,
    },

    /// Parse and show replay info
    Info {
        /// Replay ID
        id: String,

        /// Replay directory
        #[arg(short, long, default_value = "data/replays")]
        dir: String,
    },
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Initialize logging
    let subscriber = FmtSubscriber::builder()
        .with_max_level(Level::INFO)
        .with_target(false)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    let cli = Cli::parse();

    match cli.command {
        Commands::Play {
            name,
            mode,
            room,
            strategy,
            model,
            port,
            no_web,
        } => {
            run_bot(name, mode, room, strategy, model, port, !no_web).await?;
        }

        Commands::Replay { action } => {
            handle_replay_command(action).await?;
        }

        Commands::Train { output, replays } => {
            generate_training_data(&replays, &output).await?;
        }

        Commands::Web { port } => {
            run_web_server_only(port).await?;
        }
    }

    Ok(())
}

/// Run the bot with specified configuration
async fn run_bot(
    name: String,
    mode: String,
    room: Option<String>,
    strategy_name: String,
    model_path: Option<String>,
    port: u16,
    enable_web: bool,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    info!("Starting GrandMarshal bot...");
    info!("Name: {}, Mode: {}, Strategy: {}", name, mode, strategy_name);

    // Parse game mode
    let game_mode = match mode.to_lowercase().as_str() {
        "duel" | "1v1" => GameMode::Duel,
        "ffa" | "play" => GameMode::Ffa,
        "team" | "2v2" => GameMode::Team2v2,
        "custom" | "private" => GameMode::Custom,
        _ => {
            info!("Unknown mode '{}', defaulting to FFA", mode);
            GameMode::Ffa
        }
    };

    // Parse AI strategy
    let ai_strategy = match strategy_name.to_lowercase().as_str() {
        "rule" | "rules" => AiStrategy::RuleBased,
        "rl" | "model" => AiStrategy::RlModel,
        "random" => AiStrategy::Random,
        _ => {
            info!("Unknown strategy '{}', defaulting to rule-based", strategy_name);
            AiStrategy::RuleBased
        }
    };

    // Build configuration
    let config = Config {
        bot_name: name,
        user_id: None,
        server_url: "wss://ws.generals.io".to_string(),
        game_mode,
        custom_game_id: room,
        ai_strategy,
        model_path,
        web_port: port,
        enable_web,
        replay_dir: "data/replays".to_string(),
        training_data_dir: "data/training".to_string(),
    };

    // Create strategy
    let strategy: Box<dyn Strategy> = match config.ai_strategy {
        AiStrategy::RuleBased => Box::new(RuleBasedStrategy::new()),
        AiStrategy::RlModel => {
            let mut rl = RlStrategy::new(
                config.model_path.clone().unwrap_or_else(|| "models/model.onnx".to_string())
            );
            if let Err(e) = rl.load_model() {
                info!("Failed to load RL model: {}, falling back to rule-based", e);
                Box::new(RuleBasedStrategy::new())
            } else {
                Box::new(rl)
            }
        }
        AiStrategy::Random => Box::new(grand_marshal::ai::RandomStrategy),
    };

    // Create bot
    let mut bot = Bot::new(config.clone(), strategy);
    let bot_events = bot.subscribe();
    
    // Shared game state for web UI
    let current_game: Arc<RwLock<Option<GameState>>> = Arc::new(RwLock::new(None));
    let current_game_clone = current_game.clone();

    // Forward game state updates
    let (event_tx, _) = broadcast::channel::<BotEvent>(256);
    let event_tx_clone = event_tx.clone();

    tokio::spawn(async move {
        let mut rx = bot_events;
        loop {
            match rx.recv().await {
                Ok(event) => {
                    if let BotEvent::GameUpdated(state) = &event {
                        *current_game_clone.write() = Some((**state).clone());
                    }
                    let _ = event_tx_clone.send(event);
                }
                Err(_) => break,
            }
        }
    });

    // Start web server if enabled
    if enable_web {
        let web_server = WebServer::new(port, "static");
        let web_game = current_game.clone();
        let web_events = event_tx.clone();
        let replay_dir = config.replay_dir.clone();

        tokio::spawn(async move {
            if let Err(e) = web_server.run(web_events, web_game, replay_dir).await {
                tracing::error!("Web server error: {}", e);
            }
        });

        info!("Web UI available at http://localhost:{}", port);
    }

    // Run the bot
    bot.run().await
}

/// Handle replay subcommands
async fn handle_replay_command(action: ReplayAction) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    match action {
        ReplayAction::Download { ids, output } => {
            let downloader = ReplayDownloader::new(&output);
            
            for id in ids {
                info!("Downloading replay: {}", id);
                match downloader.download_to_file(&id).await {
                    Ok(path) => info!("Saved to: {}", path),
                    Err(e) => tracing::error!("Failed to download {}: {}", id, e),
                }
            }
        }

        ReplayAction::List { dir } => {
            let downloader = ReplayDownloader::new(&dir);
            match downloader.list_downloaded().await {
                Ok(replays) => {
                    if replays.is_empty() {
                        info!("No replays found in {}", dir);
                    } else {
                        info!("Found {} replays:", replays.len());
                        for id in replays {
                            println!("  {}", id);
                        }
                    }
                }
                Err(e) => tracing::error!("Failed to list replays: {}", e),
            }
        }

        ReplayAction::Info { id, dir } => {
            let path = format!("{}/{}.gior", dir, id);
            match tokio::fs::read(&path).await {
                Ok(data) => {
                    match parse_replay(&data) {
                        Ok(replay) => {
                            println!("Replay: {}", replay.id);
                            println!("Map: {}x{}", replay.width, replay.height);
                            println!("Players: {:?}", replay.usernames);
                            println!("Total turns: {}", replay.total_turns);
                            println!("Moves: {}", replay.moves.len());
                        }
                        Err(e) => tracing::error!("Failed to parse replay: {}", e),
                    }
                }
                Err(e) => tracing::error!("Failed to read replay file: {}", e),
            }
        }
    }

    Ok(())
}

/// Generate training data from replays
async fn generate_training_data(
    replay_dir: &str,
    output_dir: &str,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    info!("Generating training data...");
    info!("Replay dir: {}", replay_dir);
    info!("Output dir: {}", output_dir);

    let storage = ReplayStorage::new(replay_dir, output_dir);
    let dataset = storage.process_all_replays().await?;
    
    let stats = dataset.stats();
    info!("Dataset statistics:");
    info!("  Total samples: {}", stats.total_samples);
    info!("  Games processed: {}", stats.num_games);
    info!("  Total turns: {}", stats.total_turns);
    info!("  Win samples: {}", stats.win_samples);
    info!("  Loss samples: {}", stats.loss_samples);
    info!("  Samples with action: {}", stats.samples_with_action);

    storage.save_dataset(&dataset, "training_data").await?;
    info!("Training data saved!");

    Ok(())
}

/// Run web server without bot
async fn run_web_server_only(port: u16) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    info!("Starting web server on port {}...", port);

    let (event_tx, _) = broadcast::channel::<BotEvent>(256);
    let current_game = Arc::new(RwLock::new(None));

    let web_server = WebServer::new(port, "static");
    web_server.run(event_tx, current_game, "data/replays".to_string()).await?;

    Ok(())
}
