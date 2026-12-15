//! Audio goes through PipeWire whenever it is running.
//!
//! pjproject has no native PipeWire backend, so Kurzwahl uses its ALSA backend
//! with PipeWire's ALSA plugin: the `pipewire` PCM follows PipeWire's default
//! device, and `pipewire:NODE=<serial>` targets one sink or source. When PipeWire
//! is available these are the *only* devices registered with pjmedia, so raw
//! hardware PCMs (which fail or steal the card from PipeWire) are never opened.

use std::path::PathBuf;
use std::sync::Mutex;

/// The ALSA PCM that follows PipeWire's default sink and source.
pub const DEFAULT_PCM: &str = "pipewire";
const NODE_PREFIX: &str = "pipewire:NODE=";

/// A PipeWire audio sink or source.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// `object.serial`: short and unique while PipeWire runs, used in the PCM name.
    pub serial: u64,
    /// `node.name`: stable across restarts, stored in the settings.
    pub name: String,
    pub description: String,
    pub sink: bool,
}

impl Node {
    pub fn pcm(&self) -> String {
        format!("{NODE_PREFIX}{}", self.serial)
    }
}

/// `Some` while PipeWire is the audio backend.
static ACTIVE: Mutex<Option<Vec<Node>>> = Mutex::new(None);

pub fn set_active(nodes: Option<Vec<Node>>) {
    *ACTIVE.lock().unwrap() = nodes;
}

pub fn active() -> Option<Vec<Node>> {
    ACTIVE.lock().unwrap().clone()
}

/// The node behind a `pipewire:NODE=<serial>` PCM name.
pub fn node_for_pcm<'a>(nodes: &'a [Node], pcm: &str) -> Option<&'a Node> {
    let serial: u64 = pcm.strip_prefix(NODE_PREFIX)?.parse().ok()?;
    nodes.iter().find(|n| n.serial == serial)
}

/// Whether a PipeWire server is listening for this user.
pub fn available() -> bool {
    // Same lookup order as libpipewire.
    let runtime = std::env::var_os("PIPEWIRE_RUNTIME_DIR")
        .or_else(|| std::env::var_os("XDG_RUNTIME_DIR"))
        .map(PathBuf::from);
    let remote = std::env::var("PIPEWIRE_REMOTE").unwrap_or_else(|_| "pipewire-0".into());
    let socket = if remote.starts_with('/') {
        PathBuf::from(remote)
    } else {
        match runtime {
            Some(dir) => dir.join(remote),
            None => return false,
        }
    };
    socket.exists()
}

/// Lists audio sinks and sources with `pw-dump`. Empty if it is missing; the
/// default `pipewire` PCM still works then.
pub fn nodes() -> Vec<Node> {
    match std::process::Command::new("pw-dump").stderr(std::process::Stdio::null()).output() {
        Ok(out) if out.status.success() => parse_nodes(&String::from_utf8_lossy(&out.stdout)),
        _ => Vec::new(),
    }
}

pub fn parse_nodes(json: &str) -> Vec<Node> {
    let Ok(serde_json::Value::Array(objects)) = serde_json::from_str(json) else {
        return Vec::new();
    };
    let mut nodes = Vec::new();
    for o in &objects {
        if o["type"] != "PipeWire:Interface:Node" {
            continue;
        }
        let props = &o["info"]["props"];
        let class = props["media.class"].as_str().unwrap_or_default();
        let sink = match class {
            "Audio/Sink" => true,
            "Audio/Source" | "Audio/Source/Virtual" => false,
            _ => continue,
        };
        let serial = props["object.serial"]
            .as_u64()
            .or_else(|| props["object.serial"].as_str().and_then(|s| s.parse().ok()));
        let (Some(serial), Some(name)) = (serial, props["node.name"].as_str()) else {
            continue;
        };
        let description = props["node.description"]
            .as_str()
            .or_else(|| props["node.nick"].as_str())
            .unwrap_or(name)
            .to_string();
        nodes.push(Node { serial, name: name.to_string(), description, sink });
    }
    nodes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sinks_and_sources() {
        let json = r#"[
            {"id": 30, "type": "PipeWire:Interface:Client", "info": {"props": {}}},
            {"id": 45, "type": "PipeWire:Interface:Node", "info": {"props": {
                "media.class": "Audio/Sink", "object.serial": 61,
                "node.name": "alsa_output.usb-Headset-00.analog-stereo",
                "node.description": "Headset Analog Stereo"}}},
            {"id": 61, "type": "PipeWire:Interface:Node", "info": {"props": {
                "media.class": "Audio/Source", "object.serial": "62",
                "node.name": "alsa_input.usb-Headset-00.mono-fallback"}}},
            {"id": 70, "type": "PipeWire:Interface:Node", "info": {"props": {
                "media.class": "Stream/Output/Audio", "object.serial": 90, "node.name": "firefox"}}}
        ]"#;
        let nodes = parse_nodes(json);
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0].pcm(), "pipewire:NODE=61");
        assert!(nodes[0].sink);
        assert_eq!(nodes[0].description, "Headset Analog Stereo");
        assert!(!nodes[1].sink);
        assert_eq!(nodes[1].serial, 62);
        assert_eq!(nodes[1].description, "alsa_input.usb-Headset-00.mono-fallback");
        assert_eq!(node_for_pcm(&nodes, "pipewire:NODE=62").unwrap().name, nodes[1].name);
        assert!(node_for_pcm(&nodes, "pipewire").is_none());
        assert!(parse_nodes("not json").is_empty());
    }
}
