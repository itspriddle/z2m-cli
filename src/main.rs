mod config;

use clap::{Parser, Subcommand};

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

fn main() {
    let cli = Cli::parse();

    match &cli.command {
        Some(command) => match command {
            Commands::Auth { command } => match command {
                AuthCommands::Setup => println!("auth setup not yet implemented"),
                AuthCommands::Status => match config::load_config() {
                    Ok(config) => {
                        println!("Server URL: {}", config.server.url);
                        match &config.server.token {
                            Some(_) => println!("Token: configured"),
                            None => println!("Token: not configured"),
                        }
                        println!("(connection check not yet implemented)");
                    }
                    Err(e) => eprintln!("Error loading config: {e}"),
                },
                AuthCommands::Clear => println!("auth clear not yet implemented"),
            },
            Commands::Group { command } => match command {
                GroupCommands::List => println!("group list not yet implemented"),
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
