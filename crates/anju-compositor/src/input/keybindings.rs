//! Global Windows-style compositor shortcut matching and Super-tap detection.

use smithay::input::keyboard::Keysym;

use crate::wm::SnapDirection;

/// Active keyboard modifier bitset tracked by the compositor.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ModifierFlags {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub logo: bool,
}

/// Global compositor action triggered by a shortcut chord or key release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobalShortcut {
    ToggleStartScreen,
    StepAltTab { reverse: bool },
    CommitAltTab,
    CancelAltTab,
    ToggleActionCenter,
    Snap(SnapDirection),
    StepWorkspace(isize),
    CloseFocused,
    LaunchTerminal,
    ShowDesktop,
    SwitchVt(i32),
}

/// Stateful tracker for Windows-style chords, tap-only `Super`, and `Alt+Tab` hold/release.
#[derive(Debug, Default)]
pub struct KeybindingTracker {
    /// Set to `true` when `Super_L`/`Super_R` is pressed alone; cleared if any other key is pressed.
    super_tap_candidate: bool,
    /// `true` while `Alt+Tab` switcher is actively held open waiting for `Alt` release.
    alt_tab_active: bool,
}

impl KeybindingTracker {
    /// Creates a fresh keybinding state tracker.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Synchronizes external `alt_tab_active` state (for example if dismissed via pointer click).
    pub fn set_alt_tab_active(&mut self, active: bool) {
        self.alt_tab_active = active;
    }

    /// Evaluates a hardware key press or release and returns a [`GlobalShortcut`] if consumed.
    pub fn handle_key(
        &mut self,
        keysym: Keysym,
        pressed: bool,
        mods: ModifierFlags,
    ) -> Option<GlobalShortcut> {
        let raw = keysym.raw();
        let is_super = matches!(raw, 0xFFEB | 0xFFEC); // Super_L / Super_R
        let is_alt = matches!(raw, 0xFFE9 | 0xFFEA); // Alt_L / Alt_R

        if pressed {
            if is_super {
                if !mods.ctrl && !mods.alt && !mods.shift {
                    self.super_tap_candidate = true;
                }
                return None;
            }

            // Pressing any non-Super key cancels tap-only Super Start Screen activation.
            self.super_tap_candidate = false;

            // Escape cancels an active Alt+Tab overlay immediately.
            if self.alt_tab_active && raw == 0xFF1B {
                self.alt_tab_active = false;
                return Some(GlobalShortcut::CancelAltTab);
            }

            // Ctrl+Alt+F1..F12 -> VT switch on DRM/KMS.
            if mods.ctrl && mods.alt {
                if let Some(vt) = vt_from_keysym(raw) {
                    return Some(GlobalShortcut::SwitchVt(vt));
                }
            }

            // Alt+Tab / Alt+Shift+Tab -> Live window switcher.
            if mods.alt && !mods.ctrl && !mods.logo && matches!(raw, 0xFF09 | 0xFE20) {
                self.alt_tab_active = true;
                return Some(GlobalShortcut::StepAltTab {
                    reverse: mods.shift || raw == 0xFE20,
                });
            }

            // Alt+F4 -> Close focused window.
            if mods.alt && !mods.ctrl && !mods.logo && raw == 0xFFC1 {
                return Some(GlobalShortcut::CloseFocused);
            }

            // Super-prefixed shortcuts.
            if mods.logo && !mods.alt {
                if mods.ctrl {
                    return match raw {
                        0xFF51 => Some(GlobalShortcut::StepWorkspace(-1)), // Left
                        0xFF53 => Some(GlobalShortcut::StepWorkspace(1)),  // Right
                        _ => None,
                    };
                }

                return match raw {
                    0x0061 | 0x0041 => Some(GlobalShortcut::ToggleActionCenter), // A
                    0x0064 | 0x0044 => Some(GlobalShortcut::ShowDesktop),        // D
                    0x0071 | 0x0051 => Some(GlobalShortcut::CloseFocused),       // Q
                    0xFF0D | 0xFF8D => Some(GlobalShortcut::LaunchTerminal), // Return / KP_Enter
                    0xFF51 => Some(GlobalShortcut::Snap(SnapDirection::Left)), // Left
                    0xFF52 => Some(GlobalShortcut::Snap(SnapDirection::Up)), // Up
                    0xFF53 => Some(GlobalShortcut::Snap(SnapDirection::Right)), // Right
                    0xFF54 => Some(GlobalShortcut::Snap(SnapDirection::Down)), // Down
                    _ => None,
                };
            }

            None
        } else {
            // Key release transitions.
            if is_super && self.super_tap_candidate {
                self.super_tap_candidate = false;
                return Some(GlobalShortcut::ToggleStartScreen);
            }

            if is_alt && self.alt_tab_active {
                self.alt_tab_active = false;
                return Some(GlobalShortcut::CommitAltTab);
            }

            None
        }
    }
}

