//! Discord IPC wire format: framing, the handshake payload and the READY
//! reply. No pipe is opened here, so every function works on plain bytes.

use serde_json::{json, Value};
use std::fmt;
use std::io::{self, Read};

pub const MAX_FRAME_LENGTH: u32 = 64 * 1024;
const FRAME_HEADER_LENGTH: usize = 8;
const PROTOCOL_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opcode {
    Handshake = 0,
    Frame = 1,
    Close = 2,
    Ping = 3,
    Pong = 4,
}

impl TryFrom<u32> for Opcode {
    type Error = IpcError;

    fn try_from(value: u32) -> Result<Self, IpcError> {
        match value {
            0 => Ok(Opcode::Handshake),
            1 => Ok(Opcode::Frame),
            2 => Ok(Opcode::Close),
            3 => Ok(Opcode::Ping),
            4 => Ok(Opcode::Pong),
            other => Err(IpcError::UnknownOpcode(other)),
        }
    }
}

#[derive(Debug)]
pub enum IpcError {
    Io(io::Error),
    TooLarge(u32),
    UnknownOpcode(u32),
    Malformed(String),
    Closed { code: Option<u32>, message: String },
    Rejected { code: Option<u32>, message: String },
}

impl fmt::Display for IpcError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IpcError::Io(error) => write!(formatter, "pipe error: {error}"),
            IpcError::TooLarge(length) => write!(formatter, "frame of {length} bytes is too large"),
            IpcError::UnknownOpcode(opcode) => write!(formatter, "unknown opcode {opcode}"),
            IpcError::Malformed(reason) => write!(formatter, "malformed message: {reason}"),
            IpcError::Closed { code, message } => match code.and_then(close_code_message) {
                Some(known) => write!(formatter, "{known}"),
                None => write_coded(formatter, "Discord closed the connection", *code, message),
            },
            IpcError::Rejected { code, message } => {
                write_coded(formatter, "Discord rejected the request", *code, message)
            }
        }
    }
}

fn write_coded(
    formatter: &mut fmt::Formatter<'_>,
    prefix: &str,
    code: Option<u32>,
    message: &str,
) -> fmt::Result {
    write!(formatter, "{prefix}")?;
    if let Some(code) = code {
        write!(formatter, " ({code})")?;
    }
    if !message.is_empty() {
        write!(formatter, ": {message}")?;
    }
    Ok(())
}

impl std::error::Error for IpcError {}

impl From<io::Error> for IpcError {
    fn from(error: io::Error) -> Self {
        IpcError::Io(error)
    }
}

pub fn encode_frame(opcode: Opcode, payload: &Value) -> Vec<u8> {
    let body = payload.to_string().into_bytes();
    let mut bytes = Vec::with_capacity(FRAME_HEADER_LENGTH + body.len());
    bytes.extend_from_slice(&(opcode as u32).to_le_bytes());
    bytes.extend_from_slice(&(body.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&body);
    bytes
}

pub fn read_frame(reader: &mut impl Read) -> Result<(Opcode, Value), IpcError> {
    let mut header = [0u8; FRAME_HEADER_LENGTH];
    reader.read_exact(&mut header)?;
    let opcode_value = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
    let length = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
    let opcode = Opcode::try_from(opcode_value)?;
    // Checked before allocating so a hostile length cannot reserve memory.
    if length > MAX_FRAME_LENGTH {
        return Err(IpcError::TooLarge(length));
    }
    let mut body = vec![0u8; length as usize];
    reader.read_exact(&mut body)?;
    let payload =
        serde_json::from_slice(&body).map_err(|error| IpcError::Malformed(error.to_string()))?;
    Ok((opcode, payload))
}

pub fn handshake_payload(application_id: &str) -> Value {
    json!({"v": PROTOCOL_VERSION, "client_id": application_id})
}

#[derive(Clone, PartialEq, Eq)]
pub struct DiscordUser {
    pub id: String,
    pub username: String,
    pub global_name: Option<String>,
    pub avatar: Option<String>,
}

impl DiscordUser {
    pub fn display_name(&self) -> &str {
        self.global_name.as_deref().unwrap_or(&self.username)
    }
}

impl fmt::Debug for DiscordUser {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DiscordUser")
            .field("username", &self.username)
            .field("global_name", &self.global_name)
            .finish_non_exhaustive()
    }
}

pub fn parse_ready(payload: &Value) -> Result<DiscordUser, IpcError> {
    let event = payload.get("evt").and_then(Value::as_str);
    if event == Some("ERROR") {
        let data = payload.get("data");
        return Err(IpcError::Rejected {
            code: data.and_then(code_of),
            message: data.map(message_of).unwrap_or_default(),
        });
    }
    let is_ready =
        payload.get("cmd").and_then(Value::as_str) == Some("DISPATCH") && event == Some("READY");
    if !is_ready {
        return Err(IpcError::Malformed("expected a READY dispatch".into()));
    }
    let user = payload
        .pointer("/data/user")
        .ok_or_else(|| IpcError::Malformed("READY has no user".into()))?;
    let text = |key: &str| user.get(key).and_then(Value::as_str).map(str::to_owned);
    Ok(DiscordUser {
        id: text("id").ok_or_else(|| IpcError::Malformed("READY user has no id".into()))?,
        username: text("username")
            .ok_or_else(|| IpcError::Malformed("READY user has no username".into()))?,
        global_name: text("global_name"),
        avatar: text("avatar"),
    })
}

