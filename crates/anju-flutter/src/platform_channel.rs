//! Platform channel routing, JSON helpers for `anju/*` channels, and built-in
//! decoders/responders for Flutter system channels (`flutter/textinput`,
//! `flutter/mousecursor`, `flutter/platform`, `flutter/keyevent`, `flutter/lifecycle`).

use std::sync::{Arc, Mutex};

use anju_flutter_sys as sys;
use anju_protocol::{ShellCommand, ALL_ANJU_CHANNELS};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tracing::{debug, trace, warn};

use crate::error::FlutterError;
use crate::standard_codec;

/// Flutter system channel for IME / text field input (`JSONMethodCodec`).
pub const CHANNEL_TEXT_INPUT: &str = "flutter/textinput";
/// Flutter system channel for mouse cursor changes (`StandardMethodCodec`).
pub const CHANNEL_MOUSE_CURSOR: &str = "flutter/mousecursor";
/// Flutter system channel for clipboard and platform chrome (`JSONMethodCodec`).
pub const CHANNEL_PLATFORM: &str = "flutter/platform";
/// Legacy Flutter raw key event channel (`JSONMessageCodec`).
pub const CHANNEL_KEY_EVENT: &str = "flutter/keyevent";
/// Flutter lifecycle state channel (`StringCodec`).
pub const CHANNEL_LIFECYCLE: &str = "flutter/lifecycle";

/// `JSONMethodCodec` success envelope with a `null` result.
pub(crate) const JSON_SUCCESS_NULL: &[u8] = b"[null]";

/// Event delivered from Flutter to the compositor on the `calloop` channel.
#[derive(Debug)]
pub enum PlatformEvent {
    /// A custom message (typically on one of the `anju/*` channels).
    Custom(ChannelMessage),
    /// A decoded built-in Flutter system channel event.
    System(SystemChannelEvent),
}

/// Raw incoming platform channel message on a custom channel (`anju/*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelMessage {
    pub channel: String,
    pub payload: Vec<u8>,
}

impl ChannelMessage {
    /// Returns `true` if this message targets one of the canonical `anju/*` channels.
    #[must_use]
    pub fn is_anju_channel(&self) -> bool {
        ALL_ANJU_CHANNELS.contains(&self.channel.as_str())
    }

    /// Decode the UTF-8 JSON payload into any serde-deserializable type.
    pub fn decode_json<T: DeserializeOwned>(&self) -> Result<T, FlutterError> {
        serde_json::from_slice(&self.payload).map_err(FlutterError::from)
    }

    /// Decode the payload as an [`anju_protocol::ShellCommand`].
    pub fn decode_shell_command(&self) -> Result<ShellCommand, FlutterError> {
        self.decode_json()
    }
}

/// Text editing state exchanged on `flutter/textinput` (`TextEditingValue`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextEditingState {
    #[serde(default)]
    pub text: String,
    #[serde(default = "default_minus_one")]
    pub selection_base: i64,
    #[serde(default = "default_minus_one")]
    pub selection_extent: i64,
    #[serde(default = "default_affinity")]
    pub selection_affinity: String,
    #[serde(default)]
    pub selection_is_directional: bool,
    #[serde(default = "default_minus_one")]
    pub composing_base: i64,
    #[serde(default = "default_minus_one")]
    pub composing_extent: i64,
}

const fn default_minus_one() -> i64 {
    -1
}

fn default_affinity() -> String {
    "TextAffinity.downstream".to_owned()
}

impl Default for TextEditingState {
    fn default() -> Self {
        Self {
            text: String::new(),
            selection_base: 0,
            selection_extent: 0,
            selection_affinity: default_affinity(),
            selection_is_directional: false,
            composing_base: -1,
            composing_extent: -1,
        }
    }
}

type ResponseFn = Box<dyn FnOnce(&[u8]) + Send>;

