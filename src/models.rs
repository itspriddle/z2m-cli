#![allow(dead_code)]

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::Value;

// -- API Response Envelope --

/// API response envelope for `bridge/response/*` topics.
#[derive(Debug, Deserialize)]
pub struct ApiResponse {
    pub status: String,
    pub data: Value,
    pub error: Option<String>,
    pub transaction: Option<String>,
}

impl ApiResponse {
    pub fn is_ok(&self) -> bool {
        self.status == "ok"
    }
}

// -- Bridge --

/// Bridge state from the `bridge/state` topic.
#[derive(Debug, Deserialize)]
pub struct BridgeState {
    pub state: String,
}

/// Bridge info from the `bridge/info` topic.
#[derive(Debug, Deserialize)]
pub struct BridgeInfo {
    pub version: String,
    pub commit: Option<String>,
    pub coordinator: BridgeCoordinator,
    pub log_level: String,
    pub permit_join: bool,
    pub permit_join_end: Option<u64>,
    pub restart_required: bool,
    pub config: Value,
    pub config_schema: Value,
}

/// Coordinator info nested within `BridgeInfo`.
#[derive(Debug, Deserialize)]
pub struct BridgeCoordinator {
    pub ieee_address: String,
    #[serde(rename = "type")]
    pub coordinator_type: String,
    #[serde(default)]
    pub meta: HashMap<String, Value>,
}

// -- Devices --

/// A Zigbee device from the `bridge/devices` topic.
#[derive(Debug, Deserialize)]
pub struct Device {
    pub ieee_address: String,
    #[serde(rename = "type")]
    pub device_type: String,
    pub network_address: u16,
    pub supported: bool,
    pub friendly_name: String,
    pub disabled: bool,
    pub description: Option<String>,
    pub definition: Option<DeviceDefinition>,
    pub power_source: Option<String>,
    pub software_build_id: Option<String>,
    pub date_code: Option<String>,
    pub model_id: Option<String>,
    pub interviewing: bool,
    pub interview_completed: bool,
    pub interview_state: Option<String>,
    pub manufacturer: Option<String>,
    #[serde(default)]
    pub endpoints: HashMap<String, DeviceEndpoint>,
}

/// Device definition with vendor/model info.
#[derive(Debug, Deserialize)]
pub struct DeviceDefinition {
    pub model: String,
    pub vendor: String,
    pub description: String,
    pub exposes: Vec<Value>,
    pub supports_ota: bool,
    #[serde(default)]
    pub options: Vec<Value>,
    pub icon: Option<String>,
}

/// A device endpoint with bindings, clusters, and scenes.
#[derive(Debug, Deserialize)]
pub struct DeviceEndpoint {
    #[serde(default)]
    pub bindings: Vec<EndpointBinding>,
    #[serde(default)]
    pub configured_reportings: Vec<ConfiguredReporting>,
    #[serde(default)]
    pub clusters: EndpointClusters,
    #[serde(default)]
    pub scenes: Vec<Scene>,
}

/// Binding on a device endpoint.
#[derive(Debug, Deserialize)]
pub struct EndpointBinding {
    pub cluster: String,
    pub target: BindingTarget,
}

/// Target of an endpoint binding — either another endpoint or a group.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum BindingTarget {
    Endpoint { ieee_address: String, endpoint: u8 },
    Group { id: u32 },
}

/// Configured reporting entry on an endpoint.
#[derive(Debug, Deserialize)]
pub struct ConfiguredReporting {
    pub cluster: String,
    pub attribute: Value,
    pub minimum_report_interval: u32,
    pub maximum_report_interval: u32,
    pub reportable_change: f64,
}

/// Input and output clusters on an endpoint.
#[derive(Debug, Default, Deserialize)]
pub struct EndpointClusters {
    #[serde(default)]
    pub input: Vec<String>,
    #[serde(default)]
    pub output: Vec<String>,
}

// -- Groups --

/// A Zigbee group from the `bridge/groups` topic.
#[derive(Debug, Deserialize)]
pub struct Group {
    pub id: u32,
    pub friendly_name: String,
    pub description: Option<String>,
    #[serde(default)]
    pub scenes: Vec<Scene>,
    #[serde(default)]
    pub members: Vec<GroupMember>,
}

/// A member of a group, referencing a device endpoint.
#[derive(Debug, Deserialize)]
pub struct GroupMember {
    pub ieee_address: String,
    pub endpoint: u8,
}