pub fn close_error(payload: &Value) -> IpcError {
    IpcError::Closed {
        code: code_of(payload),
        message: message_of(payload),
    }
}

fn code_of(payload: &Value) -> Option<u32> {
    payload
        .get("code")
        .and_then(Value::as_u64)
        .and_then(|code| u32::try_from(code).ok())
}

fn message_of(payload: &Value) -> String {
    payload
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

pub fn close_code_message(code: u32) -> Option<&'static str> {
    match code {
        4000 => Some(
            "Application ID rejected. Check the ID in the Discord Developer Portal, then press Connect.",
        ),
        4001 => Some("Discord rejected the connection origin."),
        4002 => Some("Discord is rate limiting this app. Wait a moment, then press Connect."),
        4003 => Some("Discord revoked the access token."),
        4004 => Some("Discord does not support this IPC version."),
        4005 => Some("Discord could not decode the message encoding."),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Cursor;

    const APPLICATION_ID: &str = "100000000000000001";
    const USER_ID: &str = "200000000000000002";

    fn ready_payload(global_name: Option<&str>) -> serde_json::Value {
        json!({
            "cmd": "DISPATCH",
            "evt": "READY",
            "data": {"v": 1, "user": {
                "id": USER_ID,
                "username": "tarnished",
                "global_name": global_name,
                "avatar": null
            }}
        })
    }

    fn frame_bytes(opcode: u32, length: u32, body: &[u8]) -> Vec<u8> {
        let mut bytes = opcode.to_le_bytes().to_vec();
        bytes.extend_from_slice(&length.to_le_bytes());
        bytes.extend_from_slice(body);
        bytes
    }

    #[test]
    fn frame_round_trips() {
        let bytes = encode_frame(Opcode::Frame, &json!({"a":1}));
        assert_eq!(bytes[..8], [1, 0, 0, 0, 7, 0, 0, 0]);
        let (opcode, payload) = read_frame(&mut Cursor::new(bytes)).unwrap();
        assert_eq!(opcode, Opcode::Frame);
        assert_eq!(payload, json!({"a":1}));
    }

    #[test]
    fn oversized_frame_is_rejected_before_allocating() {
        let bytes = frame_bytes(1, u32::MAX, &[]);
        let result = read_frame(&mut Cursor::new(bytes));
        assert!(matches!(result, Err(IpcError::TooLarge(u32::MAX))));
    }

    #[test]
    fn unknown_opcode_and_bad_json_are_errors() {
        let unknown = read_frame(&mut Cursor::new(frame_bytes(9, 2, b"{}")));
        assert!(matches!(unknown, Err(IpcError::UnknownOpcode(9))));

        let truncated_json = read_frame(&mut Cursor::new(frame_bytes(1, 4, b"{\"a\"")));
        assert!(matches!(truncated_json, Err(IpcError::Malformed(_))));

        let short_body = read_frame(&mut Cursor::new(frame_bytes(1, 10, b"abc")));
        assert!(matches!(short_body, Err(IpcError::Io(_))));
    }

    #[test]
    fn handshake_payload_shape() {
        assert_eq!(
            handshake_payload(APPLICATION_ID),
            json!({"v":1,"client_id":"100000000000000001"})
        );
    }

    #[test]
    fn ready_yields_the_user() {
        let user = parse_ready(&ready_payload(Some("Tarnished"))).unwrap();
        assert_eq!(user.display_name(), "Tarnished");
        assert_eq!(user.id, USER_ID);

        let user = parse_ready(&ready_payload(None)).unwrap();
        assert_eq!(user.display_name(), "tarnished");

        let mut error = ready_payload(None);
        error["evt"] = json!("ERROR");
        error["data"] = json!({"code": 4000, "message": "bad id"});
        assert!(matches!(
            parse_ready(&error),
            Err(IpcError::Rejected {
                code: Some(4000),
                ..
            })
        ));
    }

    #[test]
    fn user_debug_hides_the_id() {
        let user = parse_ready(&ready_payload(Some("Tarnished"))).unwrap();
        assert!(!format!("{user:?}").contains(USER_ID));
    }

    #[test]
    fn close_codes_map_to_messages() {
        assert!(close_code_message(4000)
            .unwrap()
            .starts_with("Application ID rejected"));
        assert_eq!(close_code_message(4999), None);
    }

    #[test]
    fn close_code_text_applies_to_closed_only() {
        let rejected = IpcError::Rejected {
            code: Some(4000),
            message: "Invalid payload".into(),
        };
        let shown = rejected.to_string();
        assert!(shown.contains("Invalid payload"));
        assert!(!shown.contains("Application ID rejected"));

        let closed = IpcError::Closed {
            code: Some(4000),
            message: "x".into(),
        };
        assert!(closed.to_string().contains("Application ID rejected"));
    }

    #[test]
    fn close_payload_becomes_closed_error() {
        let error = close_error(&json!({"code": 4000, "message": "Invalid Client ID"}));
        assert!(matches!(
            error,
            IpcError::Closed { code: Some(4000), ref message } if message == "Invalid Client ID"
        ));
        assert!(matches!(
            close_error(&json!({})),
            IpcError::Closed { code: None, ref message } if message.is_empty()
        ));
    }
}
