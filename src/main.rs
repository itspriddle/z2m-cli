mod client;
mod config;
mod models;

use std::io::{self, Write};

use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::Shell;
use tabled::{Table, Tabled};

use crate::client::RetainedState;
use crate::models::{Device, Group};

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
    /// Generate shell completions
    Completions {
        /// Shell to generate completions for
        shell: Shell,
    },
    /// Generate man pages
    Manpage {
        /// Output directory for man pages
        #[arg(default_value = ".")]
        dir: std::path::PathBuf,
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

#[derive(Tabled)]
struct MemberRow {
    #[tabled(rename = "Name")]
    name: String,
    #[tabled(rename = "IEEE Address")]
    ieee_address: String,
    #[tabled(rename = "Endpoint")]
    endpoint: u8,
}

#[derive(Tabled)]
struct SceneRow {
    #[tabled(rename = "ID")]
    id: u32,
    #[tabled(rename = "Name")]
    name: String,
}

#[derive(Tabled)]
struct DeviceRow {
    #[tabled(rename = "Name")]
    name: String,
    #[tabled(rename = "Type")]
    device_type: String,
    #[tabled(rename = "Vendor")]
    vendor: String,
    #[tabled(rename = "Model")]
    model: String,
    #[tabled(rename = "State")]
    state: String,
}

fn find_group<'a>(retained: &'a RetainedState, name_or_id: &str) -> Option<&'a Group> {
    // Try numeric ID first
    if let Ok(id) = name_or_id.parse::<u32>()
        && let Some(group) = retained.groups.iter().find(|g| g.id == id)
    {
        return Some(group);
    }
    // Then try friendly name (case-insensitive)
    retained
        .groups
        .iter()
        .find(|g| g.friendly_name.eq_ignore_ascii_case(name_or_id))
}

fn find_device<'a>(retained: &'a RetainedState, name_or_id: &str) -> Option<&'a Device> {
    // Try IEEE address first
    if let Some(device) = retained
        .devices
        .iter()
        .find(|d| d.ieee_address.eq_ignore_ascii_case(name_or_id))
    {
        return Some(device);
    }
    // Then try friendly name (case-insensitive)
    retained
        .devices
        .iter()
        .find(|d| d.friendly_name.eq_ignore_ascii_case(name_or_id))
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
                GroupCommands::Show { name_or_id } => group_show(name_or_id).await,
            },
            Commands::Scene { command } => match command {
                SceneCommands::List { entity } => scene_list(entity).await,
                SceneCommands::Show { entity, scene_id } => scene_show(entity, *scene_id).await,
                SceneCommands::Run { entity, scene_id } => scene_run(entity, *scene_id).await,
            },
            Commands::Device { command } => match command {
                DeviceCommands::List => device_list().await,
                DeviceCommands::Show { name_or_id } => device_show(name_or_id).await,
                DeviceCommands::Set { name, values, json } => {
                    device_set(name, values, json.as_deref()).await
                }
            },
            Commands::Completions { shell } => {
                clap_complete::generate(*shell, &mut Cli::command(), "z2m", &mut io::stdout());
            }
            Commands::Manpage { dir } => generate_manpages(dir),
        },
        None => {
            Cli::parse_from(["z2m", "--help"]);
        }
    }
}

fn generate_manpages(dir: &std::path::Path) {
    let cmd = Cli::command();
    generate_manpage_recursive(&cmd, dir);
    println!("Man pages generated in {}", dir.display());
}

