//! One handshaken Discord IPC connection. Strictly request/response: every
//! write is followed by reads until its reply, because a Windows synchronous
//! pipe handle cannot be read and written from two threads at once.

use super::activity::set_activity_command;
use super::ipc::{
    close_error, encode_frame, handshake_payload, parse_ready, read_frame, DiscordUser, IpcError,
    Opcode,
};
use serde_json::{json, Value};
use std::io::{Read, Write};

pub struct Session<P: Read + Write> {
    pipe: P,
    next_nonce: u64,
}

impl<P: Read + Write> Session<P> {
    pub fn open(mut pipe: P, application_id: &str) -> Result<(Session<P>, DiscordUser), IpcError> {
        write_frame(
            &mut pipe,
            Opcode::Handshake,
            &handshake_payload(application_id),
        )?;
        loop {
            let (opcode, payload) = read_frame(&mut pipe)?;
            match opcode {
                Opcode::Frame => {
                    let user = parse_ready(&payload)?;
                    let session = Session {
                        pipe,
                        next_nonce: 1,
                    };
                    return Ok((session, user));
                }
                Opcode::Close => return Err(close_error(&payload)),
                Opcode::Ping => write_frame(&mut pipe, Opcode::Pong, &payload)?,
                Opcode::Handshake | Opcode::Pong => {}
            }
        }
    }

    pub fn set_activity(&mut self, activity: Option<&Value>) -> Result<(), IpcError> {
        let nonce = self.next_nonce.to_string();
        self.next_nonce += 1;
        let command = set_activity_command(std::process::id(), activity, &nonce);
        write_frame(&mut self.pipe, Opcode::Frame, &command)?;
        loop {
            let (opcode, payload) = read_frame(&mut self.pipe)?;
            match opcode {
                Opcode::Frame if payload.get("nonce").and_then(Value::as_str) == Some(&nonce) => {
                    return reply_result(&payload);
                }
                Opcode::Close => return Err(close_error(&payload)),
                Opcode::Ping => write_frame(&mut self.pipe, Opcode::Pong, &payload)?,
                Opcode::Frame | Opcode::Handshake | Opcode::Pong => {}
            }
        }
    }

    pub fn pipe(&self) -> &P {
        &self.pipe
    }

    /// Best effort: the pipe may already be gone, and there is nobody left to
    /// report a failure to.
    pub fn close(mut self) {
        let _ = self.set_activity(None);
        let _ = write_frame(&mut self.pipe, Opcode::Close, &json!({}));
    }
}

fn write_frame(pipe: &mut impl Write, opcode: Opcode, payload: &Value) -> Result<(), IpcError> {
    pipe.write_all(&encode_frame(opcode, payload))?;
    pipe.flush()?;
    Ok(())
}