/// Safe handle for answering a `Clipboard.getData` request from Flutter.
///
/// If dropped without calling [`ClipboardResponder::respond`], an empty `[null]`
/// JSON envelope is sent automatically so Flutter's Future never hangs.
pub struct ClipboardResponder {
    responder: Option<ResponseFn>,
}

impl std::fmt::Debug for ClipboardResponder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClipboardResponder")
            .field("pending", &self.responder.is_some())
            .finish()
    }
}

impl ClipboardResponder {
    pub(crate) fn new(responder: impl FnOnce(&[u8]) + Send + 'static) -> Self {
        Self {
            responder: Some(Box::new(responder)),
        }
    }

    /// Complete the `Clipboard.getData` call with optional UTF-8 clipboard text.
    pub fn respond(mut self, text: Option<&str>) {
        if let Some(send) = self.responder.take() {
            let payload = match text {
                Some(t) => serde_json::to_vec(&json!([{ "text": t }]))
                    .unwrap_or_else(|_| JSON_SUCCESS_NULL.to_vec()),
                None => JSON_SUCCESS_NULL.to_vec(),
            };
            send(&payload);
        }
    }
}

impl Drop for ClipboardResponder {
    fn drop(&mut self) {
        if let Some(send) = self.responder.take() {
            send(JSON_SUCCESS_NULL);
        }
    }
}

/// Structured events decoded from Flutter's built-in system channels.
#[derive(Debug)]
pub enum SystemChannelEvent {
    /// Flutter focused an editable text field and registered a client ID.
    TextInputSetClient {
        client_id: i64,
        input_action: Option<String>,
    },
    /// Flutter requested showing/activating text input.
    TextInputShow,
    /// Flutter requested hiding/deactivating text input.
    TextInputHide,
    /// Flutter detached the active text input client.
    TextInputClearClient,
    /// Flutter pushed its current `TextEditingValue` to keep the host in sync.
    TextInputSetEditingState(TextEditingState),
    /// Flutter requested changing the active mouse cursor shape (e.g. `"basic"`,
    /// `"click"`, `"text"`, `"resizeLeftRight"`).
    SetMouseCursor { device: i64, kind: String },
    /// Flutter copied UTF-8 text to the system clipboard (`Clipboard.setData`).
    ClipboardSet(String),
    /// Flutter requested UTF-8 text from the system clipboard (`Clipboard.getData`).
    ClipboardGetRequest { responder: ClipboardResponder },
}

/// Stateful host-side helper tracking Flutter's active `TextInputClient` so typing
/// in text fields (such as the Start Screen search bar) works natively.
#[derive(Debug, Default, Clone)]
pub struct TextInputController {
    client_id: Option<i64>,
    visible: bool,
    input_action: String,
    state: TextEditingState,
}

impl TextInputController {
    /// Create an inactive controller.
    #[must_use]
    pub fn new() -> Self {
        Self {
            client_id: None,
            visible: false,
            input_action: "TextInputAction.done".to_owned(),
            state: TextEditingState::default(),
        }
    }

