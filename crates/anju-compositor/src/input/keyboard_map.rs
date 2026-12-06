//! Translates XKB keysyms and UTF-8 text into `anju-flutter` hardware key events
//! and `flutter/textinput` editing state updates (for Start Screen search, etc.).

use anju_flutter::{keys, FlutterEngine, KeyEvent, KeyEventKind, TextInputController};
use smithay::input::keyboard::Keysym;
use tracing::warn;

use crate::input::keybindings::ModifierFlags;

/// Forwards a keyboard transition to the embedded Flutter shell and synchronizes
/// the active `TextInputClient` when a Flutter text field is focused.
pub fn forward_key_to_flutter(
    engine: &FlutterEngine,
    text_input: &mut TextInputController,
    evdev_keycode: u32,
    keysym: Keysym,
    utf8_text: Option<&str>,
    pressed: bool,
    mods: ModifierFlags,
) {
    let raw_sym = keysym.raw();
    let printable = sanitize_printable_text(utf8_text, mods);

    let physical = keys::evdev_keycode_to_physical(evdev_keycode).unwrap_or(0);
    let logical = keys::xkb_keysym_to_logical(raw_sym, printable.as_deref()).unwrap_or(0);

    if physical != 0 || logical != 0 {
        let kind = if pressed {
            KeyEventKind::Down
        } else {
            KeyEventKind::Up
        };
        let event = KeyEvent::new(kind, physical, logical, printable.clone());
        if let Err(err) = engine.send_key_event(&event) {
            warn!(error = %err, "failed to send key event to Flutter");
        }
    }

    if !pressed || !text_input.is_active() {
        return;
    }

    // Drive Flutter's `flutter/textinput` protocol for active text fields (e.g. Start search).
    match raw_sym {
        0xFF08 => {
            if let Some((client_id, state)) = text_input.backspace() {
                let _ = engine.send_text_input_update(client_id, &state);
            }
        }
        0xFFFF => {
            if let Some((client_id, state)) = text_input.delete_forward() {
                let _ = engine.send_text_input_update(client_id, &state);
            }
        }
        0xFF0D | 0xFF8D => {
            if let Some(client_id) = text_input.client_id() {
                let action = text_input.input_action().to_owned();
                let _ = engine.send_text_input_action(client_id, &action);
            }
        }
        _ => {
            if let Some(text) = printable {
                if let Some((client_id, state)) = text_input.insert_text(&text) {
                    let _ = engine.send_text_input_update(client_id, &state);
                }
            }
        }
    }
}

fn sanitize_printable_text(utf8_text: Option<&str>, mods: ModifierFlags) -> Option<String> {
    if mods.ctrl || mods.alt || mods.logo {
        return None;
    }
    let text = utf8_text?;
    let filtered: String = text.chars().filter(|ch| !ch.is_control()).collect();
    if filtered.is_empty() {
        None
    } else {
        Some(filtered)
    }
}
