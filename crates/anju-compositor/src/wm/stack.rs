//! Stacking window manager state: Z-order, focus history, workspaces, Aero Snap, and Alt+Tab.

use std::collections::HashMap;

use anju_protocol::{
    AltTabState, DecorationMode, SnapZone, WindowId, WindowRect, WindowSize, WindowSnapshot,
    WindowState, WorkspaceInfo, WorkspaceSnapshot,
};

use crate::wm::snap::{snap_rect, work_area};
use crate::wm::window::ManagedWindow;
use crate::wm::{
    DEFAULT_WINDOW_HEIGHT, DEFAULT_WINDOW_WIDTH, DEFAULT_WORKSPACE_COUNT, MIN_WINDOW_HEIGHT,
    MIN_WINDOW_WIDTH,
};

/// Directional keyboard shortcut action (`Super+Left/Right/Up/Down`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapDirection {
    Left,
    Right,
    Up,
    Down,
}

/// Parameters for registering a newly created top-level window.
#[derive(Debug, Clone)]
pub struct NewWindowSpec {
    pub app_id: String,
    pub title: String,
    pub decoration: DecorationMode,
    pub is_xwayland: bool,
    pub icon_path: Option<String>,
    pub initial_size: Option<WindowSize>,
    pub min_size: Option<WindowSize>,
    pub max_size: Option<WindowSize>,
}

/// Pure, single-threaded stacking window manager core.
#[derive(Debug)]
pub struct WindowManager {
    windows: HashMap<WindowId, ManagedWindow>,
    /// Bottom-to-top Z-order of all managed windows.
    z_order: Vec<WindowId>,
    /// Most-recently-focused history (back = most recent).
    focus_history: Vec<WindowId>,
    focused: Option<WindowId>,
    active_workspace: usize,
    workspace_count: usize,
    output_width: i32,
    output_height: i32,
    next_window_id: u64,
    next_texture_id: i64,
    cascade_index: i32,
    show_desktop_hidden: Vec<WindowId>,
    alt_tab: AltTabState,
}

impl WindowManager {
    /// Creates a new stacking window manager for an initial display output size.
    #[must_use]
    pub fn new(output_width: i32, output_height: i32, workspace_count: usize) -> Self {
        Self {
            windows: HashMap::new(),
            z_order: Vec::new(),
            focus_history: Vec::new(),
            focused: None,
            active_workspace: 0,
            workspace_count: workspace_count.max(1),
            output_width: output_width.max(320),
            output_height: output_height.max(240),
            next_window_id: 1,
            next_texture_id: 1000,
            cascade_index: 0,
            show_desktop_hidden: Vec::new(),
            alt_tab: AltTabState::default(),
        }
    }

    /// Allocates a unique texture ID for popups or auxiliary surfaces.
    pub fn allocate_texture_id(&mut self) -> i64 {
        let id = self.next_texture_id;
        self.next_texture_id += 1;
        id
    }

    /// Registers a new managed window on the active workspace, returning its ID and texture ID.
    pub fn add_window(&mut self, spec: NewWindowSpec) -> (WindowId, i64) {
        let id = WindowId(self.next_window_id);
        self.next_window_id += 1;
        let texture_id = self.allocate_texture_id();

        let rect = self.compute_initial_rect(spec.decoration, spec.initial_size);
        let window = ManagedWindow {
            id,
            texture_id,
            app_id: spec.app_id,
            title: spec.title,
            rect,
            restore_rect: rect,
            state: WindowState::Normal,
            pre_minimize_state: WindowState::Normal,
            snap_zone: SnapZone::None,
            decoration: spec.decoration,
            workspace: self.active_workspace,
            is_xwayland: spec.is_xwayland,
            icon_path: spec.icon_path,
            min_size: spec.min_size,
            max_size: spec.max_size,
            mapped: true,
        };

        self.windows.insert(id, window);
        self.z_order.push(id);
        self.show_desktop_hidden.clear();
        self.focus_window(id);
        (id, texture_id)
    }