    /// Returns `true` when Flutter currently has an active visible text input client.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.client_id.is_some() && self.visible
    }

    /// Active Flutter text input client ID, if any.
    #[must_use]
    pub const fn client_id(&self) -> Option<i64> {
        self.client_id
    }

    /// Configured input action (for example `"TextInputAction.search"` or `"TextInputAction.done"`).
    #[must_use]
    pub fn input_action(&self) -> &str {
        &self.input_action
    }

    /// Current editing state snapshot.
    #[must_use]
    pub const fn editing_state(&self) -> &TextEditingState {
        &self.state
    }

    /// Update internal state from a [`SystemChannelEvent`].
    pub fn handle_system_event(&mut self, event: &SystemChannelEvent) {
        match event {
            SystemChannelEvent::TextInputSetClient {
                client_id,
                input_action,
            } => {
                self.client_id = Some(*client_id);
                self.input_action = input_action
                    .clone()
                    .unwrap_or_else(|| "TextInputAction.done".to_owned());
            }
            SystemChannelEvent::TextInputShow => {
                self.visible = true;
            }
            SystemChannelEvent::TextInputHide => {
                self.visible = false;
            }
            SystemChannelEvent::TextInputClearClient => {
                self.client_id = None;
                self.visible = false;
                self.state = TextEditingState::default();
            }
            SystemChannelEvent::TextInputSetEditingState(new_state) => {
                self.state = new_state.clone();
            }
            _ => {}
        }
    }

    /// Insert UTF-8 text at the current selection/caret, returning `(client_id, updated_state)`.
    pub fn insert_text(&mut self, text: &str) -> Option<(i64, TextEditingState)> {
        let client_id = self.client_id?;
        if !self.visible || text.is_empty() {
            return None;
        }

        let (start_byte, end_byte) = self.selection_byte_range();
        self.state.text.replace_range(start_byte..end_byte, text);
        let new_utf16_offset = utf16_len(&self.state.text[..start_byte + text.len()]);
        self.state.selection_base = new_utf16_offset;
        self.state.selection_extent = new_utf16_offset;
        self.state.composing_base = -1;
        self.state.composing_extent = -1;
        Some((client_id, self.state.clone()))
    }

    /// Perform a backspace edit, returning `(client_id, updated_state)` when changed.
    pub fn backspace(&mut self) -> Option<(i64, TextEditingState)> {
        let client_id = self.client_id?;
        if !self.visible {
            return None;
        }

        let (start_byte, end_byte) = self.selection_byte_range();
        let delete_start = if start_byte != end_byte {
            start_byte
        } else {
            prev_char_boundary(&self.state.text, start_byte)
        };

        if delete_start == end_byte {
            return None;
        }

        self.state.text.replace_range(delete_start..end_byte, "");
        let new_utf16_offset = utf16_len(&self.state.text[..delete_start]);
        self.state.selection_base = new_utf16_offset;
        self.state.selection_extent = new_utf16_offset;
        self.state.composing_base = -1;
        self.state.composing_extent = -1;
        Some((client_id, self.state.clone()))
    }

    /// Perform a forward delete edit, returning `(client_id, updated_state)` when changed.
    pub fn delete_forward(&mut self) -> Option<(i64, TextEditingState)> {
        let client_id = self.client_id?;
        if !self.visible {
            return None;
        }

        let (start_byte, end_byte) = self.selection_byte_range();
        let delete_end = if start_byte != end_byte {
            end_byte
        } else {
            next_char_boundary(&self.state.text, end_byte)
        };

        if start_byte == delete_end {
            return None;
        }

        self.state.text.replace_range(start_byte..delete_end, "");
        let new_utf16_offset = utf16_len(&self.state.text[..start_byte]);
        self.state.selection_base = new_utf16_offset;
        self.state.selection_extent = new_utf16_offset;
        self.state.composing_base = -1;
        self.state.composing_extent = -1;
        Some((client_id, self.state.clone()))
    }

    fn selection_byte_range(&self) -> (usize, usize) {
        let total_utf16 = utf16_len(&self.state.text);
        let base = if self.state.selection_base < 0 {
            total_utf16
        } else {
            self.state.selection_base.min(total_utf16)
        };
        let extent = if self.state.selection_extent < 0 {
            total_utf16
        } else {
            self.state.selection_extent.min(total_utf16)
        };
        let (lo, hi) = if base <= extent {
            (base, extent)
        } else {
            (extent, base)
        };
        (
            utf16_to_byte_index(&self.state.text, lo as usize),
            utf16_to_byte_index(&self.state.text, hi as usize),
        )
    }
}

fn utf16_len(s: &str) -> i64 {
    s.encode_utf16().count() as i64
}

fn utf16_to_byte_index(s: &str, utf16_offset: usize) -> usize {
    let mut seen = 0;
    for (byte_idx, ch) in s.char_indices() {
        if seen >= utf16_offset {
            return byte_idx;
        }
        seen += ch.len_utf16();
    }
    s.len()
}