fn generate_manpage_recursive(cmd: &clap::Command, dir: &std::path::Path) {
    let man = clap_mangen::Man::new(cmd.clone());
    let name = cmd
        .get_display_name()
        .unwrap_or_else(|| cmd.get_name())
        .replace(' ', "-");
    let path = dir.join(format!("{name}.1"));
    let mut file = match std::fs::File::create(&path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("Failed to create {}: {e}", path.display());
            return;
        }
    };
    if let Err(e) = man.render(&mut file) {
        eprintln!("Failed to write {}: {e}", path.display());
    }
    for subcmd in cmd.get_subcommands() {
        if subcmd.get_name() == "help" {
            continue;
        }
        let mut subcmd = subcmd.clone();
        let display_name = format!(
            "{} {}",
            cmd.get_display_name().unwrap_or_else(|| cmd.get_name()),
            subcmd.get_name()
        );
        subcmd = subcmd.display_name(display_name);
        generate_manpage_recursive(&subcmd, dir);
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

async fn group_show(name_or_id: &str) {
    let config = match config::load_config() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error loading config: {e}");
            return;
        }
    };

    match client::Z2mClient::connect(&config).await {
        Ok(z2m) => {
            let group = match find_group(&z2m.retained, name_or_id) {
                Some(g) => g,
                None => {
                    eprintln!("Group not found: {name_or_id}");
                    return;
                }
            };

            println!("Name: {}", group.friendly_name);
            println!("ID: {}", group.id);
            if let Some(desc) = &group.description {
                println!("Description: {desc}");
            }

            // Members table — cross-reference with devices for friendly names
            println!();
            if group.members.is_empty() {
                println!("Members: none");
            } else {
                println!("Members:");
                let rows: Vec<MemberRow> = group
                    .members
                    .iter()
                    .map(|m| {
                        let name = z2m
                            .retained
                            .devices
                            .iter()
                            .find(|d| d.ieee_address == m.ieee_address)
                            .map(|d| d.friendly_name.clone())
                            .unwrap_or_else(|| "Unknown".to_string());
                        MemberRow {
                            name,
                            ieee_address: m.ieee_address.clone(),
                            endpoint: m.endpoint,
                        }
                    })
                    .collect();
                println!("{}", Table::new(&rows));
            }

            // Scenes table
            println!();
            if group.scenes.is_empty() {
                println!("Scenes: none");
            } else {
                println!("Scenes:");
                let rows: Vec<SceneRow> = group
                    .scenes
                    .iter()
                    .map(|s| SceneRow {
                        id: s.id,
                        name: s.name.clone(),
                    })
                    .collect();
                println!("{}", Table::new(&rows));
            }
        }
        Err(e) => {
            eprintln!("Connection failed: {e}");
        }
    }
}

async fn scene_list(entity: &str) {
    let config = match config::load_config() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error loading config: {e}");
            return;
        }
    };

    match client::Z2mClient::connect(&config).await {
        Ok(z2m) => {
            // Try as group first
            if let Some(group) = find_group(&z2m.retained, entity) {
                if group.scenes.is_empty() {
                    println!("No scenes found for group '{}'.", group.friendly_name);
                    return;
                }
                println!("Scenes for group '{}':", group.friendly_name);
                let rows: Vec<SceneRow> = group
                    .scenes
                    .iter()
                    .map(|s| SceneRow {
                        id: s.id,
                        name: s.name.clone(),
                    })
                    .collect();
                println!("{}", Table::new(&rows));
                return;
            }

            // Then try as device
            if let Some(device) = find_device(&z2m.retained, entity) {
                let scenes: Vec<SceneRow> = device
                    .endpoints
                    .iter()
                    .flat_map(|(_, ep)| {
                        ep.scenes.iter().map(|s| SceneRow {
                            id: s.id,
                            name: s.name.clone(),
                        })
                    })
                    .collect();

                if scenes.is_empty() {
                    println!("No scenes found for device '{}'.", device.friendly_name);
                    return;
                }
                println!("Scenes for device '{}':", device.friendly_name);
                println!("{}", Table::new(&scenes));
                return;
            }

            eprintln!("Entity not found: {entity}");
        }
        Err(e) => {
            eprintln!("Connection failed: {e}");
        }
    }
}

