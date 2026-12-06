//! Minimal encoder/decoder for Flutter's binary `StandardMessageCodec` and
//! `StandardMethodCodec`.
//!
//! Flutter's built-in `flutter/mousecursor` system channel uses `StandardMethodCodec`,
//! whereas `flutter/textinput` and `flutter/platform` use `JSONMethodCodec`.

use std::collections::HashMap;

use crate::error::FlutterError;

const TAG_NULL: u8 = 0;
const TAG_TRUE: u8 = 1;
const TAG_FALSE: u8 = 2;
const TAG_INT32: u8 = 3;
const TAG_INT64: u8 = 4;
const TAG_FLOAT64: u8 = 6;
const TAG_STRING: u8 = 7;
const TAG_UINT8_LIST: u8 = 8;
const TAG_INT32_LIST: u8 = 9;
const TAG_INT64_LIST: u8 = 10;
const TAG_FLOAT64_LIST: u8 = 11;
const TAG_LIST: u8 = 12;
const TAG_MAP: u8 = 13;
const TAG_FLOAT32_LIST: u8 = 14;

/// A decoded value from Flutter's `StandardMessageCodec`.
#[derive(Debug, Clone, PartialEq)]
pub enum StandardValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Bytes(Vec<u8>),
    List(Vec<StandardValue>),
    Map(Vec<(StandardValue, StandardValue)>),
}

impl StandardValue {
    /// View as a UTF-8 string reference if this value is `StandardValue::String`.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// View as an `i64` if this value is `StandardValue::Int`.
    #[must_use]
    pub const fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int(v) => Some(*v),
            _ => None,
        }
    }

    /// Convert a string-keyed `StandardValue::Map` into a `HashMap<String, &StandardValue>`.
    #[must_use]
    pub fn as_string_map(&self) -> Option<HashMap<String, &StandardValue>> {
        let Self::Map(entries) = self else {
            return None;
        };
        let mut out = HashMap::with_capacity(entries.len());
        for (k, v) in entries {
            if let Some(key) = k.as_str() {
                out.insert(key.to_owned(), v);
            }
        }
        Some(out)
    }
}

/// Decoded method call from Flutter's `StandardMethodCodec`.
#[derive(Debug, Clone, PartialEq)]
pub struct StandardMethodCall {
    pub method: String,
    pub args: StandardValue,
}

/// Encode a `StandardMethodCodec` success envelope returning `null` (`[0x00, 0x00]`).
#[must_use]
pub const fn encode_success_null() -> &'static [u8] {
    &[0x00, TAG_NULL]
}