    /// Removes a window from management and restores focus to the next top visible window.
    pub fn remove_window(&mut self, id: WindowId) -> Option<ManagedWindow> {
        let removed = self.windows.remove(&id)?;
        self.z_order.retain(|&w| w != id);
        self.focus_history.retain(|&w| w != id);
        self.show_desktop_hidden.retain(|&w| w != id);

        if self.alt_tab.active {
            self.alt_tab.window_ids.retain(|&w| w != id);
            if self.alt_tab.window_ids.is_empty() {
                self.alt_tab = AltTabState::default();
            } else if self.alt_tab.selected_index >= self.alt_tab.window_ids.len() {
                self.alt_tab.selected_index = 0;
            }
        }

        if self.focused == Some(id) {
            self.focused = self.top_focusable_on_workspace(self.active_workspace);
        }

        Some(removed)
    }

    /// Returns an immutable reference to a window by ID.
    #[must_use]
    pub fn window(&self, id: WindowId) -> Option<&ManagedWindow> {
        self.windows.get(&id)
    }

    /// Returns a mutable reference to a window by ID.
    pub fn window_mut(&mut self, id: WindowId) -> Option<&mut ManagedWindow> {
        self.windows.get_mut(&id)
    }

    /// Returns the currently focused window ID, if any.
    #[must_use]
    pub const fn focused_window(&self) -> Option<WindowId> {
        self.focused
    }

    /// Returns the currently active 0-based workspace index.
    #[cfg(test)]
    #[must_use]
    pub const fn active_workspace(&self) -> usize {
        self.active_workspace
    }

    /// Returns the current display output dimensions in logical pixels.
    #[must_use]
    pub const fn output_size(&self) -> (i32, i32) {
        (self.output_width, self.output_height)
    }

    /// Returns the current Alt+Tab switcher state.
    #[must_use]
    pub fn alt_tab_state(&self) -> &AltTabState {
        &self.alt_tab
    }

    /// Focuses, raises, un-minimizes, and switches workspace if needed for `id`.
    pub fn focus_window(&mut self, id: WindowId) -> bool {
        let Some(win) = self.windows.get_mut(&id) else {
            return false;
        };

        if win.workspace != self.active_workspace {
            self.active_workspace = win.workspace;
        }
        if win.state == WindowState::Minimized {
            win.state = match win.pre_minimize_state {
                WindowState::Minimized => WindowState::Normal,
                other => other,
            };
        }

        self.raise_to_top(id);
        self.focus_history.retain(|&w| w != id);
        self.focus_history.push(id);
        self.focused = Some(id);
        self.show_desktop_hidden.clear();
        true
    }

    /// Clears keyboard focus (e.g., when clicking empty desktop or opening Start Screen).
    pub fn clear_focus(&mut self) {
        self.focused = None;
    }

    /// Minimizes `id` into the taskbar and transfers focus to the next top window.
    pub fn minimize_window(&mut self, id: WindowId) -> bool {
        let Some(win) = self.windows.get_mut(&id) else {
            return false;
        };
        if win.state == WindowState::Minimized {
            return false;
        }
        win.pre_minimize_state = win.state;
        win.state = WindowState::Minimized;

        if self.focused == Some(id) {
            self.focused = self.top_focusable_on_workspace(self.active_workspace);
        }
        true
    }

    /// Maximizes `id` to fill the usable work area (excluding the 44px bottom taskbar).
    pub fn maximize_window(&mut self, id: WindowId) -> bool {
        let target = work_area(self.output_width, self.output_height);
        let Some(win) = self.windows.get_mut(&id) else {
            return false;
        };

        if win.state == WindowState::Normal && win.snap_zone == SnapZone::None {
            win.restore_rect = win.rect;
        }
        win.rect = target;
        win.state = WindowState::Maximized;
        win.snap_zone = SnapZone::Maximize;
        self.focus_window(id);
        true
    }

