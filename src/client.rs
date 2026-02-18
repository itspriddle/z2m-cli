use std::collections::HashMap;

use anyhow::{Context, Result, bail};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;
use tokio_tungstenite::{connect_async, tungstenite::Message};

use crate::config::Config;
use crate::models::{BridgeInfo, BridgeState, Device, Group};

/// Errors specific to the Z2M WebSocket client.
#[derive(Debug, Error)]
pub enum ClientError {
    #[error("authentication failed: server rejected token (close code 4401)")]
    AuthFailed,
    #[error("connection closed unexpectedly: code {code}, reason: {reason}")]
    ConnectionClosed { code: u16, reason: String },
}

/// A JSON message sent/received over the WebSocket.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WsMessage {
    pub topic: String,
    pub payload: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transaction: Option<String>,
}

/// Retained state received from Z2M on initial connection.
#[derive(Debug, Default)]
pub struct RetainedState {
    pub devices: Vec<Device>,
    pub groups: Vec<Group>,
    pub bridge_info: Option<BridgeInfo>,
    pub bridge_state: Option<BridgeState>,
    pub other: HashMap<String, Value>,
}

/// WebSocket client for the Zigbee2MQTT API.
pub struct Z2mClient {
    write: futures_util::stream::SplitSink<
        tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
        Message,
    >,
    read: futures_util::stream::SplitStream<
        tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
    >,
    pub retained: RetainedState,
}

impl Z2mClient {
    /// Connect to the Z2M WebSocket API and consume the initial retained state.
    pub async fn connect(config: &Config) -> Result<Self> {
        let url = build_url(config);

        let (ws_stream, _) = connect_async(&url)
            .await
            .with_context(|| format!("failed to connect to {}", url))?;

        let (write, mut read) = ws_stream.split();
        let mut retained = RetainedState::default();

        // Consume initial retained state messages.
        // Z2M sends a burst of retained messages on connect, then we stop
        // consuming once we see a non-retained topic or the stream pauses.
        loop {
            let msg =
                tokio::time::timeout(std::time::Duration::from_millis(500), read.next()).await;

            match msg {
                Ok(Some(Ok(Message::Text(text)))) => {
                    match serde_json::from_str::<WsMessage>(&text) {
                        Ok(ws_msg) => store_retained(&mut retained, &ws_msg),
                        Err(_) => continue,
                    }
                }
                Ok(Some(Ok(Message::Close(frame)))) => {
                    if let Some(frame) = frame {
                        let code: u16 = frame.code.into();
                        if code == 4401 {
                            return Err(ClientError::AuthFailed.into());
                        }
                        return Err(ClientError::ConnectionClosed {
                            code,
                            reason: frame.reason.to_string(),
                        }
                        .into());
                    }
                    bail!("connection closed without a close frame");
                }
                Ok(Some(Ok(
                    Message::Binary(_) | Message::Ping(_) | Message::Pong(_) | Message::Frame(_),
                ))) => continue,
                Ok(Some(Err(e))) => {
                    // Check if the underlying error contains a 4401 close code
                    let err_str = e.to_string();
                    if err_str.contains("4401") {
                        return Err(ClientError::AuthFailed.into());
                    }
                    return Err(e).context("WebSocket error during initial state");
                }
                // Timeout or stream ended — done reading retained state
                Ok(None) | Err(_) => break,
            }
        }

        Ok(Self {
            write,
            read,
            retained,
        })
    }

    /// Send a request and wait for the correlated response.
    pub async fn request(&mut self, topic: &str, payload: Value) -> Result<WsMessage> {
        let transaction = uuid::Uuid::new_v4().to_string();

        let msg = WsMessage {
            topic: topic.to_string(),
            payload,
            transaction: Some(transaction.clone()),
        };

        let text = serde_json::to_string(&msg).context("failed to serialize request")?;
        self.write
            .send(Message::Text(text.into()))
            .await
            .context("failed to send WebSocket message")?;

        // Wait for the response with matching transaction ID.
        let timeout = std::time::Duration::from_secs(10);
        let deadline = tokio::time::Instant::now() + timeout;

        loop {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                bail!("timed out waiting for response to topic '{topic}'");
            }

            let msg = tokio::time::timeout(remaining, self.read.next()).await;

            match msg {
                Ok(Some(Ok(Message::Text(text)))) => {
                    if let Ok(ws_msg) = serde_json::from_str::<WsMessage>(&text)
                        && ws_msg.transaction.as_deref() == Some(transaction.as_str())
                    {
                        return Ok(ws_msg);
                    }
                    // Not our response — could be a broadcast, skip it
                }
                Ok(Some(Ok(Message::Close(frame)))) => {
                    if let Some(frame) = frame {
                        let code: u16 = frame.code.into();
                        if code == 4401 {
                            return Err(ClientError::AuthFailed.into());
                        }
                        return Err(ClientError::ConnectionClosed {
                            code,
                            reason: frame.reason.to_string(),
                        }
                        .into());
                    }
                    bail!("connection closed while waiting for response");
                }
                Ok(Some(Ok(
                    Message::Binary(_) | Message::Ping(_) | Message::Pong(_) | Message::Frame(_),
                ))) => continue,
                Ok(Some(Err(e))) => {
                    return Err(e).context("WebSocket error while waiting for response");
                }
                Ok(None) => bail!("connection closed while waiting for response"),
                Err(_) => bail!("timed out waiting for response to topic '{topic}'"),
            }
        }
    }
}

