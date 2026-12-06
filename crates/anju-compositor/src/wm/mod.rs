//! Pure, deterministic Windows-style stacking window manager core.
//!
//! Geometry convention (shared with the Flutter shell):
//! - [`anju_protocol::WindowSnapshot::rect`] is the **outer frame rectangle** in logical pixels.
//! - The bottom taskbar reserves [`TASKBAR_HEIGHT`] logical pixels (`44px`).
//! - Server-side decorated (`ServerSide`, non-fullscreen) windows reserve [`SSD_TITLEBAR_HEIGHT`]
//!   (`34px`) at the top of `rect`; client surface content occupies the remaining area beneath it.

pub mod snap;
pub mod stack;
pub mod window;

/// Exclusive height of the bottom Windows 10-style taskbar in logical pixels.
pub const TASKBAR_HEIGHT: i32 = 44;

/// Height of the Anju server-side decoration titlebar in logical pixels.
pub const SSD_TITLEBAR_HEIGHT: i32 = 34;

/// Hit-test thickness for interactive 8-edge window resize borders in logical pixels.
pub const RESIZE_BORDER_THICKNESS: i32 = 6;

/// Minimum outer width enforced for floating managed windows.
pub const MIN_WINDOW_WIDTH: i32 = 240;

/// Minimum outer height enforced for floating managed windows.
pub const MIN_WINDOW_HEIGHT: i32 = 160;

/// Distance in logical pixels from a display edge that activates Aero Snap preview.
pub const SNAP_EDGE_THRESHOLD: i32 = 16;

/// Default floating width assigned when a client does not specify initial size.
pub const DEFAULT_WINDOW_WIDTH: i32 = 960;

/// Default floating height assigned when a client does not specify initial size.
pub const DEFAULT_WINDOW_HEIGHT: i32 = 640;

/// Default number of virtual desktops.
pub const DEFAULT_WORKSPACE_COUNT: usize = 4;

pub use stack::{SnapDirection, WindowManager};
