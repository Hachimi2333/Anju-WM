//! Input routing, deterministic hit-testing, global Windows-style keybindings,
//! and XKB-to-Flutter keyboard/text-input translation.

pub mod dispatch;
pub mod keybindings;
pub mod keyboard_map;
pub mod router;

pub use keybindings::{GlobalShortcut, KeybindingTracker, ModifierFlags};
pub use keyboard_map::forward_key_to_flutter;
pub use router::{HitTarget, InputRouter, PopupEntry};
