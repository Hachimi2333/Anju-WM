//! Wayland & XWayland protocol handlers and GL surface-to-Flutter external texture sync.

pub mod selection;
pub mod surface_sync;
pub mod xdg_shell;
pub mod xwayland;

use std::sync::Arc;

use anju_protocol::{PopupSnapshot, WindowId};
use smithay::reexports::wayland_server::backend::{ClientData, ClientId, DisconnectReason};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::wayland::compositor::CompositorClientState;
use smithay::wayland::shell::xdg::{PopupSurface, ToplevelSurface};
use smithay::xwayland::X11Surface;

use crate::input::PopupEntry;

/// Per-client user data required by Smithay's `CompositorHandler`.
#[derive(Debug, Default)]
pub struct ClientState {
    pub compositor_state: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}

/// Concrete Wayland or XWayland backing handle for a [`crate::wm::ManagedWindow`].
#[derive(Debug, Clone)]
pub enum WindowBacking {
    Wayland(ToplevelSurface),
    X11(X11Surface),
}

impl WindowBacking {
    /// Returns the underlying `WlSurface`, if associated yet.
    #[must_use]
    pub fn wl_surface(&self) -> Option<WlSurface> {
        match self {
            Self::Wayland(toplevel) => Some(toplevel.wl_surface().clone()),
            Self::X11(x11) => x11.wl_surface(),
        }
    }
}

/// Concrete Wayland `xdg_popup` or X11 override-redirect backing handle.
#[derive(Debug, Clone)]
pub enum PopupBacking {
    Wayland(PopupSurface),
    X11(X11Surface),
}

impl PopupBacking {
    /// Returns the underlying `WlSurface`, if associated yet.
    #[must_use]
    pub fn wl_surface(&self) -> Option<WlSurface> {
        match self {
            Self::Wayland(popup) => Some(popup.wl_surface().clone()),
            Self::X11(x11) => x11.wl_surface(),
        }
    }
}

/// Tracked transient popup surface synchronized to Flutter as an overlay texture.
#[derive(Debug, Clone)]
pub struct TrackedPopup {
    pub entry: PopupEntry,
    pub backing: PopupBacking,
}

impl TrackedPopup {
    #[must_use]
    pub fn to_snapshot(&self) -> PopupSnapshot {
        PopupSnapshot {
            id: self.entry.id,
            parent_id: self.entry.parent_id,
            texture_id: self.entry.texture_id,
            rect: self.entry.rect,
        }
    }
}

/// Helper creating a fresh `Arc<ClientState>` for Wayland/XWayland connections.
#[must_use]
pub fn new_client_data() -> Arc<ClientState> {
    Arc::new(ClientState::default())
}

/// Resolves the [`WindowId`] owning a `WlSurface` from the backing map.
#[must_use]
pub fn find_window_by_surface(
    backings: &std::collections::HashMap<WindowId, WindowBacking>,
    surface: &WlSurface,
) -> Option<WindowId> {
    backings.iter().find_map(|(&id, backing)| {
        backing
            .wl_surface()
            .is_some_and(|s| s == *surface)
            .then_some(id)
    })
}