async fn scene_show(entity: &str, scene_id: u32) {
    let config = match config::load_config() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error loading config: {e}");
            return;
        }
    };

    match client::Z2mClient::connect(&config).await {
        Ok(z2m) => {
            // Try as group first
            if let Some(group) = find_group(&z2m.retained, entity) {
                match group.scenes.iter().find(|s| s.id == scene_id) {
                    Some(scene) => {
                        println!("Scene: {}", scene.name);
                        println!("ID: {}", scene.id);
                        println!("Entity: {} (group, ID {})", group.friendly_name, group.id);
                    }
                    None => {
                        eprintln!(
                            "Scene {scene_id} not found in group '{}'.",
                            group.friendly_name
                        );
                    }
                }
                return;
            }

            // Then try as device
            if let Some(device) = find_device(&z2m.retained, entity) {
                for (endpoint_id, ep) in &device.endpoints {
                    if let Some(scene) = ep.scenes.iter().find(|s| s.id == scene_id) {
                        println!("Scene: {}", scene.name);
                        println!("ID: {}", scene.id);
                        println!(
                            "Entity: {} (device, endpoint {})",
                            device.friendly_name, endpoint_id
                        );
                        return;
                    }
                }
                eprintln!(
                    "Scene {scene_id} not found on device '{}'.",
                    device.friendly_name
                );
                return;
            }

            eprintln!("Entity not found: {entity}");
        }
        Err(e) => {
            eprintln!("Connection failed: {e}");
        }
    }
}

async fn scene_run(entity: &str, scene_id: u32) {
    let config = match config::load_config() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error loading config: {e}");
            return;
        }
    };

    match client::Z2mClient::connect(&config).await {
        Ok(mut z2m) => {
            // Resolve entity and validate scene exists
            let friendly_name;

            if let Some(group) = find_group(&z2m.retained, entity) {
                if !group.scenes.iter().any(|s| s.id == scene_id) {
                    eprintln!(
                        "Scene {scene_id} not found in group '{}'.",
                        group.friendly_name
                    );
                    return;
                }
                friendly_name = group.friendly_name.clone();
            } else if let Some(device) = find_device(&z2m.retained, entity) {
                let has_scene = device
                    .endpoints
                    .values()
                    .flat_map(|ep| &ep.scenes)
                    .any(|s| s.id == scene_id);
                if !has_scene {
                    eprintln!(
                        "Scene {scene_id} not found on device '{}'.",
                        device.friendly_name
                    );
                    return;
                }
                friendly_name = device.friendly_name.clone();
            } else {
                eprintln!("Entity not found: {entity}");
                return;
            }

            let topic = format!("{friendly_name}/set");
            let payload = serde_json::json!({ "scene_recall": scene_id });

            match z2m.request(&topic, payload).await {
                Ok(_) => println!("Scene {scene_id} activated on '{friendly_name}'."),
                Err(e) => eprintln!("Failed to activate scene: {e}"),
            }
        }
        Err(e) => {
            eprintln!("Connection failed: {e}");
        }
    }
}

