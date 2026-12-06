//! Deterministic pointer hit-testing and native-rate interactive move/resize grabs.

use anju_flutter::PointerButtons;
use anju_protocol::{
    ResizeEdge, ShellOverlayState, SnapPreviewState, SnapZone, WindowId, WindowRect, WindowState,
};

use crate::wm::snap::{
    apply_resize, compute_unsnap_rect, detect_snap_zone, snap_preview, work_area,
};
use crate::wm::{WindowManager, TASKBAR_HEIGHT};

/// Tracked client popup (`xdg_popup` or X11 override-redirect) for hit-testing and snapshots.
#[derive(Debug, Clone)]
pub struct PopupEntry {
    pub id: u64,
    pub parent_id: WindowId,
    pub texture_id: i64,
    pub rect: WindowRect,
}

/// Deterministic hit-test classification for a logical pointer coordinate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HitTarget {
    /// Active full-screen or side-panel shell overlay (Start Screen, Action Center, Task View, Alt+Tab).
    ShellOverlay,
    /// 44px bottom Windows-style taskbar.
    Taskbar,
    /// Active transient client popup (`xdg_popup` or X11 override-redirect).
    Popup {
        popup_id: u64,
        parent_id: WindowId,
        surface_x: f64,
        surface_y: f64,
    },
    /// 8-edge interactive resize border around a floating window.
    ResizeBorder {
        window_id: WindowId,
        edge: ResizeEdge,
    },
    /// 34px server-side decoration titlebar (handled by Flutter chrome & compositor move grab).
    Titlebar { window_id: WindowId },
    /// Client Wayland/XWayland surface content area.
    ClientContent {
        window_id: WindowId,
        surface_x: f64,
        surface_y: f64,
    },
    /// Empty desktop wallpaper canvas.
    Desktop,
}

/// Active native-rate pointer grab for moving or 8-edge resizing a window.
#[derive(Debug, Clone)]
pub enum InteractiveGrab {
    Move {
        window_id: WindowId,
        pointer_start_x: f64,
        pointer_start_y: f64,
        window_start_rect: WindowRect,
        started_docked: bool,
        restore_rect: WindowRect,
        unsnapped: bool,
        last_snap_zone: SnapZone,
    },
    Resize {
        window_id: WindowId,
        edge: ResizeEdge,
        pointer_start_x: f64,
        pointer_start_y: f64,
        window_start_rect: WindowRect,
    },
}

/// Result produced when updating an active interactive move or resize grab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrabUpdate {
    pub window_id: WindowId,
    pub new_rect: WindowRect,
    pub snap_preview: Option<SnapPreviewState>,
}

/// Pointer location, pressed buttons, and active interactive grab state.
#[derive(Debug, Default)]
pub struct InputRouter {
    pub pointer_x: f64,
    pub pointer_y: f64,
    pub buttons: PointerButtons,
    pub flutter_pointer_added: bool,
    /// Tracks whether the current pointer button press is captured by a client surface.
    pub pointer_captured_by_client: Option<WindowId>,
    pub grab: Option<InteractiveGrab>,
}

impl InputRouter {
    /// Creates a new input router positioned near the center of the display.
    #[must_use]
    pub fn new(output_width: i32, output_height: i32) -> Self {
        Self {
            pointer_x: f64::from(output_width) / 2.0,
            pointer_y: f64::from(output_height) / 2.0,
            buttons: PointerButtons::NONE,
            flutter_pointer_added: false,
            pointer_captured_by_client: None,
            grab: None,
        }
    }

    /// Performs deterministic layered hit-testing at `(px, py)` in logical desktop pixels.
    ///
    /// Priority order:
    /// 1. Active shell overlays (Start Screen, Action Center, Task View, Alt+Tab)
    /// 2. Bottom 44px Taskbar (unless a fullscreen window covers it)
    /// 3. Active `xdg_popup`s / X11 override-redirect overlays
    /// 4. Visible windows top-to-bottom: 8-edge resize border -> SSD titlebar -> client content
    /// 5. Desktop wallpaper
    #[must_use]
    pub fn hit_test(
        px: f64,
        py: f64,
        wm: &WindowManager,
        overlays: ShellOverlayState,
        popups: &[PopupEntry],
    ) -> HitTarget {
        if overlays.start_screen_open
            || overlays.action_center_open
            || overlays.task_view_open
            || wm.alt_tab_state().active
        {
            return HitTarget::ShellOverlay;
        }

        let (_, output_h) = wm.output_size();
        let has_fullscreen = wm
            .visible_windows_top_to_bottom()
            .first()
            .is_some_and(|w| w.state == WindowState::Fullscreen);

        if !has_fullscreen && py >= f64::from(output_h - TASKBAR_HEIGHT) {
            return HitTarget::Taskbar;
        }

        // Check popups top-to-bottom (most recently created last).
        for popup in popups.iter().rev() {
            if popup.rect.contains(px, py) {
                return HitTarget::Popup {
                    popup_id: popup.id,
                    parent_id: popup.parent_id,
                    surface_x: px - f64::from(popup.rect.x),
                    surface_y: py - f64::from(popup.rect.y),
                };
            }
        }

        for win in wm.visible_windows_top_to_bottom() {
            if let Some(edge) = win.resize_edge_at(px, py) {
                return HitTarget::ResizeBorder {
                    window_id: win.id,
                    edge,
                };
            }

            if let Some(tb) = win.titlebar_rect() {
                if tb.contains(px, py) {
                    return HitTarget::Titlebar { window_id: win.id };
                }
            }

            let content = win.content_rect();
            if content.contains(px, py) {
                return HitTarget::ClientContent {
                    window_id: win.id,
                    surface_x: px - f64::from(content.x),
                    surface_y: py - f64::from(content.y),
                };
            }
        }

        HitTarget::Desktop
    }