/// Decode a `StandardMethodCodec` method call payload.
pub fn decode_method_call(bytes: &[u8]) -> Result<StandardMethodCall, FlutterError> {
    let mut reader = Reader::new(bytes);
    let method_val = reader.read_value()?;
    let method = match method_val {
        StandardValue::String(s) => s,
        other => {
            return Err(FlutterError::StandardCodec(format!(
                "expected string method name, found {other:?}"
            )));
        }
    };
    let args = reader.read_value()?;
    Ok(StandardMethodCall { method, args })
}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    const fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn read_u8(&mut self) -> Result<u8, FlutterError> {
        let byte = *self
            .buf
            .get(self.pos)
            .ok_or_else(|| FlutterError::StandardCodec("unexpected EOF reading byte".into()))?;
        self.pos += 1;
        Ok(byte)
    }

    fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], FlutterError> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| FlutterError::StandardCodec("length overflow".into()))?;
        let slice = self
            .buf
            .get(self.pos..end)
            .ok_or_else(|| FlutterError::StandardCodec("unexpected EOF reading bytes".into()))?;
        self.pos = end;
        Ok(slice)
    }

    fn align(&mut self, alignment: usize) -> Result<(), FlutterError> {
        let rem = self.pos % alignment;
        if rem != 0 {
            let skip = alignment - rem;
            let _ = self.read_bytes(skip)?;
        }
        Ok(())
    }

    fn read_size(&mut self) -> Result<usize, FlutterError> {
        let first = self.read_u8()?;
        if first < 254 {
            Ok(usize::from(first))
        } else if first == 254 {
            let bytes = self.read_bytes(2)?;
            Ok(usize::from(u16::from_le_bytes([bytes[0], bytes[1]])))
        } else {
            let bytes = self.read_bytes(4)?;
            Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize)
        }
    }

    fn read_value(&mut self) -> Result<StandardValue, FlutterError> {
        let tag = self.read_u8()?;
        match tag {
            TAG_NULL => Ok(StandardValue::Null),
            TAG_TRUE => Ok(StandardValue::Bool(true)),
            TAG_FALSE => Ok(StandardValue::Bool(false)),
            TAG_INT32 => {
                let b = self.read_bytes(4)?;
                Ok(StandardValue::Int(i64::from(i32::from_le_bytes([
                    b[0], b[1], b[2], b[3],
                ]))))
            }
            TAG_INT64 => {
                let b = self.read_bytes(8)?;
                Ok(StandardValue::Int(i64::from_le_bytes([
                    b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
                ])))
            }
            TAG_FLOAT64 => {
                self.align(8)?;
                let b = self.read_bytes(8)?;
                Ok(StandardValue::Float(f64::from_le_bytes([
                    b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
                ])))
            }
            TAG_STRING => {
                let len = self.read_size()?;
                let raw = self.read_bytes(len)?;
                let s = std::str::from_utf8(raw)
                    .map_err(|err| FlutterError::StandardCodec(format!("invalid UTF-8: {err}")))?;
                Ok(StandardValue::String(s.to_owned()))
            }
            TAG_UINT8_LIST => {
                let len = self.read_size()?;
                let raw = self.read_bytes(len)?;
                Ok(StandardValue::Bytes(raw.to_vec()))
            }
            TAG_INT32_LIST | TAG_FLOAT32_LIST => {
                let count = self.read_size()?;
                self.align(4)?;
                let byte_len = count
                    .checked_mul(4)
                    .ok_or_else(|| FlutterError::StandardCodec("typed list overflow".into()))?;
                let raw = self.read_bytes(byte_len)?;
                Ok(StandardValue::Bytes(raw.to_vec()))
            }
            TAG_INT64_LIST | TAG_FLOAT64_LIST => {
                let count = self.read_size()?;
                self.align(8)?;
                let byte_len = count
                    .checked_mul(8)
                    .ok_or_else(|| FlutterError::StandardCodec("typed list overflow".into()))?;
                let raw = self.read_bytes(byte_len)?;
                Ok(StandardValue::Bytes(raw.to_vec()))
            }
            TAG_LIST => {
                let len = self.read_size()?;
                let mut items = Vec::with_capacity(len.min(1024));
                for _ in 0..len {
                    items.push(self.read_value()?);
                }
                Ok(StandardValue::List(items))
            }
            TAG_MAP => {
                let len = self.read_size()?;
                let mut entries = Vec::with_capacity(len.min(1024));
                for _ in 0..len {
                    let key = self.read_value()?;
                    let value = self.read_value()?;
                    entries.push((key, value));
                }
                Ok(StandardValue::Map(entries))
            }
            other => Err(FlutterError::StandardCodec(format!(
                "unsupported StandardMessageCodec tag {other}"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_string(out: &mut Vec<u8>, s: &str) {
        out.push(TAG_STRING);
        assert!(s.len() < 254);
        out.push(s.len() as u8);
        out.extend_from_slice(s.as_bytes());
    }

    #[test]
    fn decodes_activate_system_cursor_method_call() {
        let mut payload = Vec::new();
        encode_string(&mut payload, "activateSystemCursor");
        payload.push(TAG_MAP);
        payload.push(2);
        encode_string(&mut payload, "device");
        payload.push(TAG_INT32);
        payload.extend_from_slice(&1_i32.to_le_bytes());
        encode_string(&mut payload, "kind");
        encode_string(&mut payload, "resizeLeftRight");

        let call = decode_method_call(&payload).expect("decode mousecursor call");
        assert_eq!(call.method, "activateSystemCursor");
        let map = call
            .args
            .as_string_map()
            .expect("args should be string map");
        assert_eq!(map.get("device").and_then(|v| v.as_i64()), Some(1));
        assert_eq!(
            map.get("kind").and_then(|v| v.as_str()),
            Some("resizeLeftRight")
        );
    }

    #[test]
    fn truncated_buffer_returns_error() {
        let err = decode_method_call(&[TAG_STRING, 10, b'a', b'b']);
        assert!(err.is_err());
    }
}
