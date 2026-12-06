//! Ergonomic pointer and scroll event builders for `FlutterEngineSendPointerEvent`.

use std::mem::size_of;

use anju_flutter_sys as sys;

/// Phase of a Flutter pointer event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerPhase {
    Cancel,
    Up,
    Down,
    Move,
    Add,
    Remove,
    Hover,
}

impl PointerPhase {
    #[must_use]
    pub(crate) const fn to_sys(self) -> sys::FlutterPointerPhase {
        match self {
            Self::Cancel => sys::FlutterPointerPhase_kCancel,
            Self::Up => sys::FlutterPointerPhase_kUp,
            Self::Down => sys::FlutterPointerPhase_kDown,
            Self::Move => sys::FlutterPointerPhase_kMove,
            Self::Add => sys::FlutterPointerPhase_kAdd,
            Self::Remove => sys::FlutterPointerPhase_kRemove,
            Self::Hover => sys::FlutterPointerPhase_kHover,
        }
    }
}

/// Bitmask of pressed mouse buttons matching `FlutterPointerMouseButtons`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PointerButtons(i64);

impl PointerButtons {
    pub const NONE: Self = Self(0);
    pub const PRIMARY: Self =
        Self(sys::FlutterPointerMouseButtons_kFlutterPointerButtonMousePrimary as i64);
    pub const SECONDARY: Self =
        Self(sys::FlutterPointerMouseButtons_kFlutterPointerButtonMouseSecondary as i64);
    pub const MIDDLE: Self =
        Self(sys::FlutterPointerMouseButtons_kFlutterPointerButtonMouseMiddle as i64);
    pub const BACK: Self =
        Self(sys::FlutterPointerMouseButtons_kFlutterPointerButtonMouseBack as i64);
    pub const FORWARD: Self =
        Self(sys::FlutterPointerMouseButtons_kFlutterPointerButtonMouseForward as i64);

    /// Construct from raw Flutter button bitmask.
    #[must_use]
    pub const fn from_bits(bits: i64) -> Self {
        Self(bits)
    }

    /// Raw bitmask passed to `FlutterPointerEvent.buttons`.
    #[must_use]
    pub const fn bits(self) -> i64 {
        self.0
    }

    /// Returns `true` when no buttons are pressed.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Returns `true` when all bits in `other` are set.
    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Combine two button masks.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Remove bits in `other`.
    #[must_use]
    pub const fn difference(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

impl std::ops::BitOr for PointerButtons {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        self.union(rhs)
    }
}

impl std::ops::BitOrAssign for PointerButtons {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// Optional scroll signal attached to a pointer event.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ScrollSignal {
    #[default]
    None,
    /// Discrete or continuous scroll delta in physical pixels.
    Scroll { delta_x: f64, delta_y: f64 },
}

/// Safe Rust representation of a `FlutterPointerEvent`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointerEvent {
    pub phase: PointerPhase,
    /// Pointer X coordinate in physical pixels.
    pub x: f64,
    /// Pointer Y coordinate in physical pixels.
    pub y: f64,
    /// Pointer device identifier (0 for primary mouse).
    pub device: i32,
    /// Currently pressed mouse buttons.
    pub buttons: PointerButtons,
    /// Optional scroll delta signal.
    pub scroll: ScrollSignal,
    /// Optional explicit timestamp in microseconds; defaults to engine clock when `None`.
    pub timestamp_us: Option<usize>,
}

impl PointerEvent {
    /// Construct a pointer event with default device `0`, no scroll signal, and engine clock timestamp.
    #[must_use]
    pub const fn new(phase: PointerPhase, x: f64, y: f64, buttons: PointerButtons) -> Self {
        Self {
            phase,
            x,
            y,
            device: 0,
            buttons,
            scroll: ScrollSignal::None,
            timestamp_us: None,
        }
    }

    /// Construct a scroll event at `(x, y)` in physical pixels.
    #[must_use]
    pub const fn scroll(
        x: f64,
        y: f64,
        delta_x: f64,
        delta_y: f64,
        buttons: PointerButtons,
    ) -> Self {
        let phase = if buttons.is_empty() {
            PointerPhase::Hover
        } else {
            PointerPhase::Move
        };
        Self {
            phase,
            x,
            y,
            device: 0,
            buttons,
            scroll: ScrollSignal::Scroll { delta_x, delta_y },
            timestamp_us: None,
        }
    }

    /// Convert to Flutter's C `FlutterPointerEvent` structure.
    #[must_use]
    pub(crate) fn to_sys(self, fallback_timestamp_us: usize) -> sys::FlutterPointerEvent {
        let (signal_kind, scroll_delta_x, scroll_delta_y) = match self.scroll {
            ScrollSignal::None => (
                sys::FlutterPointerSignalKind_kFlutterPointerSignalKindNone,
                0.0,
                0.0,
            ),
            ScrollSignal::Scroll { delta_x, delta_y } => (
                sys::FlutterPointerSignalKind_kFlutterPointerSignalKindScroll,
                delta_x,
                delta_y,
            ),
        };

        sys::FlutterPointerEvent {
            struct_size: size_of::<sys::FlutterPointerEvent>(),
            phase: self.phase.to_sys(),
            timestamp: self.timestamp_us.unwrap_or(fallback_timestamp_us),
            x: self.x,
            y: self.y,
            device: self.device,
            signal_kind,
            scroll_delta_x,
            scroll_delta_y,
            device_kind: sys::FlutterPointerDeviceKind_kFlutterPointerDeviceKindMouse,
            buttons: self.buttons.bits(),
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_buttons_bit_operations() {
        let mut buttons = PointerButtons::NONE;
        assert!(buttons.is_empty());

        buttons |= PointerButtons::PRIMARY;
        buttons |= PointerButtons::SECONDARY;
        assert!(buttons.contains(PointerButtons::PRIMARY));
        assert!(buttons.contains(PointerButtons::SECONDARY));
        assert!(!buttons.contains(PointerButtons::MIDDLE));

        let remaining = buttons.difference(PointerButtons::PRIMARY);
        assert!(!remaining.contains(PointerButtons::PRIMARY));
        assert!(remaining.contains(PointerButtons::SECONDARY));
    }

    #[test]
    fn pointer_event_to_sys_populates_scroll_and_struct_size() {
        let evt = PointerEvent::scroll(320.0, 240.0, 0.0, 48.0, PointerButtons::NONE);
        let raw = evt.to_sys(123_456);
        assert_eq!(raw.struct_size, size_of::<sys::FlutterPointerEvent>());
        assert_eq!(raw.timestamp, 123_456);
        assert_eq!(raw.phase, sys::FlutterPointerPhase_kHover);
        assert_eq!(
            raw.signal_kind,
            sys::FlutterPointerSignalKind_kFlutterPointerSignalKindScroll
        );
        assert_eq!(raw.scroll_delta_y, 48.0);
        assert_eq!(raw.x, 320.0);
        assert_eq!(raw.y, 240.0);
    }
}
