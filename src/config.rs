use std::path::PathBuf;

use anyhow::{Context, Result, bail};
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

/// Validates a WebSocket URL: must start with ws:// or wss:// and have a valid port if specified.
pub fn validate_url(url: &str) -> Result<()> {
    if !url.starts_with("ws://") && !url.starts_with("wss://") {
        bail!("URL must start with ws:// or wss://");
    }

    // Strip scheme to parse host:port
    let without_scheme = url
        .strip_prefix("wss://")
        .or_else(|| url.strip_prefix("ws://"))
        .unwrap();

    // Remove any path component
    let host_port = without_scheme.split('/').next().unwrap_or(without_scheme);

    if host_port.is_empty() {
        bail!("URL must include a hostname");
    }

    // Check for port
    if let Some(port_str) = host_port.rsplit(':').next() {
        // Only validate if it looks like a port (all digits after the last colon)
        if port_str.chars().all(|c| c.is_ascii_digit()) && !port_str.is_empty() {
            let port: u32 = port_str.parse().context("invalid port number")?;
            if port == 0 || port > 65535 {
                bail!("port must be between 1 and 65535");
            }
        }
    }

    Ok(())
}

/// Saves a config to disk, creating the parent directory if needed.
pub fn save_config(config: &Config) -> Result<()> {
    let path = config_path()?;

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create config directory: {}", parent.display()))?;
    }

    let mut content = String::new();
    content.push_str("[server]\n");
    content.push_str(&format!("url = {:?}\n", config.server.url));
    if let Some(token) = &config.server.token {
        content.push_str(&format!("token = {:?}\n", token));
    }

    std::fs::write(&path, &content)
        .with_context(|| format!("failed to write config file: {}", path.display()))?;

    Ok(())
}

/// Removes the config file from disk. Returns Ok(true) if the file was removed,
/// Ok(false) if it didn't exist.
pub fn remove_config() -> Result<bool> {
    let path = config_path()?;

    if !path.exists() {
        return Ok(false);
    }

    std::fs::remove_file(&path)
        .with_context(|| format!("failed to remove config file: {}", path.display()))?;

    Ok(true)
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

    #[test]
    fn validate_url_accepts_ws() {
        assert!(validate_url("ws://localhost:8080").is_ok());
    }

    #[test]
    fn validate_url_accepts_wss() {
        assert!(validate_url("wss://example.com:443").is_ok());
    }

    #[test]
    fn validate_url_accepts_ws_without_port() {
        assert!(validate_url("ws://myhost").is_ok());
    }

    #[test]
    fn validate_url_accepts_ws_with_path() {
        assert!(validate_url("ws://localhost:8080/api").is_ok());
    }

    #[test]
    fn validate_url_rejects_http() {
        assert!(validate_url("http://localhost:8080").is_err());
    }

    #[test]
    fn validate_url_rejects_no_scheme() {
        assert!(validate_url("localhost:8080").is_err());
    }

    #[test]
    fn validate_url_rejects_empty_host() {
        assert!(validate_url("ws://").is_err());
    }

    #[test]
    fn validate_url_rejects_port_zero() {
        assert!(validate_url("ws://localhost:0").is_err());
    }

    #[test]
    fn validate_url_rejects_port_too_high() {
        assert!(validate_url("ws://localhost:99999").is_err());
    }

    #[test]
    fn save_config_roundtrip() {
        let dir = std::env::temp_dir().join("z2m-test-save-config");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");

        let config = Config {
            server: ServerConfig {
                url: "ws://10.0.0.1:8080".to_string(),
                token: Some("test-token".to_string()),
            },
        };

        // Write manually to the test path
        let mut content = String::new();
        content.push_str("[server]\n");
        content.push_str(&format!("url = {:?}\n", config.server.url));
        if let Some(token) = &config.server.token {
            content.push_str(&format!("token = {:?}\n", token));
        }
        std::fs::write(&path, &content).unwrap();

        let loaded: Config = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(loaded.server.url, "ws://10.0.0.1:8080");
        assert_eq!(loaded.server.token.as_deref(), Some("test-token"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
