//! Platform Channel names, Flutter -> Rust commands, and Rust -> Flutter events.
//!
//! All `anju/*` channels carry UTF-8 JSON payloads via Flutter's
//! `BasicMessageChannel<String>(channel, StringCodec())`.

use serde::{Deserialize, Serialize};

use crate::apps::DesktopAppEntry;
use crate::config::AnjuConfig;
use crate::system::{
    AltTabState, AudioState, NetworkState, NotificationItem, OutputInfo, PowerAction,
    ShellOverlayState, ThemeMode,
};
use crate::window::{
    PopupSnapshot, ResizeEdge, SnapPreviewState, SnapZone, WindowId, WindowRect, WindowSnapshot,
};
use crate::workspace::WorkspaceSnapshot;

/// Window list, focus, geometry, popup, and snap preview channel.
pub const CHANNEL_WINDOWS: &str = "anju/windows";

/// Interactive window drag and 8-edge resize channel.
pub const CHANNEL_INPUT: &str = "anju/input";

/// Workspaces, Start Screen, Action Center, Task View, Alt+Tab, and display output channel.
pub const CHANNEL_SHELL: &str = "anju/shell";

/// Installed `.desktop` applications and launch command channel.
pub const CHANNEL_APPS: &str = "anju/apps";

/// PipeWire audio, NetworkManager, notifications, and power actions channel.
pub const CHANNEL_SYSTEM: &str = "anju/system";

/// Theme polarity and persistent `config.toml` synchronization channel.
pub const CHANNEL_CONFIG: &str = "anju/config";

/// Exhaustive list of custom `anju/*` Platform Channels.
pub const ALL_ANJU_CHANNELS: &[&str] = &[
    CHANNEL_WINDOWS,
    CHANNEL_INPUT,
    CHANNEL_SHELL,
    CHANNEL_APPS,
    CHANNEL_SYSTEM,
    CHANNEL_CONFIG,
];

/// Command sent from the Flutter desktop shell to the Rust Wayland compositor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ShellCommand {
    // --- anju/windows ---
    FocusWindow {
        window_id: WindowId,
    },
    CloseWindow {
        window_id: WindowId,
    },
    MinimizeWindow {
        window_id: WindowId,
    },
    MaximizeWindow {
        window_id: WindowId,
    },
    RestoreWindow {
        window_id: WindowId,
    },
    SnapWindow {
        window_id: WindowId,
        zone: SnapZone,
    },
    SetWindowRect {
        window_id: WindowId,
        rect: WindowRect,
    },
    MoveWindowToWorkspace {
        window_id: WindowId,
        workspace: usize,
    },

    // --- anju/input ---
    BeginMove {
        window_id: WindowId,
        pointer_x: f64,
        pointer_y: f64,
    },
    UpdateMove {
        window_id: WindowId,
        pointer_x: f64,
        pointer_y: f64,
    },
    EndMove {
        window_id: WindowId,
    },
    BeginResize {
        window_id: WindowId,
        edge: ResizeEdge,
        pointer_x: f64,
        pointer_y: f64,
    },
    UpdateResize {
        window_id: WindowId,
        pointer_x: f64,
        pointer_y: f64,
    },
    EndResize {
        window_id: WindowId,
    },

    // --- anju/shell ---
    SwitchWorkspace {
        index: usize,
    },
    ToggleStartScreen,
    ToggleActionCenter,
    ToggleTaskView,
    ShowDesktop,
    SetOverlayState {
        state: ShellOverlayState,
    },
    SelectAltTabWindow {
        window_id: WindowId,
    },
    RequestInitialState,

    // --- anju/apps ---
    LaunchApp {
        app_id: String,
    },
    LaunchCommand {
        command: String,
    },
    RefreshApps,

    // --- anju/system ---
    SetVolume {
        volume: f64,
    },
    ToggleMute,
    ToggleNetwork {
        enabled: bool,
    },
    DismissNotification {
        id: u32,
    },
    ClearNotifications,
    PowerAction {
        action: PowerAction,
    },

    // --- anju/config ---
    SetThemeMode {
        mode: ThemeMode,
    },
    UpdateConfig {
        config: AnjuConfig,
    },
}

impl ShellCommand {
    /// Returns the canonical `anju/*` channel name associated with this command.
    #[must_use]
    pub const fn channel(&self) -> &'static str {
        match self {
            Self::FocusWindow { .. }
            | Self::CloseWindow { .. }
            | Self::MinimizeWindow { .. }
            | Self::MaximizeWindow { .. }
            | Self::RestoreWindow { .. }
            | Self::SnapWindow { .. }
            | Self::SetWindowRect { .. }
            | Self::MoveWindowToWorkspace { .. } => CHANNEL_WINDOWS,

            Self::BeginMove { .. }
            | Self::UpdateMove { .. }
            | Self::EndMove { .. }
            | Self::BeginResize { .. }
            | Self::UpdateResize { .. }
            | Self::EndResize { .. } => CHANNEL_INPUT,

            Self::SwitchWorkspace { .. }
            | Self::ToggleStartScreen
            | Self::ToggleActionCenter
            | Self::ToggleTaskView
            | Self::ShowDesktop
            | Self::SetOverlayState { .. }
            | Self::SelectAltTabWindow { .. }
            | Self::RequestInitialState => CHANNEL_SHELL,

            Self::LaunchApp { .. } | Self::LaunchCommand { .. } | Self::RefreshApps => CHANNEL_APPS,

            Self::SetVolume { .. }
            | Self::ToggleMute
            | Self::ToggleNetwork { .. }
            | Self::DismissNotification { .. }
            | Self::ClearNotifications
            | Self::PowerAction { .. } => CHANNEL_SYSTEM,

            Self::SetThemeMode { .. } | Self::UpdateConfig { .. } => CHANNEL_CONFIG,
        }
    }
}

