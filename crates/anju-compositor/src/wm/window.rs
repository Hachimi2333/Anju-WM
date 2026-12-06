//! Managed window metadata, decoration chrome geometry, and resize-edge hit-testing.

use anju_protocol::{
    DecorationMode, ResizeEdge, SnapZone, WindowId, WindowRect, WindowSize, WindowSnapshot,
    WindowState,
};

use crate::wm::{
    MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH, RESIZE_BORDER_THICKNESS, SSD_TITLEBAR_HEIGHT,
};

/// Compositor-managed state for a single Wayland (`xdg_toplevel`) or XWayland window.
#[derive(Debug, Clone)]
pub struct ManagedWindow {
    pub id: WindowId,
    pub texture_id: i64,
    pub app_id: String,
    pub title: String,
    /// Outer window frame rectangle in logical desktop pixels.
    pub rect: WindowRect,
    /// Saved normal-mode outer frame rectangle used when restoring from maximize/snap/fullscreen.
    pub restore_rect: WindowRect,
    pub state: WindowState,
    /// State remembered prior to minimization so restoring returns to normal/maximized cleanly.
    pub pre_minimize_state: WindowState,
    pub snap_zone: SnapZone,
    pub decoration: DecorationMode,
    pub workspace: usize,
    pub is_xwayland: bool,
    pub icon_path: Option<String>,
    /// Client-reported minimum content size (excluding SSD titlebar).
    pub min_size: Option<WindowSize>,
    /// Client-reported maximum content size (excluding SSD titlebar).
    pub max_size: Option<WindowSize>,
    pub mapped: bool,
}

impl ManagedWindow {
    /// Returns the active SSD titlebar height (`34px` for non-fullscreen `ServerSide` windows, `0` otherwise).
    #[must_use]
    pub const fn titlebar_height(&self) -> i32 {
        match (self.decoration, self.state) {
            (DecorationMode::ServerSide, WindowState::Fullscreen)
            | (DecorationMode::ClientSide, _) => 0,
            (DecorationMode::ServerSide, _) => SSD_TITLEBAR_HEIGHT,
        }
    }

    /// Returns the logical desktop rectangle occupied by the client surface content.
    #[must_use]
    pub fn content_rect(&self) -> WindowRect {
        let tb = self.titlebar_height();
        WindowRect::new(
            self.rect.x,
            self.rect.y + tb,
            self.rect.width.max(1),
            (self.rect.height - tb).max(1),
        )
    }

    /// Returns the logical desktop rectangle of the SSD titlebar, if one is active.
    #[must_use]
    pub fn titlebar_rect(&self) -> Option<WindowRect> {
        let tb = self.titlebar_height();
        if tb > 0 {
            Some(WindowRect::new(
                self.rect.x,
                self.rect.y,
                self.rect.width,
                tb,
            ))
        } else {
            None
        }
    }