    /// Restores a maximized, snapped, fullscreen, or minimized window to its normal geometry.
    pub fn restore_window(&mut self, id: WindowId) -> bool {
        let work = work_area(self.output_width, self.output_height);
        let Some(win) = self.windows.get_mut(&id) else {
            return false;
        };

        if win.state == WindowState::Minimized {
            let previous = match win.pre_minimize_state {
                WindowState::Minimized => WindowState::Normal,
                other => other,
            };
            win.state = previous;
            if previous == WindowState::Maximized {
                win.rect = work;
            } else if previous == WindowState::Fullscreen {
                win.rect = WindowRect::new(0, 0, self.output_width, self.output_height);
            }
            self.focus_window(id);
            return true;
        }

        win.state = WindowState::Normal;
        win.snap_zone = SnapZone::None;
        win.rect = clamp_rect_to_work(win.restore_rect, work);
        self.focus_window(id);
        true
    }

    /// Enters or leaves full-screen mode (covering the entire display including taskbar).
    pub fn set_fullscreen(&mut self, id: WindowId, fullscreen: bool) -> bool {
        let Some(win) = self.windows.get_mut(&id) else {
            return false;
        };

        if fullscreen {
            if win.state == WindowState::Normal && win.snap_zone == SnapZone::None {
                win.restore_rect = win.rect;
            }
            win.state = WindowState::Fullscreen;
            win.rect = WindowRect::new(0, 0, self.output_width, self.output_height);
            self.focus_window(id);
            true
        } else if win.state == WindowState::Fullscreen {
            self.restore_window(id)
        } else {
            false
        }
    }

    /// Snaps `id` into the requested Aero Snap zone (`LeftHalf`, `RightHalf`, `Maximize`, `None`).
    pub fn snap_window(&mut self, id: WindowId, zone: SnapZone) -> bool {
        match zone {
            SnapZone::None => self.restore_window(id),
            SnapZone::Maximize => self.maximize_window(id),
            SnapZone::LeftHalf | SnapZone::RightHalf => {
                let Some(target) = snap_rect(zone, self.output_width, self.output_height) else {
                    return false;
                };
                let Some(win) = self.windows.get_mut(&id) else {
                    return false;
                };
                if win.state == WindowState::Normal && win.snap_zone == SnapZone::None {
                    win.restore_rect = win.rect;
                }
                win.state = WindowState::Normal;
                win.snap_zone = zone;
                win.rect = target;
                self.focus_window(id);
                true
            }
        }
    }

    /// Handles Windows-style `Super+Left/Right/Up/Down` keyboard snapping on the focused window.
    pub fn handle_directional_snap(&mut self, id: WindowId, direction: SnapDirection) -> bool {
        let Some((state, zone)) = self.windows.get(&id).map(|w| (w.state, w.snap_zone)) else {
            return false;
        };

        match direction {
            SnapDirection::Left => {
                if zone == SnapZone::RightHalf {
                    self.restore_window(id)
                } else {
                    self.snap_window(id, SnapZone::LeftHalf)
                }
            }
            SnapDirection::Right => {
                if zone == SnapZone::LeftHalf {
                    self.restore_window(id)
                } else {
                    self.snap_window(id, SnapZone::RightHalf)
                }
            }
            SnapDirection::Up => self.maximize_window(id),
            SnapDirection::Down => {
                if state == WindowState::Maximized || zone != SnapZone::None {
                    self.restore_window(id)
                } else {
                    self.minimize_window(id)
                }
            }
        }
    }

    /// Explicitly updates a floating window's outer frame geometry (e.g., interactive drag/resize).
    pub fn set_window_rect(&mut self, id: WindowId, rect: WindowRect) -> bool {
        let Some(win) = self.windows.get_mut(&id) else {
            return false;
        };
        let clamped = WindowRect::new(
            rect.x,
            rect.y,
            rect.width.max(MIN_WINDOW_WIDTH),
            rect.height.max(MIN_WINDOW_HEIGHT),
        );
        win.rect = clamped;
        win.state = WindowState::Normal;
        win.snap_zone = SnapZone::None;
        win.restore_rect = clamped;
        true
    }

