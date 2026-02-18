mod client;
mod config;
mod models;

use std::io::{self, Write};

use clap::{Parser, Subcommand};
use tabled::{Table, Tabled};

/// A CLI for interacting with Zigbee2MQTT via its WebSocket API
#[derive(Parser)]
#[command(name = "z2m", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Manage authentication and connection settings
    Auth {
        #[command(subcommand)]
        command: AuthCommands,
    },
    /// Manage Zigbee groups
    Group {
        #[command(subcommand)]
        command: GroupCommands,
    },
    /// Manage scenes
    Scene {
        #[command(subcommand)]
        command: SceneCommands,
    },
    /// Manage Zigbee devices
    Device {
        #[command(subcommand)]
        command: DeviceCommands,
    },
}

#[derive(Subcommand)]
enum AuthCommands {
    /// Interactively configure server connection
    Setup,
    /// Verify connection status
    Status,
    /// Remove saved credentials
    Clear,
}

#[derive(Subcommand)]
enum GroupCommands {
    /// List all groups
    List,
    /// Show group details
    Show {
        /// Group name or ID
        name_or_id: String,
    },
}

#[derive(Subcommand)]
enum SceneCommands {
    /// List scenes for a group or device
    List {
        /// Group or device name
        entity: String,
    },
    /// Show scene details
    Show {
        /// Group or device name
        entity: String,
        /// Scene ID
        scene_id: u32,
    },
    /// Trigger a scene
    Run {
        /// Group or device name
        entity: String,
        /// Scene ID
        scene_id: u32,
    },
}

#[derive(Subcommand)]
enum DeviceCommands {
    /// List all devices
    List,
    /// Show device details
    Show {
        /// Device name or IEEE address
        name_or_id: String,
    },
    /// Set device state
    Set {
        /// Device name
        name: String,
        /// Key=value pairs or --json payload
        #[arg(trailing_var_arg = true)]
        values: Vec<String>,
        /// Raw JSON payload
        #[arg(long)]
        json: Option<String>,
    },
}

#[derive(Tabled)]
struct GroupRow {
    #[tabled(rename = "ID")]
    id: u32,
    #[tabled(rename = "Name")]
    name: String,
    #[tabled(rename = "Members")]
    members: usize,
    #[tabled(rename = "Scenes")]
    scenes: usize,
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    match &cli.command {
        Some(command) => match command {
            Commands::Auth { command } => match command {
                AuthCommands::Setup => auth_setup(),
                AuthCommands::Status => auth_status().await,
                AuthCommands::Clear => auth_clear(),
            },
            Commands::Group { command } => match command {
                GroupCommands::List => group_list().await,
                GroupCommands::Show { name_or_id } => {
                    println!("group show {name_or_id} not yet implemented")
                }
            },
            Commands::Scene { command } => match command {
                SceneCommands::List { entity } => {
                    println!("scene list {entity} not yet implemented")
                }
                SceneCommands::Show { entity, scene_id } => {
                    println!("scene show {entity} {scene_id} not yet implemented")
                }
                SceneCommands::Run { entity, scene_id } => {
                    println!("scene run {entity} {scene_id} not yet implemented")
                }
            },
            Commands::Device { command } => match command {
                DeviceCommands::List => println!("device list not yet implemented"),
                DeviceCommands::Show { name_or_id } => {
                    println!("device show {name_or_id} not yet implemented")
                }
                DeviceCommands::Set { name, .. } => {
                    println!("device set {name} not yet implemented")
                }
            },
        },
        None => {
            Cli::parse_from(["z2m", "--help"]);
        }
    }
}

fn prompt(message: &str) -> String {
    print!("{message}");
    io::stdout().flush().unwrap();
    let mut input = String::new();
    io::stdin().read_line(&mut input).unwrap();
    input.trim().to_string()
}

fn auth_setup() {
    let default_url = "ws://localhost:8080";
    let url_input = prompt(&format!("WebSocket URL [{default_url}]: "));
    let url = if url_input.is_empty() {
        default_url.to_string()
    } else {
        url_input
    };

    if let Err(e) = config::validate_url(&url) {
        eprintln!("Invalid URL: {e}");
        return;
    }

    let token_input = prompt("API token (optional, press Enter to skip): ");
    let token = if token_input.is_empty() {
        None
    } else {
        Some(token_input)
    };

    let cfg = config::Config {
        server: config::ServerConfig {
            url: url.clone(),
            token: token.clone(),
        },
    };

    match config::save_config(&cfg) {
        Ok(()) => {
            let path = config::config_path().unwrap();
            println!("Configuration saved to {}", path.display());
            println!("Server URL: {url}");
            match &token {
                Some(_) => println!("Token: configured"),
                None => println!("Token: not configured"),
            }
        }
        Err(e) => {
            eprintln!("Failed to save config: {e}");
        }
    }
}

fn auth_clear() {
    // Check if config file exists
    let path = match config::config_path() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Error: {e}");
            return;
        }
    };

    if !path.exists() {
        println!("No configuration file found. Nothing to clear.");
        return;
    }

    println!("Config file: {}", path.display());
    let answer = prompt("Remove configuration? [y/N]: ");

    if !matches!(answer.to_lowercase().as_str(), "y" | "yes") {
        println!("Cancelled.");
        return;
    }

    match config::remove_config() {
        Ok(true) => println!("Configuration removed."),
        Ok(false) => println!("No configuration file found. Nothing to clear."),
        Err(e) => eprintln!("Failed to remove configuration: {e}"),
    }
}

async fn group_list() {
    let config = match config::load_config() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error loading config: {e}");
            return;
        }
    };

    match client::Z2mClient::connect(&config).await {
        Ok(z2m) => {
            let groups = &z2m.retained.groups;
            if groups.is_empty() {
                println!("No groups found.");
                return;
            }

            let rows: Vec<GroupRow> = groups
                .iter()
                .map(|g| GroupRow {
                    id: g.id,
                    name: g.friendly_name.clone(),
                    members: g.members.len(),
                    scenes: g.scenes.len(),
                })
                .collect();

            println!("{}", Table::new(&rows));
        }
        Err(e) => {
            eprintln!("Connection failed: {e}");
        }
    }
}

async fn auth_status() {
    let config = match config::load_config() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error loading config: {e}");
            return;
        }
    };

    // Check if a config file exists on disk
    match config::config_path() {
        Ok(path) if path.exists() => {
            println!("Config: {}", path.display());
        }
        _ => {
            println!("Config: not found (using defaults, run `z2m auth setup` to configure)");
        }
    }

    println!("Server URL: {}", config.server.url);
    match &config.server.token {
        Some(_) => println!("Token: configured"),
        None => println!("Token: not configured"),
    }

    println!();
    println!("Connecting...");
    match client::Z2mClient::connect(&config).await {
        Ok(mut z2m) => {
            if let Some(state) = &z2m.retained.bridge_state {
                println!("Bridge state: {}", state.state);
            }
            if let Some(info) = &z2m.retained.bridge_info {
                println!("Version: {}", info.version);
                println!(
                    "Coordinator: {} ({})",
                    info.coordinator.coordinator_type, info.coordinator.ieee_address
                );
            }

            match z2m
                .request("bridge/request/health_check", serde_json::json!({}))
                .await
            {
                Ok(_) => println!("Health check: ok"),
                Err(e) => eprintln!("Health check failed: {e}"),
            }
        }
        Err(e) => {
            eprintln!("Connection failed: {e}");
        }
    }
}