fn prev_char_boundary(s: &str, byte_idx: usize) -> usize {
    if byte_idx == 0 {
        return 0;
    }
    s[..byte_idx]
        .char_indices()
        .next_back()
        .map_or(0, |(idx, _)| idx)
}

fn next_char_boundary(s: &str, byte_idx: usize) -> usize {
    if byte_idx >= s.len() {
        return s.len();
    }
    s[byte_idx..]
        .chars()
        .next()
        .map_or(s.len(), |ch| byte_idx + ch.len_utf8())
}

/// Encode `TextInputClient.updateEditingState` for sending to `flutter/textinput`.
pub fn encode_text_input_update(
    client_id: i64,
    state: &TextEditingState,
) -> Result<Vec<u8>, FlutterError> {
    let payload = json!({
        "method": "TextInputClient.updateEditingState",
        "args": [client_id, state],
    });
    serde_json::to_vec(&payload).map_err(FlutterError::from)
}

/// Encode `TextInputClient.performAction` (for example `"TextInputAction.done"` or `"TextInputAction.search"`).
pub fn encode_text_input_action(client_id: i64, action: &str) -> Result<Vec<u8>, FlutterError> {
    let payload = json!({
        "method": "TextInputClient.performAction",
        "args": [client_id, action],
    });
    serde_json::to_vec(&payload).map_err(FlutterError::from)
}

/// Wrapper for raw `sys::FlutterEngine` protected by a mutex so deferred responders
/// never call into a shut-down engine.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RawEnginePtr(pub(crate) sys::FlutterEngine);

// SAFETY: `FlutterEngineSendPlatformMessageResponse` is explicitly documented thread-safe.
unsafe impl Send for RawEnginePtr {}
// SAFETY: Access is serialized through `Mutex<Option<RawEnginePtr>>`.
unsafe impl Sync for RawEnginePtr {}

#[derive(Debug, Clone, Copy)]
struct RawResponseHandle(*const sys::FlutterPlatformMessageResponseHandle);

impl RawResponseHandle {
    const fn as_ptr(self) -> *const sys::FlutterPlatformMessageResponseHandle {
        self.0
    }
}

// SAFETY: Opaque response handle owned by the engine until replied to once.
unsafe impl Send for RawResponseHandle {}

/// Send a platform message response if both engine and response handle are valid.
pub(crate) fn send_platform_response(
    engine_slot: &Mutex<Option<RawEnginePtr>>,
    response_handle: *const sys::FlutterPlatformMessageResponseHandle,
    bytes: Option<&[u8]>,
) {
    if response_handle.is_null() {
        return;
    }
    let guard = engine_slot
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let Some(RawEnginePtr(engine)) = *guard else {
        return;
    };
    let (ptr, len) = match bytes {
        Some(slice) if !slice.is_empty() => (slice.as_ptr(), slice.len()),
        _ => (std::ptr::null(), 0),
    };
    // SAFETY: `engine` is alive while locked in `engine_slot`, and `response_handle` is
    // non-null and responded to at most once.
    let res =
        unsafe { sys::FlutterEngineSendPlatformMessageResponse(engine, response_handle, ptr, len) };
    if res != sys::FlutterEngineResult_kSuccess {
        warn!(
            code = res,
            "FlutterEngineSendPlatformMessageResponse failed"
        );
    }
}