    /// Moves `id` to another 0-based workspace, updating focus if it left the active workspace.
    pub fn move_window_to_workspace(&mut self, id: WindowId, workspace: usize) -> bool {
        if workspace >= self.workspace_count {
            return false;
        }
        let Some(win) = self.windows.get_mut(&id) else {
            return false;
        };
        if win.workspace == workspace {
            return false;
        }
        win.workspace = workspace;
        if self.focused == Some(id) && workspace != self.active_workspace {
            self.focused = self.top_focusable_on_workspace(self.active_workspace);
        }
        true
    }

    /// Switches the active virtual desktop and focuses its most recently active visible window.
    pub fn switch_workspace(&mut self, index: usize) -> bool {
        if index >= self.workspace_count || index == self.active_workspace {
            return false;
        }
        self.active_workspace = index;
        self.show_desktop_hidden.clear();
        self.cancel_alt_tab();
        self.focused = self.top_focusable_on_workspace(index);
        true
    }

    /// Steps left (`-1`) or right (`+1`) across virtual desktops without wrapping past bounds.
    pub fn step_workspace(&mut self, delta: isize) -> bool {
        let target = self.active_workspace as isize + delta;
        if target < 0 || target as usize >= self.workspace_count {
            return false;
        }
        self.switch_workspace(target as usize)
    }

    /// Toggles Windows-style Show Desktop (`Super+D`) on the active workspace.
    pub fn toggle_show_desktop(&mut self) -> bool {
        if !self.show_desktop_hidden.is_empty() {
            let to_restore = std::mem::take(&mut self.show_desktop_hidden);
            let mut restored_any = false;
            for id in to_restore {
                if let Some(win) = self.windows.get_mut(&id) {
                    if win.workspace == self.active_workspace && win.state == WindowState::Minimized
                    {
                        win.state = match win.pre_minimize_state {
                            WindowState::Minimized => WindowState::Normal,
                            other => other,
                        };
                        restored_any = true;
                    }
                }
            }
            self.focused = self.top_focusable_on_workspace(self.active_workspace);
            return restored_any;
        }

        let visible: Vec<WindowId> = self
            .z_order
            .iter()
            .copied()
            .filter(|id| {
                self.windows.get(id).is_some_and(|w| {
                    w.mapped
                        && w.workspace == self.active_workspace
                        && w.state != WindowState::Minimized
                })
            })
            .collect();

        if visible.is_empty() {
            return false;
        }

        for id in &visible {
            if let Some(win) = self.windows.get_mut(id) {
                win.pre_minimize_state = win.state;
                win.state = WindowState::Minimized;
            }
        }
        self.show_desktop_hidden = visible;
        self.focused = None;
        true
    }

    /// Starts or advances the MRU `Alt+Tab` switcher across windows in the active workspace.
    pub fn step_alt_tab(&mut self, reverse: bool) -> AltTabState {
        if !self.alt_tab.active {
            let mut ordered = Vec::new();
            for &id in self.focus_history.iter().rev() {
                if self
                    .windows
                    .get(&id)
                    .is_some_and(|w| w.mapped && w.workspace == self.active_workspace)
                {
                    ordered.push(id);
                }
            }
            for &id in self.z_order.iter().rev() {
                if !ordered.contains(&id)
                    && self
                        .windows
                        .get(&id)
                        .is_some_and(|w| w.mapped && w.workspace == self.active_workspace)
                {
                    ordered.push(id);
                }
            }

            if ordered.is_empty() {
                self.alt_tab = AltTabState::default();
                return self.alt_tab.clone();
            }

            let initial_index = if ordered.len() > 1 {
                if reverse {
                    ordered.len() - 1
                } else {
                    1
                }
            } else {
                0
            };

            self.alt_tab = AltTabState {
                active: true,
                window_ids: ordered,
                selected_index: initial_index,
            };
        } else if !self.alt_tab.window_ids.is_empty() {
            let len = self.alt_tab.window_ids.len();
            self.alt_tab.selected_index = if reverse {
                (self.alt_tab.selected_index + len - 1) % len
            } else {
                (self.alt_tab.selected_index + 1) % len
            };
        }

        self.alt_tab.clone()
    }

