//! System telemetry, notifications, power management, overlay, and theme models.

use serde::{Deserialize, Serialize};

use crate::window::WindowId;

/// Visual polarity for the Anju shell theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

/// PipeWire/WirePlumber default audio sink state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioState {
    /// Linear volume ratio (`0.0` = silent, `1.0` = 100%, up to `1.5`).
    pub volume: f64,
    pub muted: bool,
    #[serde(default)]
    pub sink_name: Option<String>,
}

impl Default for AudioState {
    fn default() -> Self {
        Self {
            volume: 0.75,
            muted: false,
            sink_name: None,
        }
    }
}

/// Active network transport classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NetworkKind {
    #[default]
    Disconnected,
    Ethernet,
    Wifi,
    Other,
}

/// NetworkManager connectivity snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct NetworkState {
    pub enabled: bool,
    pub connected: bool,
    pub kind: NetworkKind,
    #[serde(default)]
    pub ssid: Option<String>,
    #[serde(default)]
    pub device_name: Option<String>,
    #[serde(default)]
    pub signal_strength: Option<u8>,
}

/// Freedesktop notification urgency level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationUrgency {
    Low,
    #[default]
    Normal,
    Critical,
}

/// Desktop notification received via `org.freedesktop.Notifications`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationItem {
    pub id: u32,
    pub app_name: String,
    #[serde(default)]
    pub app_icon: Option<String>,
    pub summary: String,
    pub body: String,
    #[serde(default)]
    pub urgency: NotificationUrgency,
    /// Creation timestamp in Unix epoch milliseconds.
    pub timestamp_ms: u64,
}

/// Session and machine power actions dispatched via `systemd-logind` or compositor exit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerAction {
    Logout,
    Reboot,
    Shutdown,
    Suspend,
}

/// Active display output geometry and scale.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutputInfo {
    pub name: String,
    pub width: i32,
    pub height: i32,
    pub scale: f64,
    pub refresh_mhz: i32,
}

impl Default for OutputInfo {
    fn default() -> Self {
        Self {
            name: "Virtual-1".to_string(),
            width: 1920,
            height: 1080,
            scale: 1.0,
            refresh_mhz: 60_000,
        }
    }
}

/// Mutual visibility state of shell overlay surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ShellOverlayState {
    pub start_screen_open: bool,
    pub action_center_open: bool,
    pub task_view_open: bool,
    pub do_not_disturb: bool,
}

/// Live Alt+Tab window switcher state driven by compositor keyboard grabs.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AltTabState {
    pub active: bool,
    #[serde(default)]
    pub window_ids: Vec<WindowId>,
    pub selected_index: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_types_roundtrip() {
        let audio = AudioState {
            volume: 0.65,
            muted: false,
            sink_name: Some("Built-in Audio Analog Stereo".to_string()),
        };
        let encoded_audio = serde_json::to_string(&audio).expect("serialize audio");
        let decoded_audio: AudioState =
            serde_json::from_str(&encoded_audio).expect("deserialize audio");
        assert_eq!(audio, decoded_audio);

        let network = NetworkState {
            enabled: true,
            connected: true,
            kind: NetworkKind::Ethernet,
            ssid: None,
            device_name: Some("ens33".to_string()),
            signal_strength: None,
        };
        let encoded_net = serde_json::to_string(&network).expect("serialize network");
        let decoded_net: NetworkState =
            serde_json::from_str(&encoded_net).expect("deserialize network");
        assert_eq!(network, decoded_net);

        let notif = NotificationItem {
            id: 9,
            app_name: "notify-send".to_string(),
            app_icon: None,
            summary: "Build succeeded".to_string(),
            body: "anju-wm release bundle is ready.".to_string(),
            urgency: NotificationUrgency::Normal,
            timestamp_ms: 1_765_000_000_000,
        };
        let encoded_notif = serde_json::to_string(&notif).expect("serialize notification");
        let decoded_notif: NotificationItem =
            serde_json::from_str(&encoded_notif).expect("deserialize notification");
        assert_eq!(notif, decoded_notif);

        let alt_tab = AltTabState {
            active: true,
            window_ids: vec![WindowId(1), WindowId(2)],
            selected_index: 1,
        };
        let encoded_alt = serde_json::to_string(&alt_tab).expect("serialize alt-tab");
        let decoded_alt: AltTabState =
            serde_json::from_str(&encoded_alt).expect("deserialize alt-tab");
        assert_eq!(alt_tab, decoded_alt);
    }
}