/// Route an incoming platform message from Flutter, sending the appropriate codec reply
/// immediately (except for deferred `Clipboard.getData`) and returning an optional event.
pub(crate) fn route_incoming_message(
    channel: &str,
    payload: &[u8],
    engine_slot: &Arc<Mutex<Option<RawEnginePtr>>>,
    response_handle: *const sys::FlutterPlatformMessageResponseHandle,
) -> Option<PlatformEvent> {
    match channel {
        CHANNEL_TEXT_INPUT => {
            let evt = decode_text_input_call(payload);
            send_platform_response(engine_slot, response_handle, Some(JSON_SUCCESS_NULL));
            evt.map(PlatformEvent::System)
        }
        CHANNEL_MOUSE_CURSOR => {
            let evt = decode_mouse_cursor_call(payload);
            send_platform_response(
                engine_slot,
                response_handle,
                Some(standard_codec::encode_success_null()),
            );
            evt.map(PlatformEvent::System)
        }
        CHANNEL_PLATFORM => {
            decode_platform_call(payload, engine_slot, response_handle).map(PlatformEvent::System)
        }
        CHANNEL_KEY_EVENT => {
            send_platform_response(engine_slot, response_handle, Some(br#"{"handled":false}"#));
            None
        }
        _ => {
            // Copy channel and payload BEFORE sending the response because
            // `FlutterEngineSendPlatformMessageResponse` may immediately free Flutter's
            // C++ `PlatformMessage` backing `channel` and `payload`.
            let message = ChannelMessage {
                channel: channel.to_owned(),
                payload: payload.to_vec(),
            };
            // Custom `anju/*` channels use `BasicMessageChannel<String>(name, StringCodec())`.
            // Responding with empty bytes decodes cleanly as `null` in Dart.
            send_platform_response(engine_slot, response_handle, None);
            Some(PlatformEvent::Custom(message))
        }
    }
}

fn decode_text_input_call(payload: &[u8]) -> Option<SystemChannelEvent> {
    let val: Value = match serde_json::from_slice(payload) {
        Ok(v) => v,
        Err(err) => {
            warn!(error = %err, "failed to parse flutter/textinput JSON");
            return None;
        }
    };
    let method = val.get("method").and_then(Value::as_str)?;
    let args = val.get("args");

    match method {
        "TextInput.setClient" => {
            let arr = args.and_then(Value::as_array)?;
            let client_id = arr.first().and_then(Value::as_i64)?;
            let input_action = arr
                .get(1)
                .and_then(|cfg| cfg.get("inputAction"))
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            Some(SystemChannelEvent::TextInputSetClient {
                client_id,
                input_action,
            })
        }
        "TextInput.show" => Some(SystemChannelEvent::TextInputShow),
        "TextInput.hide" => Some(SystemChannelEvent::TextInputHide),
        "TextInput.clearClient" => Some(SystemChannelEvent::TextInputClearClient),
        "TextInput.setEditingState" => {
            let state_val = args?.clone();
            match serde_json::from_value::<TextEditingState>(state_val) {
                Ok(state) => Some(SystemChannelEvent::TextInputSetEditingState(state)),
                Err(err) => {
                    warn!(error = %err, "failed to parse TextInput.setEditingState");
                    None
                }
            }
        }
        other => {
            trace!(
                method = other,
                "ignoring unhandled flutter/textinput method"
            );
            None
        }
    }
}

fn decode_mouse_cursor_call(payload: &[u8]) -> Option<SystemChannelEvent> {
    let call = match standard_codec::decode_method_call(payload) {
        Ok(c) => c,
        Err(err) => {
            warn!(error = %err, "failed to decode flutter/mousecursor StandardMethodCodec");
            return None;
        }
    };
    if call.method != "activateSystemCursor" {
        trace!(method = %call.method, "ignoring unhandled flutter/mousecursor method");
        return None;
    }
    let map = call.args.as_string_map()?;
    let device = map.get("device").and_then(|v| v.as_i64()).unwrap_or(0);
    let kind = map.get("kind").and_then(|v| v.as_str())?.to_owned();
    Some(SystemChannelEvent::SetMouseCursor { device, kind })
}

fn decode_platform_call(
    payload: &[u8],
    engine_slot: &Arc<Mutex<Option<RawEnginePtr>>>,
    response_handle: *const sys::FlutterPlatformMessageResponseHandle,
) -> Option<SystemChannelEvent> {
    let val: Value = match serde_json::from_slice(payload) {
        Ok(v) => v,
        Err(err) => {
            warn!(error = %err, "failed to parse flutter/platform JSON");
            send_platform_response(engine_slot, response_handle, Some(JSON_SUCCESS_NULL));
            return None;
        }
    };
    let Some(method) = val.get("method").and_then(Value::as_str) else {
        send_platform_response(engine_slot, response_handle, Some(JSON_SUCCESS_NULL));
        return None;
    };

    match method {
        "Clipboard.setData" => {
            let text = val
                .get("args")
                .and_then(|a| a.get("text"))
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            send_platform_response(engine_slot, response_handle, Some(JSON_SUCCESS_NULL));
            text.map(SystemChannelEvent::ClipboardSet)
        }
        "Clipboard.getData" => {
            let slot = Arc::clone(engine_slot);
            let raw_handle = RawResponseHandle(response_handle);
            let responder = ClipboardResponder::new(move |bytes| {
                send_platform_response(&slot, raw_handle.as_ptr(), Some(bytes));
            });
            Some(SystemChannelEvent::ClipboardGetRequest { responder })
        }
        other => {
            debug!(
                method = other,
                "acknowledging unhandled flutter/platform method"
            );
            send_platform_response(engine_slot, response_handle, Some(JSON_SUCCESS_NULL));
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anju_protocol::WindowId;

    #[test]
    fn channel_message_decodes_shell_command() {
        let cmd = ShellCommand::FocusWindow {
            window_id: WindowId(7),
        };
        let msg = ChannelMessage {
            channel: anju_protocol::CHANNEL_WINDOWS.to_owned(),
            payload: serde_json::to_vec(&cmd).expect("encode command"),
        };
        assert!(msg.is_anju_channel());
        assert_eq!(msg.decode_shell_command().expect("decode command"), cmd);
    }

    #[test]
    fn text_input_controller_handles_typing_and_backspace_with_utf8() {
        let mut ctrl = TextInputController::new();
        assert!(!ctrl.is_active());

        ctrl.handle_system_event(&SystemChannelEvent::TextInputSetClient {
            client_id: 5,
            input_action: Some("TextInputAction.search".to_owned()),
        });
        ctrl.handle_system_event(&SystemChannelEvent::TextInputShow);
        assert!(ctrl.is_active());

        let (id, state) = ctrl.insert_text("火狐").expect("insert CJK text");
        assert_eq!(id, 5);
        assert_eq!(state.text, "火狐");
        assert_eq!(state.selection_base, 2);

        let (_, state) = ctrl.insert_text(" fire").expect("insert ASCII");
        assert_eq!(state.text, "火狐 fire");
        assert_eq!(state.selection_base, 7);

        let (_, state) = ctrl.backspace().expect("backspace");
        assert_eq!(state.text, "火狐 fir");
        assert_eq!(state.selection_base, 6);

        let encoded = encode_text_input_update(id, &state).expect("encode editing state");
        let parsed: Value = serde_json::from_slice(&encoded).expect("valid json");
        assert_eq!(parsed["method"], "TextInputClient.updateEditingState");
        assert_eq!(parsed["args"][0], 5);
        assert_eq!(parsed["args"][1]["text"], "火狐 fir");
    }

    #[test]
    fn decode_text_input_system_calls() {
        let set_client = br#"{"method":"TextInput.setClient","args":[3,{"inputAction":"TextInputAction.search"}]}"#;
        match decode_text_input_call(set_client) {
            Some(SystemChannelEvent::TextInputSetClient {
                client_id: 3,
                input_action: Some(act),
            }) => assert_eq!(act, "TextInputAction.search"),
            other => panic!("unexpected event: {other:?}"),
        }

        let set_state = br#"{"method":"TextInput.setEditingState","args":{"text":"abc","selectionBase":3,"selectionExtent":3}}"#;
        match decode_text_input_call(set_state) {
            Some(SystemChannelEvent::TextInputSetEditingState(st)) => {
                assert_eq!(st.text, "abc");
                assert_eq!(st.selection_base, 3);
            }
            other => panic!("unexpected event: {other:?}"),
        }
    }
}
