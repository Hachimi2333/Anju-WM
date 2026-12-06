//! Keyboard event builders and Linux evdev / XKB to Flutter USB HID & Logical key mappings.

use std::ffi::CString;
use std::mem::size_of;

use anju_flutter_sys as sys;

use crate::error::FlutterError;

/// Transition kind of a hardware keyboard event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyEventKind {
    Down,
    Up,
    Repeat,
}

impl KeyEventKind {
    #[must_use]
    pub(crate) const fn to_sys(self) -> sys::FlutterKeyEventType {
        match self {
            Self::Up => sys::FlutterKeyEventType_kFlutterKeyEventTypeUp,
            Self::Down => sys::FlutterKeyEventType_kFlutterKeyEventTypeDown,
            Self::Repeat => sys::FlutterKeyEventType_kFlutterKeyEventTypeRepeat,
        }
    }
}

/// Safe Rust representation of a `FlutterKeyEvent`.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyEvent {
    pub kind: KeyEventKind,
    /// Flutter physical key ID (USB HID usage code).
    pub physical: u64,
    /// Flutter logical key ID (Unicode scalar or Flutter pseudo-key).
    pub logical: u64,
    /// Optional UTF-8 character produced by this key press (omit for `KeyEventKind::Up`).
    pub character: Option<String>,
    /// Set to `true` for synthetic events (for example releasing held keys on focus loss).
    pub synthesized: bool,
    /// Optional explicit timestamp in microseconds; defaults to engine clock when `None`.
    pub timestamp_us: Option<f64>,
}

impl KeyEvent {
    /// Construct a non-synthesized keyboard event.
    #[must_use]
    pub fn new(kind: KeyEventKind, physical: u64, logical: u64, character: Option<String>) -> Self {
        Self {
            kind,
            physical,
            logical,
            character,
            synthesized: false,
            timestamp_us: None,
        }
    }

    /// Build a `FlutterKeyEvent` along with the owned `CString` backing `character`.
    ///
    /// The returned `Option<CString>` MUST outlive the `sys::FlutterKeyEvent` value.
    pub(crate) fn to_sys(
        &self,
        fallback_timestamp_us: f64,
    ) -> Result<(sys::FlutterKeyEvent, Option<CString>), FlutterError> {
        let char_cstring = match (&self.kind, &self.character) {
            (KeyEventKind::Up, _) | (_, None) => None,
            (_, Some(text)) if text.is_empty() => None,
            (_, Some(text)) => {
                Some(
                    CString::new(text.as_str()).map_err(|_| FlutterError::InteriorNul {
                        field: "KeyEvent.character",
                    })?,
                )
            }
        };

        let character_ptr = char_cstring
            .as_ref()
            .map_or(std::ptr::null(), |s| s.as_ptr());

        let raw = sys::FlutterKeyEvent {
            struct_size: size_of::<sys::FlutterKeyEvent>(),
            timestamp: self.timestamp_us.unwrap_or(fallback_timestamp_us),
            type_: self.kind.to_sys(),
            physical: self.physical,
            logical: self.logical,
            character: character_ptr,
            synthesized: self.synthesized,
            device_type: sys::FlutterKeyEventDeviceType_kFlutterKeyEventDeviceTypeKeyboard,
        };

        Ok((raw, char_cstring))
    }
}