    /// Minimum outer frame size accounting for client constraints and SSD titlebar chrome.
    #[must_use]
    pub fn effective_min_frame_size(&self) -> WindowSize {
        let tb = self.titlebar_height();
        match self.min_size {
            Some(client_min) => WindowSize::new(
                client_min.width.max(MIN_WINDOW_WIDTH),
                (client_min.height + tb).max(MIN_WINDOW_HEIGHT),
            ),
            None => WindowSize::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT),
        }
    }

    /// Maximum outer frame size accounting for client constraints and SSD titlebar chrome.
    #[must_use]
    pub fn effective_max_frame_size(&self) -> Option<WindowSize> {
        let client_max = self.max_size?;
        if client_max.width <= 0 && client_max.height <= 0 {
            return None;
        }
        let tb = self.titlebar_height();
        Some(WindowSize::new(
            if client_max.width > 0 {
                client_max.width
            } else {
                0
            },
            if client_max.height > 0 {
                client_max.height + tb
            } else {
                0
            },
        ))
    }

    /// Tests whether `(px, py)` falls on one of the 8 interactive resize borders of this window.
    ///
    /// Maximized, minimized, and fullscreen windows do not expose interactive resize borders.
    #[must_use]
    pub fn resize_edge_at(&self, px: f64, py: f64) -> Option<ResizeEdge> {
        if self.state != WindowState::Normal {
            return None;
        }

        let border = f64::from(RESIZE_BORDER_THICKNESS);
        let x0 = f64::from(self.rect.x);
        let y0 = f64::from(self.rect.y);
        let x1 = f64::from(self.rect.right());
        let y1 = f64::from(self.rect.bottom());

        // Allow a slight outer grab tolerance (`border`) around the window frame.
        if px < x0 - border || px > x1 + border || py < y0 - border || py > y1 + border {
            return None;
        }

        let on_left = px <= x0 + border;
        let on_right = px >= x1 - border;
        let on_top = py <= y0 + border;
        let on_bottom = py >= y1 - border;

        match (on_left, on_right, on_top, on_bottom) {
            (true, false, true, false) => Some(ResizeEdge::TopLeft),
            (false, true, true, false) => Some(ResizeEdge::TopRight),
            (true, false, false, true) => Some(ResizeEdge::BottomLeft),
            (false, true, false, true) => Some(ResizeEdge::BottomRight),
            (true, false, false, false) => Some(ResizeEdge::Left),
            (false, true, false, false) => Some(ResizeEdge::Right),
            (false, false, true, false) => Some(ResizeEdge::Top),
            (false, false, false, true) => Some(ResizeEdge::Bottom),
            _ => None,
        }
    }

    /// Converts this managed window into an immutable protocol [`WindowSnapshot`].
    #[must_use]
    pub fn to_snapshot(&self, focused: bool) -> WindowSnapshot {
        WindowSnapshot {
            id: self.id,
            texture_id: self.texture_id,
            app_id: self.app_id.clone(),
            title: self.title.clone(),
            rect: self.rect,
            state: self.state,
            decoration: self.decoration,
            workspace: self.workspace,
            focused,
            is_xwayland: self.is_xwayland,
            icon_path: self.icon_path.clone(),
            min_size: self.min_size,
            max_size: self.max_size,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_window(decoration: DecorationMode, state: WindowState) -> ManagedWindow {
        let rect = WindowRect::new(100, 80, 800, 600);
        ManagedWindow {
            id: WindowId(1),
            texture_id: 1001,
            app_id: "org.gnome.Terminal".to_string(),
            title: "Terminal".to_string(),
            rect,
            restore_rect: rect,
            state,
            pre_minimize_state: WindowState::Normal,
            snap_zone: SnapZone::None,
            decoration,
            workspace: 0,
            is_xwayland: false,
            icon_path: None,
            min_size: None,
            max_size: None,
            mapped: true,
        }
    }

    #[test]
    fn ssd_vs_csd_content_and_titlebar_geometry() {
        let ssd = sample_window(DecorationMode::ServerSide, WindowState::Normal);
        assert_eq!(ssd.titlebar_height(), 34);
        assert_eq!(ssd.titlebar_rect(), Some(WindowRect::new(100, 80, 800, 34)));
        assert_eq!(ssd.content_rect(), WindowRect::new(100, 114, 800, 566));

        let csd = sample_window(DecorationMode::ClientSide, WindowState::Normal);
        assert_eq!(csd.titlebar_height(), 0);
        assert_eq!(csd.titlebar_rect(), None);
        assert_eq!(csd.content_rect(), WindowRect::new(100, 80, 800, 600));

        let fullscreen = sample_window(DecorationMode::ServerSide, WindowState::Fullscreen);
        assert_eq!(fullscreen.titlebar_height(), 0);
        assert_eq!(
            fullscreen.content_rect(),
            WindowRect::new(100, 80, 800, 600)
        );
    }

    #[test]
    fn resize_edge_hit_testing_covers_all_eight_edges() {
        let win = sample_window(DecorationMode::ServerSide, WindowState::Normal);
        assert_eq!(win.resize_edge_at(101.0, 81.0), Some(ResizeEdge::TopLeft));
        assert_eq!(win.resize_edge_at(899.0, 81.0), Some(ResizeEdge::TopRight));
        assert_eq!(
            win.resize_edge_at(101.0, 679.0),
            Some(ResizeEdge::BottomLeft)
        );
        assert_eq!(
            win.resize_edge_at(899.0, 679.0),
            Some(ResizeEdge::BottomRight)
        );
        assert_eq!(win.resize_edge_at(500.0, 82.0), Some(ResizeEdge::Top));
        assert_eq!(win.resize_edge_at(500.0, 678.0), Some(ResizeEdge::Bottom));
        assert_eq!(win.resize_edge_at(102.0, 300.0), Some(ResizeEdge::Left));
        assert_eq!(win.resize_edge_at(898.0, 300.0), Some(ResizeEdge::Right));
        assert_eq!(win.resize_edge_at(500.0, 300.0), None);

        let maxed = sample_window(DecorationMode::ServerSide, WindowState::Maximized);
        assert_eq!(maxed.resize_edge_at(101.0, 81.0), None);
    }
}
