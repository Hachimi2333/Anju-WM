//! Shared protocol types, platform channel payloads, and configuration schema
//! shared across the `anju-wm` compositor, Flutter embedder, and Linux services.

pub mod apps;
pub mod channel;
pub mod config;
pub mod system;
pub mod window;
pub mod workspace;

pub use apps::{DesktopAppEntry, StartTileGroup, StartTileItem, TileSize};
pub use channel::{
    CompositorEvent, ShellCommand, ALL_ANJU_CHANNELS, CHANNEL_APPS, CHANNEL_CONFIG, CHANNEL_INPUT,
    CHANNEL_SHELL, CHANNEL_SYSTEM, CHANNEL_WINDOWS,
};
pub use config::{AnjuConfig, TaskbarItemStyle};
pub use system::{
    AltTabState, AudioState, NetworkKind, NetworkState, NotificationItem, NotificationUrgency,
    OutputInfo, PowerAction, ShellOverlayState, ThemeMode,
};
pub use window::{
    DecorationMode, PopupSnapshot, ResizeEdge, SnapPreviewState, SnapZone, WindowId, WindowRect,
    WindowSize, WindowSnapshot, WindowState,
};
pub use workspace::{WorkspaceInfo, WorkspaceSnapshot};