/// Standard Flutter physical (USB HID) and logical key identifiers plus Linux evdev / XKB mappers.
pub mod keys {
    // --- Flutter LogicalKeyboardKey constants (matches keyboard_key.g.dart) ---
    pub const LOGICAL_BACKSPACE: u64 = 0x001_0000_0008;
    pub const LOGICAL_TAB: u64 = 0x001_0000_0009;
    pub const LOGICAL_ENTER: u64 = 0x001_0000_000D;
    pub const LOGICAL_ESCAPE: u64 = 0x001_0000_001B;
    pub const LOGICAL_DELETE: u64 = 0x001_0000_007F;
    pub const LOGICAL_CAPS_LOCK: u64 = 0x001_0000_0104;
    pub const LOGICAL_ARROW_DOWN: u64 = 0x001_0000_0301;
    pub const LOGICAL_ARROW_LEFT: u64 = 0x001_0000_0302;
    pub const LOGICAL_ARROW_RIGHT: u64 = 0x001_0000_0303;
    pub const LOGICAL_ARROW_UP: u64 = 0x001_0000_0304;
    pub const LOGICAL_END: u64 = 0x001_0000_0305;
    pub const LOGICAL_HOME: u64 = 0x001_0000_0306;
    pub const LOGICAL_PAGE_DOWN: u64 = 0x001_0000_0307;
    pub const LOGICAL_PAGE_UP: u64 = 0x001_0000_0308;
    pub const LOGICAL_INSERT: u64 = 0x001_0000_0407;
    pub const LOGICAL_F1: u64 = 0x001_0000_0801;
    pub const LOGICAL_F2: u64 = 0x001_0000_0802;
    pub const LOGICAL_F3: u64 = 0x001_0000_0803;
    pub const LOGICAL_F4: u64 = 0x001_0000_0804;
    pub const LOGICAL_F5: u64 = 0x001_0000_0805;
    pub const LOGICAL_F6: u64 = 0x001_0000_0806;
    pub const LOGICAL_F7: u64 = 0x001_0000_0807;
    pub const LOGICAL_F8: u64 = 0x001_0000_0808;
    pub const LOGICAL_F9: u64 = 0x001_0000_0809;
    pub const LOGICAL_F10: u64 = 0x001_0000_080A;
    pub const LOGICAL_F11: u64 = 0x001_0000_080B;
    pub const LOGICAL_F12: u64 = 0x001_0000_080C;
    pub const LOGICAL_CONTROL_LEFT: u64 = 0x002_0000_0100;
    pub const LOGICAL_CONTROL_RIGHT: u64 = 0x002_0000_0101;
    pub const LOGICAL_SHIFT_LEFT: u64 = 0x002_0000_0102;
    pub const LOGICAL_SHIFT_RIGHT: u64 = 0x002_0000_0103;
    pub const LOGICAL_ALT_LEFT: u64 = 0x002_0000_0104;
    pub const LOGICAL_ALT_RIGHT: u64 = 0x002_0000_0105;
    pub const LOGICAL_META_LEFT: u64 = 0x002_0000_0106;
    pub const LOGICAL_META_RIGHT: u64 = 0x002_0000_0107;
    pub const LOGICAL_NUMPAD_ENTER: u64 = 0x002_0000_020D;

    // --- Flutter PhysicalKeyboardKey USB HID constants (page 0x0007_0000) ---
    pub const PHYSICAL_KEY_A: u64 = 0x0007_0004;
    pub const PHYSICAL_ENTER: u64 = 0x0007_0028;
    pub const PHYSICAL_ESCAPE: u64 = 0x0007_0029;
    pub const PHYSICAL_BACKSPACE: u64 = 0x0007_002A;
    pub const PHYSICAL_TAB: u64 = 0x0007_002B;
    pub const PHYSICAL_SPACE: u64 = 0x0007_002C;
    pub const PHYSICAL_INSERT: u64 = 0x0007_0049;
    pub const PHYSICAL_HOME: u64 = 0x0007_004A;
    pub const PHYSICAL_PAGE_UP: u64 = 0x0007_004B;
    pub const PHYSICAL_DELETE: u64 = 0x0007_004C;
    pub const PHYSICAL_END: u64 = 0x0007_004D;
    pub const PHYSICAL_PAGE_DOWN: u64 = 0x0007_004E;
    pub const PHYSICAL_ARROW_RIGHT: u64 = 0x0007_004F;
    pub const PHYSICAL_ARROW_LEFT: u64 = 0x0007_0050;
    pub const PHYSICAL_ARROW_DOWN: u64 = 0x0007_0051;
    pub const PHYSICAL_ARROW_UP: u64 = 0x0007_0052;
    pub const PHYSICAL_CONTROL_LEFT: u64 = 0x0007_00E0;
    pub const PHYSICAL_SHIFT_LEFT: u64 = 0x0007_00E1;
    pub const PHYSICAL_ALT_LEFT: u64 = 0x0007_00E2;
    pub const PHYSICAL_META_LEFT: u64 = 0x0007_00E3;
    pub const PHYSICAL_CONTROL_RIGHT: u64 = 0x0007_00E4;
    pub const PHYSICAL_SHIFT_RIGHT: u64 = 0x0007_00E5;
    pub const PHYSICAL_ALT_RIGHT: u64 = 0x0007_00E6;
    pub const PHYSICAL_META_RIGHT: u64 = 0x0007_00E7;

