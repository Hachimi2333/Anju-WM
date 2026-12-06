//! Window geometry, state, decoration mode, and external texture snapshots.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Stable compositor-assigned identifier for a managed top-level window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WindowId(pub u64);

impl WindowId {
    /// Returns the raw numeric identifier.
    #[must_use]
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

impl fmt::Display for WindowId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Logical pixel dimensions for window size constraints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct WindowSize {
    pub width: i32,
    pub height: i32,
}

impl WindowSize {
    /// Creates a new logical size.
    #[must_use]
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// Axis-aligned rectangle in logical desktop pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct WindowRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl WindowRect {
    /// Creates a new rectangle from logical origin and dimensions.
    #[must_use]
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns the right edge (`x + width`).
    #[must_use]
    pub const fn right(self) -> i32 {
        self.x + self.width
    }

    /// Returns the bottom edge (`y + height`).
    #[must_use]
    pub const fn bottom(self) -> i32 {
        self.y + self.height
    }

    /// Returns whether the logical point `(px, py)` lies inside this rectangle.
    #[must_use]
    pub fn contains(self, px: f64, py: f64) -> bool {
        let x0 = f64::from(self.x);
        let y0 = f64::from(self.y);
        let x1 = f64::from(self.right());
        let y1 = f64::from(self.bottom());
        px >= x0 && px < x1 && py >= y0 && py < y1
    }

    /// Returns `true` when either dimension is non-positive.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }
}

/// Stacking lifecycle state of a managed top-level window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowState {
    #[default]
    Normal,
    Maximized,
    Minimized,
    Fullscreen,
}

/// Active decoration ownership negotiated for a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecorationMode {
    #[default]
    ServerSide,
    ClientSide,
}

/// Aero Snap docking targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapZone {
    #[default]
    None,
    LeftHalf,
    RightHalf,
    Maximize,
}

/// Directional edge or corner for interactive window resizing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResizeEdge {
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Immutable snapshot of a managed top-level window sent to the Flutter shell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowSnapshot {
    pub id: WindowId,
    pub texture_id: i64,
    pub app_id: String,
    pub title: String,
    pub rect: WindowRect,
    pub state: WindowState,
    pub decoration: DecorationMode,
    pub workspace: usize,
    pub focused: bool,
    #[serde(default)]
    pub is_xwayland: bool,
    #[serde(default)]
    pub icon_path: Option<String>,
    #[serde(default)]
    pub min_size: Option<WindowSize>,
    #[serde(default)]
    pub max_size: Option<WindowSize>,
}

/// Immutable snapshot of a transient client popup (`xdg_popup` or X11 override-redirect).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PopupSnapshot {
    pub id: u64,
    pub parent_id: WindowId,
    pub texture_id: i64,
    pub rect: WindowRect,
}

/// Active Aero Snap target preview geometry pushed during interactive window drags.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SnapPreviewState {
    pub zone: SnapZone,
    #[serde(default)]
    pub rect: Option<WindowRect>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_rect_contains_and_edges() {
        let rect = WindowRect::new(100, 50, 800, 600);
        assert_eq!(rect.right(), 900);
        assert_eq!(rect.bottom(), 650);
        assert!(rect.contains(100.0, 50.0));
        assert!(rect.contains(899.9, 649.9));
        assert!(!rect.contains(900.0, 50.0));
        assert!(!rect.contains(99.9, 50.0));
        assert!(!rect.is_empty());
        assert!(WindowRect::new(0, 0, 0, 100).is_empty());
    }

    #[test]
    fn window_snapshot_roundtrip() {
        let snapshot = WindowSnapshot {
            id: WindowId(42),
            texture_id: 1001,
            app_id: "org.gnome.Terminal".to_string(),
            title: "user@debian".to_string(),
            rect: WindowRect::new(120, 80, 960, 640),
            state: WindowState::Normal,
            decoration: DecorationMode::ServerSide,
            workspace: 0,
            focused: true,
            is_xwayland: false,
            icon_path: Some("/usr/share/icons/hicolor/scalable/apps/org.gnome.Terminal.svg".into()),
            min_size: Some(WindowSize::new(320, 200)),
            max_size: None,
        };

        let encoded = serde_json::to_string(&snapshot).expect("serialize window snapshot");
        let decoded: WindowSnapshot =
            serde_json::from_str(&encoded).expect("deserialize window snapshot");
        assert_eq!(snapshot, decoded);
    }

    #[test]
    fn popup_snapshot_roundtrip() {
        let popup = PopupSnapshot {
            id: 7,
            parent_id: WindowId(42),
            texture_id: 2007,
            rect: WindowRect::new(140, 120, 220, 180),
        };
        let encoded = serde_json::to_string(&popup).expect("serialize popup");
        let decoded: PopupSnapshot = serde_json::from_str(&encoded).expect("deserialize popup");
        assert_eq!(popup, decoded);
    }
}
