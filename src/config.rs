use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub server: ServerConfig,
}

#[derive(Debug, Deserialize)]
pub struct ServerConfig {
    #[serde(default = "default_url")]
    pub url: String,
    pub token: Option<String>,
}

fn default_url() -> String {
    "ws://localhost:8080".to_string()
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            url: default_url(),
            token: None,
        }
    }
}

/// Returns the path to the config file: `$XDG_CONFIG_HOME/z2m/config.toml`
pub fn config_path() -> Result<PathBuf> {
    let config_dir =
        dirs::config_dir().context("could not determine config directory for your platform")?;
    Ok(config_dir.join("z2m").join("config.toml"))
}

/// Loads the config from disk, returning defaults if the file doesn't exist.
pub fn load_config() -> Result<Config> {
    let path = config_path()?;

    if !path.exists() {
        return Ok(Config::default());
    }

    let contents = std::fs::read_to_string(&path)
        .with_context(|| format!("failed to read config file: {}", path.display()))?;

    let config: Config = toml::from_str(&contents)
        .with_context(|| format!("failed to parse config file: {}", path.display()))?;

    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_has_sensible_values() {
        let config = Config::default();
        assert_eq!(config.server.url, "ws://localhost:8080");
        assert!(config.server.token.is_none());
    }

    #[test]
    fn parse_full_config() {
        let toml = r#"
[server]
url = "ws://192.168.1.100:8080"
token = "my-secret-token"
"#;
        let config: Config = toml::from_str(toml).unwrap();
        assert_eq!(config.server.url, "ws://192.168.1.100:8080");
        assert_eq!(config.server.token.as_deref(), Some("my-secret-token"));
    }

    #[test]
    fn parse_config_without_token() {
        let toml = r#"
[server]
url = "ws://10.0.0.5:9090"
"#;
        let config: Config = toml::from_str(toml).unwrap();
        assert_eq!(config.server.url, "ws://10.0.0.5:9090");
        assert!(config.server.token.is_none());
    }

    #[test]
    fn parse_empty_config_uses_defaults() {
        let toml = "";
        let config: Config = toml::from_str(toml).unwrap();
        assert_eq!(config.server.url, "ws://localhost:8080");
        assert!(config.server.token.is_none());
    }

    #[test]
    fn malformed_config_returns_error() {
        let toml = "this is not valid toml [[[";
        let result: Result<Config, _> = toml::from_str(toml);
        assert!(result.is_err());
    }

    #[test]
    fn config_path_is_under_xdg_config() {
        let path = config_path().unwrap();
        assert!(path.ends_with("z2m/config.toml"));
    }
}