    /// Map an XKB keysym (`xkb_keysym_t`) and optional UTF-8 character to a Flutter
    /// `LogicalKeyboardKey` ID.
    #[must_use]
    pub fn xkb_keysym_to_logical(keysym: u32, utf8_text: Option<&str>) -> Option<u64> {
        let special = match keysym {
            0xFF08 => Some(LOGICAL_BACKSPACE),
            0xFF09 | 0xFE20 => Some(LOGICAL_TAB),
            0xFF0D => Some(LOGICAL_ENTER),
            0xFF1B => Some(LOGICAL_ESCAPE),
            0xFFFF => Some(LOGICAL_DELETE),
            0xFFE5 => Some(LOGICAL_CAPS_LOCK),
            0xFF50 => Some(LOGICAL_HOME),
            0xFF51 => Some(LOGICAL_ARROW_LEFT),
            0xFF52 => Some(LOGICAL_ARROW_UP),
            0xFF53 => Some(LOGICAL_ARROW_RIGHT),
            0xFF54 => Some(LOGICAL_ARROW_DOWN),
            0xFF55 => Some(LOGICAL_PAGE_UP),
            0xFF56 => Some(LOGICAL_PAGE_DOWN),
            0xFF57 => Some(LOGICAL_END),
            0xFF63 => Some(LOGICAL_INSERT),
            0xFF8D => Some(LOGICAL_NUMPAD_ENTER),
            0xFFBE => Some(LOGICAL_F1),
            0xFFBF => Some(LOGICAL_F2),
            0xFFC0 => Some(LOGICAL_F3),
            0xFFC1 => Some(LOGICAL_F4),
            0xFFC2 => Some(LOGICAL_F5),
            0xFFC3 => Some(LOGICAL_F6),
            0xFFC4 => Some(LOGICAL_F7),
            0xFFC5 => Some(LOGICAL_F8),
            0xFFC6 => Some(LOGICAL_F9),
            0xFFC7 => Some(LOGICAL_F10),
            0xFFC8 => Some(LOGICAL_F11),
            0xFFC9 => Some(LOGICAL_F12),
            0xFFE1 => Some(LOGICAL_SHIFT_LEFT),
            0xFFE2 => Some(LOGICAL_SHIFT_RIGHT),
            0xFFE3 => Some(LOGICAL_CONTROL_LEFT),
            0xFFE4 => Some(LOGICAL_CONTROL_RIGHT),
            0xFFE9 => Some(LOGICAL_ALT_LEFT),
            0xFFEA => Some(LOGICAL_ALT_RIGHT),
            0xFFEB => Some(LOGICAL_META_LEFT),
            0xFFEC => Some(LOGICAL_META_RIGHT),
            _ => None,
        };
        if special.is_some() {
            return special;
        }

        // Direct Unicode keysyms (Latin-1 0x0020..=0x00FF or XKB 0x0100_0000 | codepoint).
        if (0x0020..=0x007E).contains(&keysym) || (0x00A0..=0x00FF).contains(&keysym) {
            return Some(u64::from(keysym));
        }
        if (keysym & 0xFF00_0000) == 0x0100_0000 {
            let cp = keysym & 0x00FF_FFFF;
            if let Some(ch) = char::from_u32(cp) {
                return Some(u64::from(ch as u32));
            }
        }

        // Fall back to the first Unicode scalar of the resolved UTF-8 text.
        utf8_text
            .and_then(|s| s.chars().next())
            .filter(|ch| !ch.is_control())
            .map(|ch| u64::from(ch as u32))
    }