// -- Scenes --

/// A scene on a group or device endpoint.
#[derive(Debug, Deserialize)]
pub struct Scene {
    pub id: u32,
    pub name: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserialize_api_response_ok() {
        let json = r#"{"status":"ok","data":{"healthy":true},"transaction":"abc-123"}"#;
        let resp: ApiResponse = serde_json::from_str(json).unwrap();
        assert!(resp.is_ok());
        assert_eq!(resp.transaction.as_deref(), Some("abc-123"));
        assert!(resp.error.is_none());
    }

    #[test]
    fn deserialize_api_response_error() {
        let json = r#"{"status":"error","data":{},"error":"entity not found"}"#;
        let resp: ApiResponse = serde_json::from_str(json).unwrap();
        assert!(!resp.is_ok());
        assert_eq!(resp.error.as_deref(), Some("entity not found"));
    }

    #[test]
    fn deserialize_bridge_state() {
        let json = r#"{"state":"online"}"#;
        let state: BridgeState = serde_json::from_str(json).unwrap();
        assert_eq!(state.state, "online");
    }

    #[test]
    fn deserialize_bridge_info() {
        let json = r#"{
            "version": "1.40.0",
            "commit": "abc123",
            "coordinator": {
                "ieee_address": "0x00124b002345abcd",
                "type": "zStack3x0",
                "meta": {"revision": 20240101}
            },
            "log_level": "info",
            "permit_join": false,
            "restart_required": false,
            "config": {},
            "config_schema": {}
        }"#;
        let info: BridgeInfo = serde_json::from_str(json).unwrap();
        assert_eq!(info.version, "1.40.0");
        assert_eq!(info.commit.as_deref(), Some("abc123"));
        assert_eq!(info.coordinator.coordinator_type, "zStack3x0");
        assert!(!info.permit_join);
    }

    #[test]
    fn deserialize_device() {
        let json = r#"{
            "ieee_address": "0x00158d0001234567",
            "type": "Router",
            "network_address": 1234,
            "supported": true,
            "friendly_name": "Living Room Light",
            "disabled": false,
            "definition": {
                "model": "LED1545G12",
                "vendor": "IKEA",
                "description": "TRADFRI LED bulb E26/E27 980 lumen",
                "exposes": [{"type": "light"}],
                "supports_ota": true,
                "options": []
            },
            "power_source": "Mains (single phase)",
            "model_id": "TRADFRI bulb E26 opal 980lm",
            "interviewing": false,
            "interview_completed": true,
            "endpoints": {
                "1": {
                    "bindings": [],
                    "configured_reportings": [],
                    "clusters": {"input": ["genOnOff", "genLevelCtrl"], "output": []},
                    "scenes": [{"id": 1, "name": "Bright"}]
                }
            }
        }"#;
        let device: Device = serde_json::from_str(json).unwrap();
        assert_eq!(device.friendly_name, "Living Room Light");
        assert_eq!(device.device_type, "Router");
        assert!(device.definition.is_some());
        let def = device.definition.unwrap();
        assert_eq!(def.vendor, "IKEA");
        assert!(device.endpoints.contains_key("1"));
        let ep = &device.endpoints["1"];
        assert_eq!(ep.scenes.len(), 1);
        assert_eq!(ep.scenes[0].name, "Bright");
        assert_eq!(ep.clusters.input.len(), 2);
    }

    #[test]
    fn deserialize_device_minimal() {
        let json = r#"{
            "ieee_address": "0x00124b002345abcd",
            "type": "Coordinator",
            "network_address": 0,
            "supported": false,
            "friendly_name": "Coordinator",
            "disabled": false,
            "definition": null,
            "interviewing": false,
            "interview_completed": true,
            "endpoints": {}
        }"#;
        let device: Device = serde_json::from_str(json).unwrap();
        assert_eq!(device.device_type, "Coordinator");
        assert!(device.definition.is_none());
        assert!(device.power_source.is_none());
    }

    #[test]
    fn deserialize_group() {
        let json = r#"{
            "id": 1,
            "friendly_name": "Living Room",
            "description": "All living room lights",
            "scenes": [{"id": 1, "name": "Bright"}, {"id": 2, "name": "Dim"}],
            "members": [
                {"ieee_address": "0x00158d0001234567", "endpoint": 1},
                {"ieee_address": "0x00158d0009876543", "endpoint": 1}
            ]
        }"#;
        let group: Group = serde_json::from_str(json).unwrap();
        assert_eq!(group.id, 1);
        assert_eq!(group.friendly_name, "Living Room");
        assert_eq!(group.scenes.len(), 2);
        assert_eq!(group.members.len(), 2);
        assert_eq!(group.members[0].endpoint, 1);
    }

    #[test]
    fn deserialize_group_empty() {
        let json = r#"{"id": 5, "friendly_name": "Empty Group", "scenes": [], "members": []}"#;
        let group: Group = serde_json::from_str(json).unwrap();
        assert_eq!(group.id, 5);
        assert!(group.scenes.is_empty());
        assert!(group.members.is_empty());
        assert!(group.description.is_none());
    }

    #[test]
    fn deserialize_scene() {
        let json = r#"{"id": 3, "name": "Movie Night"}"#;
        let scene: Scene = serde_json::from_str(json).unwrap();
        assert_eq!(scene.id, 3);
        assert_eq!(scene.name, "Movie Night");
    }

    #[test]
    fn deserialize_binding_target_endpoint() {
        let json = r#"{"type": "endpoint", "ieee_address": "0x001122", "endpoint": 1}"#;
        let target: BindingTarget = serde_json::from_str(json).unwrap();
        match target {
            BindingTarget::Endpoint {
                ieee_address,
                endpoint,
            } => {
                assert_eq!(ieee_address, "0x001122");
                assert_eq!(endpoint, 1);
            }
            _ => panic!("expected endpoint binding target"),
        }
    }

    #[test]
    fn deserialize_binding_target_group() {
        let json = r#"{"type": "group", "id": 42}"#;
        let target: BindingTarget = serde_json::from_str(json).unwrap();
        match target {
            BindingTarget::Group { id } => assert_eq!(id, 42),
            _ => panic!("expected group binding target"),
        }
    }

    #[test]
    fn deserialize_device_list() {
        let json = r#"[
            {
                "ieee_address": "0x001",
                "type": "Coordinator",
                "network_address": 0,
                "supported": false,
                "friendly_name": "Coordinator",
                "disabled": false,
                "definition": null,
                "interviewing": false,
                "interview_completed": true,
                "endpoints": {}
            },
            {
                "ieee_address": "0x002",
                "type": "Router",
                "network_address": 100,
                "supported": true,
                "friendly_name": "Desk Lamp",
                "disabled": false,
                "definition": {
                    "model": "LED1545G12",
                    "vendor": "IKEA",
                    "description": "TRADFRI bulb",
                    "exposes": [],
                    "supports_ota": false,
                    "options": []
                },
                "power_source": "Mains (single phase)",
                "interviewing": false,
                "interview_completed": true,
                "endpoints": {}
            }
        ]"#;
        let devices: Vec<Device> = serde_json::from_str(json).unwrap();
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].device_type, "Coordinator");
        assert_eq!(devices[1].friendly_name, "Desk Lamp");
    }

    #[test]
    fn deserialize_group_list() {
        let json = r#"[
            {"id": 1, "friendly_name": "G1", "scenes": [], "members": []},
            {"id": 2, "friendly_name": "G2", "scenes": [{"id": 1, "name": "S1"}], "members": [{"ieee_address": "0x001", "endpoint": 1}]}
        ]"#;
        let groups: Vec<Group> = serde_json::from_str(json).unwrap();
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[1].members.len(), 1);
    }

    #[test]
    fn deserialize_endpoint_with_bindings_and_reportings() {
        let json = r#"{
            "bindings": [
                {"cluster": "genOnOff", "target": {"type": "group", "id": 1}},
                {"cluster": "genLevelCtrl", "target": {"type": "endpoint", "ieee_address": "0x001", "endpoint": 2}}
            ],
            "configured_reportings": [
                {"cluster": "msTemperatureMeasurement", "attribute": "measuredValue", "minimum_report_interval": 10, "maximum_report_interval": 300, "reportable_change": 50.0}
            ],
            "clusters": {"input": ["genOnOff"], "output": []},
            "scenes": []
        }"#;
        let ep: DeviceEndpoint = serde_json::from_str(json).unwrap();
        assert_eq!(ep.bindings.len(), 2);
        assert_eq!(ep.configured_reportings.len(), 1);
        assert_eq!(
            ep.configured_reportings[0].cluster,
            "msTemperatureMeasurement"
        );
    }
}