fn reply_result(reply: &Value) -> Result<(), IpcError> {
    if reply.get("evt").and_then(Value::as_str) != Some("ERROR") {
        return Ok(());
    }
    let data = reply.get("data");
    let code = data
        .and_then(|data| data.get("code"))
        .and_then(Value::as_u64)
        .and_then(|code| u32::try_from(code).ok());
    let message = data
        .and_then(|data| data.get("message"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    Err(IpcError::Rejected { code, message })
}

#[cfg(test)]
pub(crate) mod fake {
    use crate::discord::ipc::{encode_frame, read_frame, Opcode};
    use serde_json::{json, Value};
    use std::io::{self, Cursor, Read, Write};
    use std::sync::{atomic::AtomicBool, Arc, Mutex, PoisonError};

    pub const APPLICATION_ID: &str = "100000000000000001";
    pub const USER_ID: &str = "200000000000000002";

    /// Replays scripted frames, then reports end of file, which `read_frame`
    /// turns into an I/O error just like a pipe that Discord closed.
    pub struct FakePipe {
        reads: Cursor<Vec<u8>>,
        writes: Arc<Mutex<Vec<u8>>>,
        /// Set by a test to play Discord closing its end while the session is idle.
        pub closed_by_discord: Arc<AtomicBool>,
    }

    impl FakePipe {
        pub fn new(frames: &[(Opcode, Value)]) -> (FakePipe, Arc<Mutex<Vec<u8>>>) {
            let script = frames
                .iter()
                .flat_map(|(opcode, payload)| encode_frame(*opcode, payload))
                .collect();
            let writes = Arc::new(Mutex::new(Vec::new()));
            let pipe = FakePipe {
                reads: Cursor::new(script),
                writes: Arc::clone(&writes),
                closed_by_discord: Arc::new(AtomicBool::new(false)),
            };
            (pipe, writes)
        }
    }

    impl Read for FakePipe {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            self.reads.read(buffer)
        }
    }

    impl Write for FakePipe {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.writes
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    pub fn written_frames(writes: &Arc<Mutex<Vec<u8>>>) -> Vec<(Opcode, Value)> {
        let bytes = writes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let mut cursor = Cursor::new(bytes);
        let mut frames = Vec::new();
        while let Ok(frame) = read_frame(&mut cursor) {
            frames.push(frame);
        }
        frames
    }

    pub fn ready_frame() -> (Opcode, Value) {
        (
            Opcode::Frame,
            json!({
                "cmd": "DISPATCH",
                "evt": "READY",
                "data": {"v": 1, "user": {
                    "id": USER_ID,
                    "username": "tarnished",
                    "global_name": "Tarnished",
                    "avatar": null
                }}
            }),
        )
    }

    pub fn activity_reply(nonce: &str) -> (Opcode, Value) {
        (
            Opcode::Frame,
            json!({"cmd": "SET_ACTIVITY", "evt": null, "data": {}, "nonce": nonce}),
        )
    }

    pub fn close_frame(code: u32, message: &str) -> (Opcode, Value) {
        (Opcode::Close, json!({"code": code, "message": message}))
    }
}

#[cfg(test)]
mod tests {
    use super::fake::*;
    use super::*;
    use crate::discord::ipc::{handshake_payload, Opcode};
    use serde_json::json;

    #[test]
    fn open_sends_handshake_and_returns_the_user() {
        let (pipe, writes) = FakePipe::new(&[ready_frame()]);
        let (_session, user) = Session::open(pipe, APPLICATION_ID).unwrap();
        assert_eq!(user.id, USER_ID);
        assert_eq!(user.display_name(), "Tarnished");
        assert_eq!(
            written_frames(&writes),
            vec![(Opcode::Handshake, handshake_payload(APPLICATION_ID))]
        );
    }

    #[test]
    fn open_answers_ping_with_pong() {
        let ping = json!({"beat": 7});
        let (pipe, writes) = FakePipe::new(&[(Opcode::Ping, ping.clone()), ready_frame()]);
        Session::open(pipe, APPLICATION_ID).unwrap();
        assert_eq!(written_frames(&writes)[1], (Opcode::Pong, ping));
    }

    #[test]
    fn close_frame_during_handshake_is_closed_4000() {
        let (pipe, _writes) = FakePipe::new(&[close_frame(4000, "Invalid Client ID")]);
        let result = Session::open(pipe, APPLICATION_ID);
        assert!(matches!(
            result,
            Err(IpcError::Closed { code: Some(4000), ref message }) if message == "Invalid Client ID"
        ));
    }

    #[test]
    fn set_activity_matches_the_reply_by_nonce() {
        let (pipe, writes) = FakePipe::new(&[
            ready_frame(),
            activity_reply("unrelated"),
            (Opcode::Ping, json!({})),
            activity_reply("1"),
        ]);
        let (mut session, _user) = Session::open(pipe, APPLICATION_ID).unwrap();
        let activity = json!({"details": "Limgrave"});
        session.set_activity(Some(&activity)).unwrap();

        let frames = written_frames(&writes);
        assert_eq!(frames.len(), 3);
        let (opcode, command) = &frames[1];
        assert_eq!(*opcode, Opcode::Frame);
        assert_eq!(command["cmd"], "SET_ACTIVITY");
        assert_eq!(command["nonce"], "1");
        assert_eq!(command["args"]["pid"], std::process::id());
        assert_eq!(command["args"]["activity"], activity);
        assert_eq!(frames[2].0, Opcode::Pong);
    }

    #[test]
    fn error_reply_is_rejected_with_code() {
        let error_reply = json!({
            "cmd": "SET_ACTIVITY",
            "evt": "ERROR",
            "data": {"code": 4000, "message": "Invalid payload"},
            "nonce": "1"
        });
        let (pipe, _writes) = FakePipe::new(&[
            ready_frame(),
            (Opcode::Frame, error_reply),
            activity_reply("2"),
        ]);
        let (mut session, _user) = Session::open(pipe, APPLICATION_ID).unwrap();
        let result = session.set_activity(Some(&json!({"details": "x"})));
        assert!(matches!(
            result,
            Err(IpcError::Rejected { code: Some(4000), ref message }) if message == "Invalid payload"
        ));
        session.set_activity(None).unwrap();
    }

    #[test]
    fn close_clears_the_activity_then_sends_a_close_frame() {
        let (pipe, writes) = FakePipe::new(&[ready_frame()]);
        let (session, _user) = Session::open(pipe, APPLICATION_ID).unwrap();
        session.close();
        let frames = written_frames(&writes);
        assert_eq!(frames.len(), 3);
        assert_eq!(frames[1].1["args"]["activity"], serde_json::Value::Null);
        assert_eq!(frames[2].0, Opcode::Close);
    }
}