    /// Starts an interactive window move grab at `(pointer_x, pointer_y)`.
    pub fn begin_move(
        &mut self,
        wm: &mut WindowManager,
        window_id: WindowId,
        pointer_x: f64,
        pointer_y: f64,
    ) -> bool {
        let Some(win) = wm.window(window_id) else {
            return false;
        };
        let started_docked = win.state == WindowState::Maximized || win.snap_zone != SnapZone::None;
        let window_start_rect = win.rect;
        let restore_rect = win.restore_rect;
        wm.focus_window(window_id);

        self.grab = Some(InteractiveGrab::Move {
            window_id,
            pointer_start_x: pointer_x,
            pointer_start_y: pointer_y,
            window_start_rect,
            started_docked,
            restore_rect,
            unsnapped: false,
            last_snap_zone: SnapZone::None,
        });
        true
    }

    /// Starts an interactive 8-edge window resize grab at `(pointer_x, pointer_y)`.
    pub fn begin_resize(
        &mut self,
        wm: &mut WindowManager,
        window_id: WindowId,
        edge: ResizeEdge,
        pointer_x: f64,
        pointer_y: f64,
    ) -> bool {
        let Some(win) = wm.window(window_id) else {
            return false;
        };
        if win.state == WindowState::Maximized || win.state == WindowState::Fullscreen {
            return false;
        }
        let window_start_rect = win.rect;
        wm.focus_window(window_id);

        self.grab = Some(InteractiveGrab::Resize {
            window_id,
            edge,
            pointer_start_x: pointer_x,
            pointer_start_y: pointer_y,
            window_start_rect,
        });
        true
    }

    /// Advances an active move or resize grab with the latest logical pointer coordinates.
    pub fn update_grab(
        &mut self,
        wm: &mut WindowManager,
        pointer_x: f64,
        pointer_y: f64,
    ) -> Option<GrabUpdate> {
        let (out_w, out_h) = wm.output_size();
        let work = work_area(out_w, out_h);

        match self.grab.as_mut()? {
            InteractiveGrab::Move {
                window_id,
                pointer_start_x,
                pointer_start_y,
                window_start_rect,
                started_docked,
                restore_rect,
                unsnapped,
                last_snap_zone,
            } => {
                let win_id = *window_id;
                let dx = pointer_x - *pointer_start_x;
                let dy = pointer_y - *pointer_start_y;

                // Dragging a maximized/snapped window >8px un-snaps it cleanly under the cursor.
                if *started_docked && !*unsnapped {
                    if dx.hypot(dy) < 8.0 {
                        return None;
                    }
                    let restored = compute_unsnap_rect(
                        *restore_rect,
                        pointer_x,
                        pointer_y,
                        *window_start_rect,
                        out_w,
                        out_h,
                    );
                    *window_start_rect = restored;
                    *pointer_start_x = pointer_x;
                    *pointer_start_y = pointer_y;
                    *unsnapped = true;
                }

                let new_dx = (pointer_x - *pointer_start_x).round() as i32;
                let new_dy = (pointer_y - *pointer_start_y).round() as i32;
                let new_rect = WindowRect::new(
                    window_start_rect.x + new_dx,
                    (window_start_rect.y + new_dy).clamp(work.y, work.bottom() - 36),
                    window_start_rect.width,
                    window_start_rect.height,
                );
                wm.set_window_rect(win_id, new_rect);

                let zone = detect_snap_zone(pointer_x, pointer_y, out_w, out_h);
                let preview = if zone != *last_snap_zone {
                    *last_snap_zone = zone;
                    Some(snap_preview(zone, out_w, out_h))
                } else {
                    None
                };

                Some(GrabUpdate {
                    window_id: win_id,
                    new_rect,
                    snap_preview: preview,
                })
            }
            InteractiveGrab::Resize {
                window_id,
                edge,
                pointer_start_x,
                pointer_start_y,
                window_start_rect,
            } => {
                let win_id = *window_id;
                let win = wm.window(win_id)?;
                let min_size = win.effective_min_frame_size();
                let max_size = win.effective_max_frame_size();
                let dx = (pointer_x - *pointer_start_x).round() as i32;
                let dy = (pointer_y - *pointer_start_y).round() as i32;
                let new_rect =
                    apply_resize(*window_start_rect, *edge, dx, dy, min_size, max_size, work);
                wm.set_window_rect(win_id, new_rect);

                Some(GrabUpdate {
                    window_id: win_id,
                    new_rect,
                    snap_preview: None,
                })
            }
        }
    }