    /// Commits the active `Alt+Tab` selection and focuses the chosen window.
    pub fn commit_alt_tab(&mut self) -> Option<WindowId> {
        if !self.alt_tab.active {
            return None;
        }
        let chosen = self
            .alt_tab
            .window_ids
            .get(self.alt_tab.selected_index)
            .copied();
        self.alt_tab = AltTabState::default();
        if let Some(id) = chosen {
            self.focus_window(id);
        }
        chosen
    }

    /// Cancels `Alt+Tab` without changing focus.
    pub fn cancel_alt_tab(&mut self) {
        self.alt_tab = AltTabState::default();
    }

    /// Updates display output geometry (e.g. VMware dynamic resize) and re-fits docked windows.
    pub fn set_output_size(&mut self, width: i32, height: i32) -> bool {
        let width = width.max(320);
        let height = height.max(240);
        if self.output_width == width && self.output_height == height {
            return false;
        }
        self.output_width = width;
        self.output_height = height;
        let work = work_area(width, height);

        for win in self.windows.values_mut() {
            match win.state {
                WindowState::Fullscreen => {
                    win.rect = WindowRect::new(0, 0, width, height);
                }
                WindowState::Maximized => {
                    win.rect = work;
                }
                WindowState::Normal => {
                    if let Some(snapped) = snap_rect(win.snap_zone, width, height) {
                        win.rect = snapped;
                    } else {
                        win.rect = clamp_rect_to_work(win.rect, work);
                    }
                }
                WindowState::Minimized => {
                    win.restore_rect = clamp_rect_to_work(win.restore_rect, work);
                }
            }
        }
        true
    }

    /// Returns visible (non-minimized) windows on the active workspace in top-to-bottom order.
    #[must_use]
    pub fn visible_windows_top_to_bottom(&self) -> Vec<&ManagedWindow> {
        self.z_order
            .iter()
            .rev()
            .filter_map(|id| self.windows.get(id))
            .filter(|w| {
                w.mapped
                    && w.workspace == self.active_workspace
                    && w.state != WindowState::Minimized
            })
            .collect()
    }

    /// Returns all managed window snapshots in bottom-to-top Z-order for the Flutter shell.
    #[must_use]
    pub fn window_snapshots(&self) -> Vec<WindowSnapshot> {
        self.z_order
            .iter()
            .filter_map(|id| self.windows.get(id))
            .filter(|w| w.mapped)
            .map(|w| w.to_snapshot(self.focused == Some(w.id)))
            .collect()
    }

    /// Returns a [`WorkspaceSnapshot`] summarizing all virtual desktops.
    #[must_use]
    pub fn workspace_snapshot(&self) -> WorkspaceSnapshot {
        let workspaces = (0..self.workspace_count)
            .map(|index| {
                let window_count = self
                    .windows
                    .values()
                    .filter(|w| w.mapped && w.workspace == index)
                    .count();
                WorkspaceInfo {
                    index,
                    name: format!("Desktop {}", index + 1),
                    window_count,
                    active: index == self.active_workspace,
                }
            })
            .collect();

        WorkspaceSnapshot {
            active_index: self.active_workspace,
            workspaces,
        }
    }

    /// Updates the configured virtual desktop count without stranding existing windows.
    pub fn set_workspace_count(&mut self, count: usize) {
        let count = count.max(1);
        self.workspace_count = count;
        if self.active_workspace >= count {
            self.active_workspace = count - 1;
        }
        for win in self.windows.values_mut() {
            if win.workspace >= count {
                win.workspace = count - 1;
            }
        }
    }