    /// Map a Linux evdev keycode (`KEY_*` from `<linux/input-event-codes.h>`, without XKB +8 offset)
    /// to a Flutter `PhysicalKeyboardKey` USB HID usage ID.
    #[must_use]
    pub const fn evdev_keycode_to_physical(evdev_code: u32) -> Option<u64> {
        let usage: u64 = match evdev_code {
            1 => 0x0007_0029,   // KEY_ESC
            2 => 0x0007_001E,   // KEY_1
            3 => 0x0007_001F,   // KEY_2
            4 => 0x0007_0020,   // KEY_3
            5 => 0x0007_0021,   // KEY_4
            6 => 0x0007_0022,   // KEY_5
            7 => 0x0007_0023,   // KEY_6
            8 => 0x0007_0024,   // KEY_7
            9 => 0x0007_0025,   // KEY_8
            10 => 0x0007_0026,  // KEY_9
            11 => 0x0007_0027,  // KEY_0
            12 => 0x0007_002D,  // KEY_MINUS
            13 => 0x0007_002E,  // KEY_EQUAL
            14 => 0x0007_002A,  // KEY_BACKSPACE
            15 => 0x0007_002B,  // KEY_TAB
            16 => 0x0007_0014,  // KEY_Q
            17 => 0x0007_001A,  // KEY_W
            18 => 0x0007_0008,  // KEY_E
            19 => 0x0007_0015,  // KEY_R
            20 => 0x0007_0017,  // KEY_T
            21 => 0x0007_001C,  // KEY_Y
            22 => 0x0007_0018,  // KEY_U
            23 => 0x0007_000C,  // KEY_I
            24 => 0x0007_0012,  // KEY_O
            25 => 0x0007_0013,  // KEY_P
            26 => 0x0007_002F,  // KEY_LEFTBRACE
            27 => 0x0007_0030,  // KEY_RIGHTBRACE
            28 => 0x0007_0028,  // KEY_ENTER
            29 => 0x0007_00E0,  // KEY_LEFTCTRL
            30 => 0x0007_0004,  // KEY_A
            31 => 0x0007_0016,  // KEY_S
            32 => 0x0007_0007,  // KEY_D
            33 => 0x0007_0009,  // KEY_F
            34 => 0x0007_000A,  // KEY_G
            35 => 0x0007_000B,  // KEY_H
            36 => 0x0007_000D,  // KEY_J
            37 => 0x0007_000E,  // KEY_K
            38 => 0x0007_000F,  // KEY_L
            39 => 0x0007_0033,  // KEY_SEMICOLON
            40 => 0x0007_0034,  // KEY_APOSTROPHE
            41 => 0x0007_0035,  // KEY_GRAVE
            42 => 0x0007_00E1,  // KEY_LEFTSHIFT
            43 => 0x0007_0031,  // KEY_BACKSLASH
            44 => 0x0007_001D,  // KEY_Z
            45 => 0x0007_001B,  // KEY_X
            46 => 0x0007_0006,  // KEY_C
            47 => 0x0007_0019,  // KEY_V
            48 => 0x0007_0005,  // KEY_B
            49 => 0x0007_0011,  // KEY_N
            50 => 0x0007_0010,  // KEY_M
            51 => 0x0007_0036,  // KEY_COMMA
            52 => 0x0007_0037,  // KEY_DOT
            53 => 0x0007_0038,  // KEY_SLASH
            54 => 0x0007_00E5,  // KEY_RIGHTSHIFT
            56 => 0x0007_00E2,  // KEY_LEFTALT
            57 => 0x0007_002C,  // KEY_SPACE
            58 => 0x0007_0039,  // KEY_CAPSLOCK
            59 => 0x0007_003A,  // KEY_F1
            60 => 0x0007_003B,  // KEY_F2
            61 => 0x0007_003C,  // KEY_F3
            62 => 0x0007_003D,  // KEY_F4
            63 => 0x0007_003E,  // KEY_F5
            64 => 0x0007_003F,  // KEY_F6
            65 => 0x0007_0040,  // KEY_F7
            66 => 0x0007_0041,  // KEY_F8
            67 => 0x0007_0042,  // KEY_F9
            68 => 0x0007_0043,  // KEY_F10
            87 => 0x0007_0044,  // KEY_F11
            88 => 0x0007_0045,  // KEY_F12
            96 => 0x0007_0058,  // KEY_KPENTER
            97 => 0x0007_00E4,  // KEY_RIGHTCTRL
            100 => 0x0007_00E6, // KEY_RIGHTALT
            102 => 0x0007_004A, // KEY_HOME
            103 => 0x0007_0052, // KEY_UP
            104 => 0x0007_004B, // KEY_PAGEUP
            105 => 0x0007_0050, // KEY_LEFT
            106 => 0x0007_004F, // KEY_RIGHT
            107 => 0x0007_004D, // KEY_END
            108 => 0x0007_0051, // KEY_DOWN
            109 => 0x0007_004E, // KEY_PAGEDOWN
            110 => 0x0007_0049, // KEY_INSERT
            111 => 0x0007_004C, // KEY_DELETE
            125 => 0x0007_00E3, // KEY_LEFTMETA
            126 => 0x0007_00E7, // KEY_RIGHTMETA
            _ => return None,
        };
        Some(usage)
    }
}