async fn device_list() {
    let config = match config::load_config() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error loading config: {e}");
            return;
        }
    };

    match client::Z2mClient::connect(&config).await {
        Ok(z2m) => {
            let devices: Vec<DeviceRow> = z2m
                .retained
                .devices
                .iter()
                .filter(|d| d.device_type != "Coordinator")
                .map(|d| {
                    let (vendor, model) = match &d.definition {
                        Some(def) => (def.vendor.clone(), def.model.clone()),
                        None => ("-".to_string(), "-".to_string()),
                    };
                    let state = z2m
                        .retained
                        .other
                        .get(&d.friendly_name)
                        .and_then(|v| v.get("state"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("-")
                        .to_string();
                    DeviceRow {
                        name: d.friendly_name.clone(),
                        device_type: d.device_type.clone(),
                        vendor,
                        model,
                        state,
                    }
                })
                .collect();

            if devices.is_empty() {
                println!("No devices found.");
                return;
            }

            println!("{}", Table::new(&devices));
        }
        Err(e) => {
            eprintln!("Connection failed: {e}");
        }
    }
}

async fn device_show(name_or_id: &str) {
    let config = match config::load_config() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error loading config: {e}");
            return;
        }
    };

    match client::Z2mClient::connect(&config).await {
        Ok(z2m) => {
            let device = match find_device(&z2m.retained, name_or_id) {
                Some(d) => d,
                None => {
                    eprintln!("Device not found: {name_or_id}");
                    return;
                }
            };

            // Device metadata
            println!("Name: {}", device.friendly_name);
            println!("IEEE Address: {}", device.ieee_address);
            println!("Type: {}", device.device_type);
            if let Some(def) = &device.definition {
                println!("Vendor: {}", def.vendor);
                println!("Model: {}", def.model);
                println!("Description: {}", def.description);
            }
            if let Some(power) = &device.power_source {
                println!("Power Source: {power}");
            }
            println!(
                "Interview: {}",
                if device.interview_completed {
                    "complete"
                } else if device.interviewing {
                    "in progress"
                } else {
                    "not started"
                }
            );
            println!("Disabled: {}", if device.disabled { "yes" } else { "no" });

            // Current state from retained messages
            if let Some(state_payload) = z2m.retained.other.get(&device.friendly_name) {
                println!();
                println!("State:");
                if let Some(obj) = state_payload.as_object() {
                    for (key, value) in obj {
                        let display = match value {
                            serde_json::Value::String(s) => s.clone(),
                            serde_json::Value::Null => "null".to_string(),
                            other => other.to_string(),
                        };
                        println!("  {key}: {display}");
                    }
                }
            }

            // Endpoint details
            if !device.endpoints.is_empty() {
                println!();
                println!("Endpoints:");
                let mut endpoint_ids: Vec<&String> = device.endpoints.keys().collect();
                endpoint_ids.sort();
                for ep_id in endpoint_ids {
                    let ep = &device.endpoints[ep_id];
                    println!("  Endpoint {ep_id}:");
                    if !ep.clusters.input.is_empty() {
                        println!("    Input clusters: {}", ep.clusters.input.join(", "));
                    }
                    if !ep.clusters.output.is_empty() {
                        println!("    Output clusters: {}", ep.clusters.output.join(", "));
                    }
                    if !ep.scenes.is_empty() {
                        let scenes: Vec<String> = ep
                            .scenes
                            .iter()
                            .map(|s| format!("{} ({})", s.name, s.id))
                            .collect();
                        println!("    Scenes: {}", scenes.join(", "));
                    }
                }
            }

            // Exposes capabilities
            if let Some(def) = &device.definition
                && !def.exposes.is_empty()
            {
                println!();
                println!("Capabilities:");
                for expose in &def.exposes {
                    print_expose(expose, 1);
                }
            }
        }
        Err(e) => {
            eprintln!("Connection failed: {e}");
        }
    }
}

/// Parse a value string with type coercion:
/// - ON/OFF/TOGGLE → string (device state commands)
/// - true/false → boolean
/// - numeric strings → number
/// - everything else → string
fn coerce_value(s: &str) -> serde_json::Value {
    match s {
        "ON" | "OFF" | "TOGGLE" => serde_json::Value::String(s.to_string()),
        "true" => serde_json::Value::Bool(true),
        "false" => serde_json::Value::Bool(false),
        _ => {
            if let Ok(n) = s.parse::<i64>() {
                serde_json::Value::Number(n.into())
            } else if let Ok(n) = s.parse::<f64>() {
                serde_json::Number::from_f64(n)
                    .map(serde_json::Value::Number)
                    .unwrap_or_else(|| serde_json::Value::String(s.to_string()))
            } else {
                serde_json::Value::String(s.to_string())
            }
        }
    }
}