/// Event pushed from the Rust Wayland compositor to the Flutter desktop shell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CompositorEvent {
    // --- anju/windows ---
    WindowsChanged { windows: Vec<WindowSnapshot> },
    PopupsChanged { popups: Vec<PopupSnapshot> },
    SnapPreviewChanged { preview: SnapPreviewState },

    // --- anju/shell ---
    WorkspacesChanged { snapshot: WorkspaceSnapshot },
    ShellOverlayChanged { state: ShellOverlayState },
    AltTabStateChanged { state: AltTabState },
    OutputChanged { output: OutputInfo },

    // --- anju/apps ---
    AppsChanged { apps: Vec<DesktopAppEntry> },

    // --- anju/system ---
    AudioChanged { audio: AudioState },
    NetworkChanged { network: NetworkState },
    NotificationAdded { notification: NotificationItem },
    NotificationClosed { id: u32 },

    // --- anju/config ---
    ConfigChanged { config: AnjuConfig },
}

impl CompositorEvent {
    /// Returns the canonical `anju/*` channel name on which this event is emitted.
    #[must_use]
    pub const fn channel(&self) -> &'static str {
        match self {
            Self::WindowsChanged { .. }
            | Self::PopupsChanged { .. }
            | Self::SnapPreviewChanged { .. } => CHANNEL_WINDOWS,

            Self::WorkspacesChanged { .. }
            | Self::ShellOverlayChanged { .. }
            | Self::AltTabStateChanged { .. }
            | Self::OutputChanged { .. } => CHANNEL_SHELL,

            Self::AppsChanged { .. } => CHANNEL_APPS,

            Self::AudioChanged { .. }
            | Self::NetworkChanged { .. }
            | Self::NotificationAdded { .. }
            | Self::NotificationClosed { .. } => CHANNEL_SYSTEM,

            Self::ConfigChanged { .. } => CHANNEL_CONFIG,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::{NetworkKind, NotificationUrgency};
    use crate::window::{DecorationMode, WindowState};

    #[test]
    fn shell_command_all_variants_roundtrip() {
        let commands = vec![
            ShellCommand::FocusWindow {
                window_id: WindowId(1),
            },
            ShellCommand::CloseWindow {
                window_id: WindowId(2),
            },
            ShellCommand::MinimizeWindow {
                window_id: WindowId(3),
            },
            ShellCommand::MaximizeWindow {
                window_id: WindowId(4),
            },
            ShellCommand::RestoreWindow {
                window_id: WindowId(5),
            },
            ShellCommand::SnapWindow {
                window_id: WindowId(6),
                zone: SnapZone::LeftHalf,
            },
            ShellCommand::SetWindowRect {
                window_id: WindowId(7),
                rect: WindowRect::new(10, 20, 800, 600),
            },
            ShellCommand::MoveWindowToWorkspace {
                window_id: WindowId(7),
                workspace: 2,
            },
            ShellCommand::BeginMove {
                window_id: WindowId(1),
                pointer_x: 320.5,
                pointer_y: 12.0,
            },
            ShellCommand::UpdateMove {
                window_id: WindowId(1),
                pointer_x: 340.5,
                pointer_y: 22.0,
            },
            ShellCommand::EndMove {
                window_id: WindowId(1),
            },
            ShellCommand::BeginResize {
                window_id: WindowId(1),
                edge: ResizeEdge::BottomRight,
                pointer_x: 900.0,
                pointer_y: 620.0,
            },
            ShellCommand::UpdateResize {
                window_id: WindowId(1),
                pointer_x: 950.0,
                pointer_y: 650.0,
            },
            ShellCommand::EndResize {
                window_id: WindowId(1),
            },
            ShellCommand::SwitchWorkspace { index: 1 },
            ShellCommand::ToggleStartScreen,
            ShellCommand::ToggleActionCenter,
            ShellCommand::ToggleTaskView,
            ShellCommand::ShowDesktop,
            ShellCommand::SetOverlayState {
                state: ShellOverlayState {
                    start_screen_open: true,
                    action_center_open: false,
                    task_view_open: false,
                    do_not_disturb: true,
                },
            },
            ShellCommand::SelectAltTabWindow {
                window_id: WindowId(1),
            },
            ShellCommand::RequestInitialState,
            ShellCommand::LaunchApp {
                app_id: "firefox".to_string(),
            },
            ShellCommand::LaunchCommand {
                command: "gnome-terminal".to_string(),
            },
            ShellCommand::RefreshApps,
            ShellCommand::SetVolume { volume: 0.8 },
            ShellCommand::ToggleMute,
            ShellCommand::ToggleNetwork { enabled: true },
            ShellCommand::DismissNotification { id: 12 },
            ShellCommand::ClearNotifications,
            ShellCommand::PowerAction {
                action: PowerAction::Suspend,
            },
            ShellCommand::SetThemeMode {
                mode: ThemeMode::Light,
            },
            ShellCommand::UpdateConfig {
                config: AnjuConfig::default(),
            },
        ];

        for cmd in commands {
            assert!(ALL_ANJU_CHANNELS.contains(&cmd.channel()));
            let json = serde_json::to_string(&cmd).expect("serialize shell command");
            let parsed: ShellCommand =
                serde_json::from_str(&json).expect("deserialize shell command");
            assert_eq!(cmd, parsed);
        }
    }

    #[test]
    fn compositor_event_all_variants_roundtrip() {
        let events = vec![
            CompositorEvent::WindowsChanged {
                windows: vec![WindowSnapshot {
                    id: WindowId(1),
                    texture_id: 101,
                    app_id: "org.gnome.Terminal".to_string(),
                    title: "Terminal".to_string(),
                    rect: WindowRect::new(40, 40, 800, 500),
                    state: WindowState::Normal,
                    decoration: DecorationMode::ServerSide,
                    workspace: 0,
                    focused: true,
                    is_xwayland: false,
                    icon_path: None,
                    min_size: None,
                    max_size: None,
                }],
            },
            CompositorEvent::PopupsChanged {
                popups: vec![PopupSnapshot {
                    id: 1,
                    parent_id: WindowId(1),
                    texture_id: 201,
                    rect: WindowRect::new(100, 100, 200, 160),
                }],
            },
            CompositorEvent::SnapPreviewChanged {
                preview: SnapPreviewState {
                    zone: SnapZone::RightHalf,
                    rect: Some(WindowRect::new(960, 0, 960, 1036)),
                },
            },
            CompositorEvent::WorkspacesChanged {
                snapshot: WorkspaceSnapshot::with_count(4),
            },
            CompositorEvent::ShellOverlayChanged {
                state: ShellOverlayState::default(),
            },
            CompositorEvent::AltTabStateChanged {
                state: AltTabState {
                    active: true,
                    window_ids: vec![WindowId(1)],
                    selected_index: 0,
                },
            },
            CompositorEvent::OutputChanged {
                output: OutputInfo::default(),
            },
            CompositorEvent::AppsChanged {
                apps: vec![DesktopAppEntry {
                    id: "firefox".to_string(),
                    name: "Firefox".to_string(),
                    generic_name: None,
                    comment: None,
                    icon_path: None,
                    icon_name: Some("firefox".to_string()),
                    exec: "firefox".to_string(),
                    categories: vec!["Network".to_string()],
                    terminal: false,
                }],
            },
            CompositorEvent::AudioChanged {
                audio: AudioState::default(),
            },
            CompositorEvent::NetworkChanged {
                network: NetworkState {
                    enabled: true,
                    connected: true,
                    kind: NetworkKind::Ethernet,
                    ssid: None,
                    device_name: Some("ens33".to_string()),
                    signal_strength: None,
                },
            },
            CompositorEvent::NotificationAdded {
                notification: NotificationItem {
                    id: 5,
                    app_name: "System".to_string(),
                    app_icon: None,
                    summary: "Ready".to_string(),
                    body: "Connected".to_string(),
                    urgency: NotificationUrgency::Low,
                    timestamp_ms: 1_765_000_000_000,
                },
            },
            CompositorEvent::NotificationClosed { id: 5 },
            CompositorEvent::ConfigChanged {
                config: AnjuConfig::default(),
            },
        ];

        for evt in events {
            assert!(ALL_ANJU_CHANNELS.contains(&evt.channel()));
            let json = serde_json::to_string(&evt).expect("serialize compositor event");
            let parsed: CompositorEvent =
                serde_json::from_str(&json).expect("deserialize compositor event");
            assert_eq!(evt, parsed);
        }
    }

    #[test]
    fn tagged_json_wire_format_matches_documentation() {
        let cmd = ShellCommand::FocusWindow {
            window_id: WindowId(7),
        };
        let value: serde_json::Value =
            serde_json::to_value(&cmd).expect("serialize command to json value");
        assert_eq!(value["type"], "focus_window");
        assert_eq!(value["window_id"], 7);

        let evt = CompositorEvent::NotificationClosed { id: 42 };
        let evt_val: serde_json::Value =
            serde_json::to_value(&evt).expect("serialize event to json value");
        assert_eq!(evt_val["type"], "notification_closed");
        assert_eq!(evt_val["id"], 42);
    }
}