    fn raise_to_top(&mut self, id: WindowId) {
        self.z_order.retain(|&w| w != id);
        self.z_order.push(id);
    }

    fn top_focusable_on_workspace(&self, workspace: usize) -> Option<WindowId> {
        self.focus_history
            .iter()
            .rev()
            .copied()
            .find(|id| {
                self.windows.get(id).is_some_and(|w| {
                    w.mapped && w.workspace == workspace && w.state != WindowState::Minimized
                })
            })
            .or_else(|| {
                self.z_order.iter().rev().copied().find(|id| {
                    self.windows.get(id).is_some_and(|w| {
                        w.mapped && w.workspace == workspace && w.state != WindowState::Minimized
                    })
                })
            })
    }

    fn compute_initial_rect(
        &mut self,
        decoration: DecorationMode,
        initial_size: Option<WindowSize>,
    ) -> WindowRect {
        let work = work_area(self.output_width, self.output_height);
        let tb = match decoration {
            DecorationMode::ServerSide => crate::wm::SSD_TITLEBAR_HEIGHT,
            DecorationMode::ClientSide => 0,
        };

        let (raw_w, raw_h) = match initial_size {
            Some(size) if size.width > 0 && size.height > 0 => (size.width, size.height + tb),
            _ => (DEFAULT_WINDOW_WIDTH, DEFAULT_WINDOW_HEIGHT),
        };

        let width = raw_w.clamp(MIN_WINDOW_WIDTH, (work.width - 40).max(MIN_WINDOW_WIDTH));
        let height = raw_h.clamp(MIN_WINDOW_HEIGHT, (work.height - 40).max(MIN_WINDOW_HEIGHT));

        let step = (self.cascade_index % 7) * 32;
        self.cascade_index = self.cascade_index.wrapping_add(1);

        let base_x = ((work.width - width) / 2).max(24);
        let base_y = ((work.height - height) / 2).max(24);
        let x = (base_x + step - 64).clamp(16, (work.right() - width - 16).max(16));
        let y = (base_y + step - 48).clamp(16, (work.bottom() - height - 16).max(16));

        WindowRect::new(x, y, width, height)
    }
}

impl Default for WindowManager {
    fn default() -> Self {
        Self::new(1920, 1080, DEFAULT_WORKSPACE_COUNT)
    }
}