    /// Commits and ends the active interactive grab, applying Aero Snap if a move ended on a snap edge.
    ///
    /// Returns `(window_id, cleared_snap_preview)` if a grab was active.
    pub fn end_grab(&mut self, wm: &mut WindowManager) -> Option<(WindowId, bool)> {
        let grab = self.grab.take()?;
        match grab {
            InteractiveGrab::Move {
                window_id,
                last_snap_zone,
                ..
            } => {
                if last_snap_zone != SnapZone::None {
                    wm.snap_window(window_id, last_snap_zone);
                    Some((window_id, true))
                } else {
                    Some((window_id, false))
                }
            }
            InteractiveGrab::Resize { window_id, .. } => Some((window_id, false)),
        }
    }
}

#[cfg(test)]
mod tests {
    use anju_protocol::DecorationMode;

    use super::*;
    use crate::wm::stack::NewWindowSpec;

    fn add_test_window(
        wm: &mut WindowManager,
        decoration: DecorationMode,
        rect: WindowRect,
    ) -> WindowId {
        let (id, _) = wm.add_window(NewWindowSpec {
            app_id: "test".to_string(),
            title: "Test".to_string(),
            decoration,
            is_xwayland: false,
            icon_path: None,
            initial_size: None,
            min_size: None,
            max_size: None,
        });
        wm.set_window_rect(id, rect);
        id
    }

    #[test]
    fn hit_test_respects_layer_priority() {
        let mut wm = WindowManager::new(1920, 1080, 4);
        let ssd_id = add_test_window(
            &mut wm,
            DecorationMode::ServerSide,
            WindowRect::new(100, 100, 800, 600),
        );
        let popups = vec![PopupEntry {
            id: 5,
            parent_id: ssd_id,
            texture_id: 2005,
            rect: WindowRect::new(200, 200, 180, 120),
        }];
        let none_overlay = ShellOverlayState::default();

        // 1. Active overlay beats everything.
        let start_open = ShellOverlayState {
            start_screen_open: true,
            ..Default::default()
        };
        assert_eq!(
            InputRouter::hit_test(250.0, 250.0, &wm, start_open, &popups),
            HitTarget::ShellOverlay
        );

        // 2. Taskbar beats desktop.
        assert_eq!(
            InputRouter::hit_test(100.0, 1060.0, &wm, none_overlay, &popups),
            HitTarget::Taskbar
        );

        // 3. Popup beats underlying window content.
        assert_eq!(
            InputRouter::hit_test(250.0, 250.0, &wm, none_overlay, &popups),
            HitTarget::Popup {
                popup_id: 5,
                parent_id: ssd_id,
                surface_x: 50.0,
                surface_y: 50.0,
            }
        );

        // 4. Resize border beats titlebar/content.
        assert_eq!(
            InputRouter::hit_test(101.0, 101.0, &wm, none_overlay, &[]),
            HitTarget::ResizeBorder {
                window_id: ssd_id,
                edge: ResizeEdge::TopLeft,
            }
        );

        // 5. SSD Titlebar region routes to Flutter chrome.
        assert_eq!(
            InputRouter::hit_test(300.0, 118.0, &wm, none_overlay, &[]),
            HitTarget::Titlebar { window_id: ssd_id }
        );

        // 6. Client content translates relative to (x, y + 34).
        assert_eq!(
            InputRouter::hit_test(300.0, 200.0, &wm, none_overlay, &[]),
            HitTarget::ClientContent {
                window_id: ssd_id,
                surface_x: 200.0,
                surface_y: 66.0,
            }
        );

        // 7. Empty area returns Desktop.
        assert_eq!(
            InputRouter::hit_test(1500.0, 300.0, &wm, none_overlay, &[]),
            HitTarget::Desktop
        );
    }

    #[test]
    fn move_grab_unsnaps_maximized_window_and_snaps_on_release() {
        let mut wm = WindowManager::new(1920, 1080, 4);
        let id = add_test_window(
            &mut wm,
            DecorationMode::ServerSide,
            WindowRect::new(200, 150, 800, 600),
        );
        wm.maximize_window(id);

        let mut router = InputRouter::new(1920, 1080);
        assert!(router.begin_move(&mut wm, id, 960.0, 16.0));

        // Dragging past left edge triggers LeftHalf snap preview.
        let update = router
            .update_grab(&mut wm, 4.0, 300.0)
            .expect("unsnap + move update");
        assert_eq!(update.new_rect.width, 800);
        assert_eq!(
            update.snap_preview.as_ref().map(|p| p.zone),
            Some(SnapZone::LeftHalf)
        );

        // Releasing commits LeftHalf snap!
        assert_eq!(router.end_grab(&mut wm), Some((id, true)));
        assert_eq!(
            wm.window(id).expect("window").rect,
            WindowRect::new(0, 0, 960, 1036)
        );
    }
}