/// Maps `F1..=F12` or `XF86Switch_VT_1..=12` keysyms to VT numbers `1..=12`.
const fn vt_from_keysym(raw: u32) -> Option<i32> {
    match raw {
        0xFFBE..=0xFFC9 => Some((raw - 0xFFBE) as i32 + 1),
        0x1008_FE01..=0x1008_FE0C => Some((raw - 0x1008_FE01) as i32 + 1),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ks(raw: u32) -> Keysym {
        Keysym::from(raw)
    }

    #[test]
    fn super_tap_toggles_start_but_super_chord_does_not() {
        let mut tracker = KeybindingTracker::new();
        let none = ModifierFlags::default();

        // Tap Super alone -> triggers Start Screen on release.
        assert_eq!(tracker.handle_key(ks(0xFFEB), true, none), None);
        assert_eq!(
            tracker.handle_key(ks(0xFFEB), false, none),
            Some(GlobalShortcut::ToggleStartScreen)
        );

        // Press Super + A -> triggers Action Center, releasing Super does NOT open Start Screen.
        assert_eq!(tracker.handle_key(ks(0xFFEB), true, none), None);
        let logo = ModifierFlags {
            logo: true,
            ..Default::default()
        };
        assert_eq!(
            tracker.handle_key(ks(0x0061), true, logo),
            Some(GlobalShortcut::ToggleActionCenter)
        );
        assert_eq!(tracker.handle_key(ks(0x0061), false, logo), None);
        assert_eq!(tracker.handle_key(ks(0xFFEB), false, none), None);
    }

    #[test]
    fn alt_tab_steps_and_commits_on_alt_release() {
        let mut tracker = KeybindingTracker::new();
        let alt = ModifierFlags {
            alt: true,
            ..Default::default()
        };
        let alt_shift = ModifierFlags {
            alt: true,
            shift: true,
            ..Default::default()
        };

        assert_eq!(
            tracker.handle_key(ks(0xFF09), true, alt),
            Some(GlobalShortcut::StepAltTab { reverse: false })
        );
        assert_eq!(
            tracker.handle_key(ks(0xFE20), true, alt_shift),
            Some(GlobalShortcut::StepAltTab { reverse: true })
        );
        assert_eq!(
            tracker.handle_key(ks(0xFFE9), false, ModifierFlags::default()),
            Some(GlobalShortcut::CommitAltTab)
        );
    }

    #[test]
    fn workspace_snap_and_vt_shortcuts_match() {
        let mut tracker = KeybindingTracker::new();
        let super_ctrl = ModifierFlags {
            logo: true,
            ctrl: true,
            ..Default::default()
        };
        assert_eq!(
            tracker.handle_key(ks(0xFF53), true, super_ctrl),
            Some(GlobalShortcut::StepWorkspace(1))
        );

        let ctrl_alt = ModifierFlags {
            ctrl: true,
            alt: true,
            ..Default::default()
        };
        assert_eq!(
            tracker.handle_key(ks(0xFFC0), true, ctrl_alt),
            Some(GlobalShortcut::SwitchVt(3))
        );
    }
}