fn clamp_rect_to_work(rect: WindowRect, work: WindowRect) -> WindowRect {
    let width = rect
        .width
        .clamp(MIN_WINDOW_WIDTH, work.width.max(MIN_WINDOW_WIDTH));
    let height = rect
        .height
        .clamp(MIN_WINDOW_HEIGHT, work.height.max(MIN_WINDOW_HEIGHT));
    let max_x = (work.right() - width).max(work.x);
    let max_y = (work.bottom() - 48).max(work.y);
    WindowRect::new(
        rect.x.clamp(work.x, max_x),
        rect.y.clamp(work.y, max_y),
        width,
        height,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(title: &str) -> NewWindowSpec {
        NewWindowSpec {
            app_id: "org.gnome.Terminal".to_string(),
            title: title.to_string(),
            decoration: DecorationMode::ServerSide,
            is_xwayland: false,
            icon_path: None,
            initial_size: None,
            min_size: None,
            max_size: None,
        }
    }

    #[test]
    fn z_order_and_focus_history_update_on_focus_and_remove() {
        let mut wm = WindowManager::new(1920, 1080, 4);
        let (w1, _) = wm.add_window(spec("One"));
        let (w2, _) = wm.add_window(spec("Two"));
        let (w3, _) = wm.add_window(spec("Three"));

        assert_eq!(wm.focused_window(), Some(w3));
        assert_eq!(
            wm.visible_windows_top_to_bottom()
                .iter()
                .map(|w| w.id)
                .collect::<Vec<_>>(),
            vec![w3, w2, w1]
        );

        wm.focus_window(w1);
        assert_eq!(wm.focused_window(), Some(w1));
        assert_eq!(
            wm.visible_windows_top_to_bottom()
                .iter()
                .map(|w| w.id)
                .collect::<Vec<_>>(),
            vec![w1, w3, w2]
        );

        wm.remove_window(w1);
        assert_eq!(wm.focused_window(), Some(w3));
    }

    #[test]
    fn minimize_preserves_maximized_state_and_restores_cleanly() {
        let mut wm = WindowManager::new(1920, 1080, 4);
        let (w1, _) = wm.add_window(spec("Editor"));
        let normal_rect = wm.window(w1).expect("window").rect;

        wm.maximize_window(w1);
        assert_eq!(wm.window(w1).expect("window").state, WindowState::Maximized);
        assert_eq!(
            wm.window(w1).expect("window").rect,
            WindowRect::new(0, 0, 1920, 1036)
        );

        wm.minimize_window(w1);
        assert_eq!(wm.window(w1).expect("window").state, WindowState::Minimized);
        assert_eq!(wm.focused_window(), None);

        wm.focus_window(w1);
        assert_eq!(wm.window(w1).expect("window").state, WindowState::Maximized);

        wm.restore_window(w1);
        assert_eq!(wm.window(w1).expect("window").state, WindowState::Normal);
        assert_eq!(wm.window(w1).expect("window").rect, normal_rect);
    }

    #[test]
    fn directional_snap_and_dynamic_resize_update_geometry() {
        let mut wm = WindowManager::new(1920, 1080, 4);
        let (w1, _) = wm.add_window(spec("Browser"));

        wm.handle_directional_snap(w1, SnapDirection::Left);
        assert_eq!(
            wm.window(w1).expect("window").rect,
            WindowRect::new(0, 0, 960, 1036)
        );

        // Dynamic VMware resize re-computes snapped half cleanly.
        wm.set_output_size(1280, 720);
        assert_eq!(
            wm.window(w1).expect("window").rect,
            WindowRect::new(0, 0, 640, 676)
        );

        // Super+Right from LeftHalf unsnaps back to Normal first.
        wm.handle_directional_snap(w1, SnapDirection::Right);
        assert_eq!(wm.window(w1).expect("window").snap_zone, SnapZone::None);

        // Super+Down on normal window minimizes it.
        wm.handle_directional_snap(w1, SnapDirection::Down);
        assert_eq!(wm.window(w1).expect("window").state, WindowState::Minimized);
    }

    #[test]
    fn workspaces_alt_tab_and_show_desktop() {
        let mut wm = WindowManager::new(1920, 1080, 4);
        let (w1, _) = wm.add_window(spec("A"));
        let (w2, _) = wm.add_window(spec("B"));

        // Alt+Tab starts on MRU list [w2, w1], selecting index 1 (w1).
        let state = wm.step_alt_tab(false);
        assert!(state.active);
        assert_eq!(state.window_ids, vec![w2, w1]);
        assert_eq!(state.selected_index, 1);
        assert_eq!(wm.commit_alt_tab(), Some(w1));
        assert_eq!(wm.focused_window(), Some(w1));

        // Show Desktop minimizes all, pressing again restores them.
        assert!(wm.toggle_show_desktop());
        assert!(wm.visible_windows_top_to_bottom().is_empty());
        assert!(wm.toggle_show_desktop());
        assert_eq!(wm.visible_windows_top_to_bottom().len(), 2);

        // Moving w2 to workspace 1 isolates workspaces cleanly.
        assert!(wm.move_window_to_workspace(w2, 1));
        assert_eq!(wm.workspace_snapshot().workspaces[0].window_count, 1);
        assert_eq!(wm.workspace_snapshot().workspaces[1].window_count, 1);

        assert!(wm.step_workspace(1));
        assert_eq!(wm.active_workspace(), 1);
        assert_eq!(wm.focused_window(), Some(w2));
    }
}