async fn device_set(name: &str, values: &[String], json: Option<&str>) {
    let config = match config::load_config() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error loading config: {e}");
            return;
        }
    };

    // Build payload from --json or key=value pairs
    let payload = if let Some(raw) = json {
        match serde_json::from_str::<serde_json::Value>(raw) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("Invalid JSON payload: {e}");
                return;
            }
        }
    } else {
        if values.is_empty() {
            eprintln!("No values provided. Use key=value pairs or --json.");
            return;
        }
        let mut map = serde_json::Map::new();
        for kv in values {
            match kv.split_once('=') {
                Some((key, val)) => {
                    map.insert(key.to_string(), coerce_value(val));
                }
                None => {
                    eprintln!("Invalid key=value pair: {kv}");
                    return;
                }
            }
        }
        serde_json::Value::Object(map)
    };

    match client::Z2mClient::connect(&config).await {
        Ok(mut z2m) => {
            let device = match find_device(&z2m.retained, name) {
                Some(d) => d,
                None => {
                    eprintln!("Device not found: {name}");
                    return;
                }
            };

            let friendly_name = device.friendly_name.clone();
            let topic = format!("{friendly_name}/set");

            match z2m.request(&topic, payload).await {
                Ok(response) => {
                    println!("Device '{friendly_name}' updated.");
                    if let Some(obj) = response.payload.as_object() {
                        for (key, value) in obj {
                            let display = match value {
                                serde_json::Value::String(s) => s.clone(),
                                serde_json::Value::Null => "null".to_string(),
                                other => other.to_string(),
                            };
                            println!("  {key}: {display}");
                        }
                    }
                }
                Err(e) => eprintln!("Failed to set device state: {e}"),
            }
        }
        Err(e) => {
            eprintln!("Connection failed: {e}");
        }
    }
}

fn print_expose(expose: &serde_json::Value, indent: usize) {
    let prefix = "  ".repeat(indent);
    let name = expose.get("name").and_then(|v| v.as_str()).unwrap_or("-");
    let expose_type = expose
        .get("type")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");

    // Composite types (e.g., "light", "switch", "climate") have nested features
    if let Some(features) = expose.get("features").and_then(|v| v.as_array()) {
        println!("{prefix}{name} ({expose_type}):");
        for feature in features {
            print_expose(feature, indent + 1);
        }
        return;
    }

    // Leaf expose — show name, type, and value range/values
    let mut parts = vec![format!("{name} ({expose_type})")];
    if let Some(min) = expose.get("value_min")
        && let Some(max) = expose.get("value_max")
    {
        parts.push(format!("range: {min}..{max}"));
    }
    if let Some(values) = expose.get("values").and_then(|v| v.as_array()) {
        let vals: Vec<String> = values
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect();
        if !vals.is_empty() {
            parts.push(format!("values: [{}]", vals.join(", ")));
        }
    }
    if let Some(unit) = expose.get("unit").and_then(|v| v.as_str()) {
        parts.push(format!("unit: {unit}"));
    }

    println!("{prefix}{}", parts.join(", "));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coerce_value_on_off_toggle() {
        assert_eq!(coerce_value("ON"), serde_json::json!("ON"));
        assert_eq!(coerce_value("OFF"), serde_json::json!("OFF"));
        assert_eq!(coerce_value("TOGGLE"), serde_json::json!("TOGGLE"));
    }

    #[test]
    fn coerce_value_booleans() {
        assert_eq!(coerce_value("true"), serde_json::json!(true));
        assert_eq!(coerce_value("false"), serde_json::json!(false));
    }

    #[test]
    fn coerce_value_integers() {
        assert_eq!(coerce_value("0"), serde_json::json!(0));
        assert_eq!(coerce_value("255"), serde_json::json!(255));
        assert_eq!(coerce_value("-1"), serde_json::json!(-1));
    }

    #[test]
    fn coerce_value_floats() {
        assert_eq!(coerce_value("3.14"), serde_json::json!(3.14));
        assert_eq!(coerce_value("0.5"), serde_json::json!(0.5));
    }

    #[test]
    fn coerce_value_strings() {
        assert_eq!(coerce_value("red"), serde_json::json!("red"));
        assert_eq!(
            coerce_value("hello world"),
            serde_json::json!("hello world")
        );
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