#[cfg(test)]
mod tests {
    use super::keys::*;
    use super::*;

    #[test]
    fn maps_special_keys_and_printable_text() {
        assert_eq!(xkb_keysym_to_logical(0xFF08, None), Some(LOGICAL_BACKSPACE));
        assert_eq!(xkb_keysym_to_logical(0xFF0D, None), Some(LOGICAL_ENTER));
        assert_eq!(xkb_keysym_to_logical(0xFF1B, None), Some(LOGICAL_ESCAPE));
        assert_eq!(
            xkb_keysym_to_logical(0xFF51, None),
            Some(LOGICAL_ARROW_LEFT)
        );
        assert_eq!(
            xkb_keysym_to_logical(0x0061, Some("a")),
            Some(u64::from(b'a'))
        );
        assert_eq!(evdev_keycode_to_physical(30), Some(PHYSICAL_KEY_A));
        assert_eq!(evdev_keycode_to_physical(14), Some(PHYSICAL_BACKSPACE));
        assert_eq!(evdev_keycode_to_physical(28), Some(PHYSICAL_ENTER));
    }

    #[test]
    fn key_event_to_sys_omits_character_on_up() {
        let up = KeyEvent::new(
            KeyEventKind::Up,
            PHYSICAL_KEY_A,
            u64::from(b'a'),
            Some("a".to_string()),
        );
        let (raw, cstr) = up.to_sys(1000.0).expect("convert key up");
        assert!(cstr.is_none());
        assert!(raw.character.is_null());
        assert_eq!(raw.type_, sys::FlutterKeyEventType_kFlutterKeyEventTypeUp);

        let down = KeyEvent::new(
            KeyEventKind::Down,
            PHYSICAL_KEY_A,
            u64::from(b'a'),
            Some("a".to_string()),
        );
        let (raw_down, cstr_down) = down.to_sys(2000.0).expect("convert key down");
        assert!(cstr_down.is_some());
        assert!(!raw_down.character.is_null());
        assert_eq!(raw_down.struct_size, size_of::<sys::FlutterKeyEvent>());
    }
}