fn build_url(config: &Config) -> String {
    match &config.server.token {
        Some(token) => format!("{}/api?token={}", config.server.url, token),
        None => format!("{}/api", config.server.url),
    }
}

fn store_retained(state: &mut RetainedState, msg: &WsMessage) {
    match msg.topic.as_str() {
        "bridge/devices" => {
            if let Ok(devices) = serde_json::from_value(msg.payload.clone()) {
                state.devices = devices;
            }
        }
        "bridge/groups" => {
            if let Ok(groups) = serde_json::from_value(msg.payload.clone()) {
                state.groups = groups;
            }
        }
        "bridge/info" => {
            if let Ok(info) = serde_json::from_value(msg.payload.clone()) {
                state.bridge_info = Some(info);
            }
        }
        "bridge/state" => {
            if let Ok(bs) = serde_json::from_value(msg.payload.clone()) {
                state.bridge_state = Some(bs);
            }
        }
        topic => {
            state.other.insert(topic.to_string(), msg.payload.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_url_with_token() {
        let config = Config {
            server: crate::config::ServerConfig {
                url: "ws://192.168.1.100:8080".to_string(),
                token: Some("secret123".to_string()),
            },
        };
        assert_eq!(
            build_url(&config),
            "ws://192.168.1.100:8080/api?token=secret123"
        );
    }

    #[test]
    fn build_url_without_token() {
        let config = Config {
            server: crate::config::ServerConfig {
                url: "ws://localhost:8080".to_string(),
                token: None,
            },
        };
        assert_eq!(build_url(&config), "ws://localhost:8080/api");
    }

    #[test]
    fn ws_message_serialization() {
        let msg = WsMessage {
            topic: "bridge/request/health_check".to_string(),
            payload: serde_json::json!({}),
            transaction: Some("test-uuid".to_string()),
        };
        let json = serde_json::to_value(&msg).unwrap();
        assert_eq!(json["topic"], "bridge/request/health_check");
        assert_eq!(json["transaction"], "test-uuid");
    }

    #[test]
    fn ws_message_serialization_omits_none_transaction() {
        let msg = WsMessage {
            topic: "test/topic".to_string(),
            payload: serde_json::json!({"key": "value"}),
            transaction: None,
        };
        let json = serde_json::to_string(&msg).unwrap();
        assert!(!json.contains("transaction"));
    }

    #[test]
    fn ws_message_deserialization() {
        let json = r#"{"topic":"bridge/devices","payload":[{"ieee_address":"0x00"}]}"#;
        let msg: WsMessage = serde_json::from_str(json).unwrap();
        assert_eq!(msg.topic, "bridge/devices");
        assert!(msg.transaction.is_none());
    }

    #[test]
    fn store_retained_devices() {
        let mut state = RetainedState::default();
        let msg = WsMessage {
            topic: "bridge/devices".to_string(),
            payload: serde_json::json!([{
                "ieee_address": "0x00",
                "type": "Router",
                "network_address": 1,
                "supported": true,
                "friendly_name": "Test",
                "disabled": false,
                "interviewing": false,
                "interview_completed": true,
                "endpoints": {}
            }]),
            transaction: None,
        };
        store_retained(&mut state, &msg);
        assert_eq!(state.devices.len(), 1);
        assert_eq!(state.devices[0].ieee_address, "0x00");
        assert!(state.groups.is_empty());
    }

    #[test]
    fn store_retained_groups() {
        let mut state = RetainedState::default();
        let msg = WsMessage {
            topic: "bridge/groups".to_string(),
            payload: serde_json::json!([{"id": 1, "friendly_name": "Living Room", "scenes": [], "members": []}]),
            transaction: None,
        };
        store_retained(&mut state, &msg);
        assert_eq!(state.groups.len(), 1);
        assert_eq!(state.groups[0].friendly_name, "Living Room");
    }

    #[test]
    fn store_retained_bridge_info() {
        let mut state = RetainedState::default();
        let msg = WsMessage {
            topic: "bridge/info".to_string(),
            payload: serde_json::json!({
                "version": "1.40.0",
                "coordinator": {"ieee_address": "0x00", "type": "zStack", "meta": {}},
                "log_level": "info",
                "permit_join": false,
                "restart_required": false,
                "config": {},
                "config_schema": {}
            }),
            transaction: None,
        };
        store_retained(&mut state, &msg);
        assert!(state.bridge_info.is_some());
        assert_eq!(state.bridge_info.unwrap().version, "1.40.0");
    }

    #[test]
    fn store_retained_bridge_state() {
        let mut state = RetainedState::default();
        let msg = WsMessage {
            topic: "bridge/state".to_string(),
            payload: serde_json::json!({"state": "online"}),
            transaction: None,
        };
        store_retained(&mut state, &msg);
        assert!(state.bridge_state.is_some());
        assert_eq!(state.bridge_state.unwrap().state, "online");
    }

    #[test]
    fn store_retained_other_topics() {
        let mut state = RetainedState::default();
        let msg = WsMessage {
            topic: "my_device".to_string(),
            payload: serde_json::json!({"state": "ON"}),
            transaction: None,
        };
        store_retained(&mut state, &msg);
        assert!(state.other.contains_key("my_device"));
    }

    #[test]
    fn client_error_display() {
        let err = ClientError::AuthFailed;
        assert_eq!(
            err.to_string(),
            "authentication failed: server rejected token (close code 4401)"
        );

        let err = ClientError::ConnectionClosed {
            code: 1000,
            reason: "normal closure".to_string(),
        };
        assert!(err.to_string().contains("1000"));
        assert!(err.to_string().contains("normal closure"));
    }
}
