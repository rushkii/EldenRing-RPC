//! The Discord client thread: owns one session at a time, paces
//! SET_ACTIVITY through the update window and reconnects while wanted.

use super::ipc::{DiscordUser, IpcError};
use super::rate_limit::UpdateWindow;
use super::session::Session;
use serde_json::Value;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

pub const RECONNECT_INTERVAL: Duration = Duration::from_secs(10);
const PIPE_NUMBERS: std::ops::RangeInclusive<u8> = 0..=9;
const INVALID_APPLICATION_ID_CLOSE_CODE: u32 = 4000;

pub trait PipeConnector: Send + 'static {
    type Pipe: Read + Write + Send;
    fn open(&self, pipe_number: u8) -> io::Result<Self::Pipe>;

    /// Whether Discord closed its end. Must not block or send anything: an
    /// idle session never reads, so this is how it notices Discord quitting.
    fn is_closed(&self, _pipe: &Self::Pipe) -> bool {
        false
    }
}

pub struct NamedPipes;

impl PipeConnector for NamedPipes {
    type Pipe = File;

    fn is_closed(&self, pipe: &File) -> bool {
        named_pipe_is_closed(pipe)
    }

    fn open(&self, pipe_number: u8) -> io::Result<File> {
        OpenOptions::new()
            .read(true)
            .write(true)
            .open(format!(r"\\.\pipe\discord-ipc-{pipe_number}"))
    }
}

/// Peeking zero bytes reads nothing and sends nothing; it fails with
/// ERROR_BROKEN_PIPE once the server end is gone.
#[cfg(windows)]
fn named_pipe_is_closed(pipe: &File) -> bool {
    use std::os::windows::io::AsRawHandle;
    use std::ptr::null_mut;

    #[link(name = "kernel32")]
    extern "system" {
        fn PeekNamedPipe(
            pipe: *mut std::ffi::c_void,
            buffer: *mut std::ffi::c_void,
            buffer_size: u32,
            bytes_read: *mut u32,
            total_bytes_available: *mut u32,
            bytes_left_this_message: *mut u32,
        ) -> i32;
    }
    // SAFETY: the handle is owned by `pipe` and stays open for this call; the
    // out-pointers may be null because nothing is read.
    let succeeded = unsafe {
        PeekNamedPipe(
            pipe.as_raw_handle(),
            null_mut(),
            0,
            null_mut(),
            null_mut(),
            null_mut(),
        )
    };
    succeeded == 0
}

#[cfg(not(windows))]
fn named_pipe_is_closed(_pipe: &File) -> bool {
    false
}

pub enum ClientCommand {
    Connect { application_id: String },
    SetActivity(Option<Value>),
    Disconnect,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClientEvent {
    Connecting {
        pipe: u8,
    },
    Connected {
        user: DiscordUser,
        pipe: u8,
        at: SystemTime,
    },
    Updated {
        at: SystemTime,
    },
    Queued {
        send_in: Duration,
    },
    Disconnected,
    Error {
        code: Option<u32>,
        message: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientTiming {
    pub reconnect_interval: Duration,
}

impl Default for ClientTiming {
    fn default() -> Self {
        ClientTiming {
            reconnect_interval: RECONNECT_INTERVAL,
        }
    }
}

/// Dropping it closes the command channel; the thread then closes its session
/// and exits on its own, so nothing here waits for it.
pub struct DiscordClient {
    commands: mpsc::Sender<ClientCommand>,
}

impl DiscordClient {
    pub fn start<C: PipeConnector>(connector: C) -> (DiscordClient, mpsc::Receiver<ClientEvent>) {
        Self::start_with_timing(connector, ClientTiming::default())
    }

    pub fn start_with_timing<C: PipeConnector>(
        connector: C,
        timing: ClientTiming,
    ) -> (DiscordClient, mpsc::Receiver<ClientEvent>) {
        let (command_sender, command_receiver) = mpsc::channel();
        let (event_sender, event_receiver) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("discord-ipc".into())
            .spawn(move || Worker::new(connector, timing, event_sender).run(command_receiver));
        if let Err(error) = spawned {
            eprintln!("discord: could not start the client thread: {error}");
        }
        let client = DiscordClient {
            commands: command_sender,
        };
        (client, event_receiver)
    }

    pub fn send(&self, command: ClientCommand) {
        // Fails only when the thread is gone, which already emitted its last event.
        let _ = self.commands.send(command);
    }
}

struct Worker<C: PipeConnector> {
    connector: C,
    timing: ClientTiming,
    events: mpsc::Sender<ClientEvent>,
    application_id: Option<String>,
    wanted: bool,
    session: Option<Session<C::Pipe>>,
    reconnect_at: Option<Instant>,
    /// `None` until the first SetActivity; `Some(None)` is a request to clear.
    latest_activity: Option<Option<Value>>,
    send_due_at: Option<Instant>,
    update_window: UpdateWindow,
    /// Lets a retry that still finds no pipe stay silent instead of repeating it.
    last_event_was_disconnected: bool,
}

impl<C: PipeConnector> Worker<C> {
    fn new(connector: C, timing: ClientTiming, events: mpsc::Sender<ClientEvent>) -> Self {
        Worker {
            connector,
            timing,
            events,
            application_id: None,
            wanted: false,
            session: None,
            reconnect_at: None,
            latest_activity: None,
            send_due_at: None,
            update_window: UpdateWindow::new(),
            last_event_was_disconnected: false,
        }
    }

    fn run(mut self, commands: mpsc::Receiver<ClientCommand>) {
        loop {
            match commands.recv_timeout(self.time_until_next_work(Instant::now())) {
                Ok(command) => self.handle_command(command, Instant::now()),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            self.run_due_work(Instant::now());
        }
        if let Some(session) = self.session.take() {
            session.close();
        }
    }

    fn time_until_next_work(&self, now: Instant) -> Duration {
        let reconnect_at = self.reconnect_at.filter(|_| self.session.is_none());
        let send_due_at = self.send_due_at.filter(|_| self.session.is_some());
        [reconnect_at, send_due_at]
            .into_iter()
            .flatten()
            .map(|due| due.saturating_duration_since(now))
            .fold(self.timing.reconnect_interval, Duration::min)
    }

    fn handle_command(&mut self, command: ClientCommand, now: Instant) {
        match command {
            ClientCommand::Connect { application_id } => {
                if let Some(session) = self.session.take() {
                    session.close();
                }
                self.application_id = Some(application_id);
                self.wanted = true;
                // A user Connect starts a new attempt, so its outcome is always reported.
                self.last_event_was_disconnected = false;
                self.connect(now);
            }
            ClientCommand::SetActivity(activity) => {
                self.latest_activity = Some(activity);
                self.send_or_queue(now);
            }
            ClientCommand::Disconnect => {
                if let Some(session) = self.session.take() {
                    session.close();
                }
                self.wanted = false;
                self.reconnect_at = None;
                self.send_due_at = None;
                self.emit(ClientEvent::Disconnected);
            }
        }
    }

    fn run_due_work(&mut self, now: Instant) {
        self.drop_session_closed_by_discord(now);
        let reconnect_due = self.reconnect_at.is_some_and(|due| due <= now);
        if self.wanted && self.session.is_none() && reconnect_due {
            self.connect(now);
        }
        let send_due = self.send_due_at.is_some_and(|due| due <= now);
        if self.session.is_some() && send_due {
            self.send_or_queue(now);
        }
    }

    fn drop_session_closed_by_discord(&mut self, now: Instant) {
        let closed = self
            .session
            .as_ref()
            .is_some_and(|session| self.connector.is_closed(session.pipe()));
        if !closed {
            return;
        }
        eprintln!("discord: connection lost: Discord closed the pipe");
        self.session = None;
        self.send_due_at = None;
        self.emit(ClientEvent::Disconnected);
        if self.wanted {
            self.schedule_reconnect(now);
        }
    }

    fn connect(&mut self, now: Instant) {
        self.reconnect_at = None;
        self.send_due_at = None;
        let Some(application_id) = self.application_id.clone() else {
            return;
        };
        let Some((pipe_number, pipe)) = self.open_first_pipe() else {
            // No pipe means Discord is not running: an offline state, not an error.
            if !self.last_event_was_disconnected {
                self.emit(ClientEvent::Disconnected);
            }
            self.schedule_reconnect(now);
            return;
        };
        self.emit(ClientEvent::Connecting { pipe: pipe_number });
        match Session::open(pipe, &application_id) {
            Ok((session, user)) => {
                self.session = Some(session);
                self.emit(ClientEvent::Connected {
                    user,
                    pipe: pipe_number,
                    at: SystemTime::now(),
                });
                if self.latest_activity.is_some() {
                    self.send_or_queue(now);
                }
            }
            Err(error) => {
                eprintln!("discord: connecting failed: {error}");
                let invalid_application_id = matches!(
                    error,
                    IpcError::Closed { code: Some(code), .. } if code == INVALID_APPLICATION_ID_CLOSE_CODE
                );
                self.emit_error(&error);
                if invalid_application_id {
                    // Retrying cannot help; the user has to fix the ID and press Connect.
                    self.wanted = false;
                } else {
                    self.schedule_reconnect(now);
                }
            }
        }
    }

    fn open_first_pipe(&self) -> Option<(u8, C::Pipe)> {
        PIPE_NUMBERS.into_iter().find_map(|pipe_number| {
            self.connector
                .open(pipe_number)
                .ok()
                .map(|pipe| (pipe_number, pipe))
        })
    }

    fn send_or_queue(&mut self, now: Instant) {
        let Some(activity) = self.latest_activity.clone() else {
            return;
        };
        let Some(session) = self.session.as_mut() else {
            return;
        };
        let wait = self.update_window.wait_before_next(now);
        if !wait.is_zero() {
            self.send_due_at = Some(now + wait);
            self.emit(ClientEvent::Queued { send_in: wait });
            return;
        }
        self.send_due_at = None;
        // Recorded before sending: Discord may count a send even if its reply is lost.
        self.update_window.record(now);
        match session.set_activity(activity.as_ref()) {
            Ok(()) => self.emit(ClientEvent::Updated {
                at: SystemTime::now(),
            }),
            Err(error @ IpcError::Rejected { .. }) => {
                eprintln!("discord: {error}");
                self.emit_error(&error);
            }
            Err(error) => {
                eprintln!("discord: connection lost: {error}");
                // The pipe is broken or out of sync, so there is nothing to close.
                self.session = None;
                if matches!(error, IpcError::Closed { .. }) {
                    self.emit_error(&error);
                }
                self.emit(ClientEvent::Disconnected);
                if self.wanted {
                    self.schedule_reconnect(now);
                }
            }
        }
    }

    fn schedule_reconnect(&mut self, now: Instant) {
        self.reconnect_at = Some(now + self.timing.reconnect_interval);
    }

    fn emit_error(&mut self, error: &IpcError) {
        let code = match error {
            IpcError::Closed { code, .. } | IpcError::Rejected { code, .. } => *code,
            _ => None,
        };
        self.emit(ClientEvent::Error {
            code,
            message: error.to_string(),
        });
    }

    fn emit(&mut self, event: ClientEvent) {
        self.last_event_was_disconnected = event == ClientEvent::Disconnected;
        // The receiver is gone only when the GUI no longer listens.
        let _ = self.events.send(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discord::ipc::{handshake_payload, Opcode};
    use crate::discord::rate_limit::UPDATE_WINDOW;
    use crate::discord::session::fake::*;
    use serde_json::json;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::Instant;

    const OTHER_APPLICATION_ID: &str = "100000000000000003";
    const EVENT_TIMEOUT: Duration = Duration::from_secs(2);

    type PipeQueue = Arc<Mutex<VecDeque<FakePipe>>>;

    struct FakeConnector {
        pipes: PipeQueue,
        opened: Arc<AtomicUsize>,
    }

    impl FakeConnector {
        fn new(pipes: Vec<FakePipe>) -> (FakeConnector, Arc<AtomicUsize>) {
            let opened = Arc::new(AtomicUsize::new(0));
            let connector = FakeConnector {
                pipes: Arc::new(Mutex::new(pipes.into())),
                opened: Arc::clone(&opened),
            };
            (connector, opened)
        }

        fn queue(&self) -> PipeQueue {
            Arc::clone(&self.pipes)
        }
    }

    fn add_pipe(queue: &PipeQueue, pipe: FakePipe) {
        queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push_back(pipe);
    }

    impl PipeConnector for FakeConnector {
        type Pipe = FakePipe;

        fn is_closed(&self, pipe: &FakePipe) -> bool {
            pipe.closed_by_discord.load(Ordering::SeqCst)
        }

        fn open(&self, _pipe_number: u8) -> io::Result<FakePipe> {
            let next = self
                .pipes
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .pop_front();
            match next {
                Some(pipe) => {
                    self.opened.fetch_add(1, Ordering::SeqCst);
                    Ok(pipe)
                }
                None => Err(io::Error::new(io::ErrorKind::NotFound, "no fake pipe")),
            }
        }
    }

    fn fast_timing() -> ClientTiming {
        ClientTiming {
            reconnect_interval: Duration::from_millis(50),
        }
    }

    fn connect(application_id: &str) -> ClientCommand {
        ClientCommand::Connect {
            application_id: application_id.to_owned(),
        }
    }

    fn details(text: &str) -> Value {
        json!({"details": text})
    }

    fn next_event(events: &mpsc::Receiver<ClientEvent>) -> ClientEvent {
        events
            .recv_timeout(EVENT_TIMEOUT)
            .expect("the client should emit an event")
    }

    fn expect_connected(events: &mpsc::Receiver<ClientEvent>) {
        assert_eq!(next_event(events), ClientEvent::Connecting { pipe: 0 });
        match next_event(events) {
            ClientEvent::Connected { user, pipe, .. } => {
                assert_eq!(user.id, USER_ID);
                assert_eq!(pipe, 0);
            }
            other => panic!("expected Connected, got {other:?}"),
        }
    }

    fn sent_activities(frames: &[(Opcode, Value)]) -> Vec<Value> {
        frames
            .iter()
            .filter(|(opcode, command)| {
                *opcode == Opcode::Frame && command["cmd"] == "SET_ACTIVITY"
            })
            .map(|(_, command)| command["args"]["activity"].clone())
            .collect()
    }

    #[test]
    fn connect_with_a_new_id_replaces_the_session() {
        let (first_pipe, first_writes) = FakePipe::new(&[ready_frame()]);
        let (second_pipe, second_writes) = FakePipe::new(&[ready_frame()]);
        let (connector, _opened) = FakeConnector::new(vec![first_pipe, second_pipe]);
        let (client, events) = DiscordClient::start_with_timing(connector, fast_timing());

        client.send(connect(APPLICATION_ID));
        expect_connected(&events);
        client.send(connect(OTHER_APPLICATION_ID));
        expect_connected(&events);

        let first_frames = written_frames(&first_writes);
        assert_eq!(
            first_frames[0],
            (Opcode::Handshake, handshake_payload(APPLICATION_ID))
        );
        assert_eq!(sent_activities(&first_frames), vec![Value::Null]);
        assert_eq!(
            first_frames.last().map(|frame| frame.0),
            Some(Opcode::Close)
        );
        assert_eq!(
            written_frames(&second_writes),
            vec![(Opcode::Handshake, handshake_payload(OTHER_APPLICATION_ID))]
        );
    }

    #[test]
    fn client_reconnects_and_resends_the_latest_activity() {
        let (dropping_pipe, _dropping_writes) = FakePipe::new(&[ready_frame()]);
        let (healthy_pipe, healthy_writes) = FakePipe::new(&[ready_frame(), activity_reply("1")]);
        let (connector, _opened) = FakeConnector::new(vec![dropping_pipe, healthy_pipe]);
        let (client, events) = DiscordClient::start_with_timing(connector, fast_timing());

        client.send(connect(APPLICATION_ID));
        expect_connected(&events);
        client.send(ClientCommand::SetActivity(Some(details("Limgrave"))));
        assert_eq!(next_event(&events), ClientEvent::Disconnected);
        expect_connected(&events);
        assert!(matches!(next_event(&events), ClientEvent::Updated { .. }));

        assert_eq!(
            sent_activities(&written_frames(&healthy_writes)),
            vec![details("Limgrave")]
        );
    }

    #[test]
    fn discord_closing_an_idle_session_is_noticed_and_reconnected() {
        let (closing_pipe, _closing_writes) = FakePipe::new(&[ready_frame()]);
        let closed_by_discord = Arc::clone(&closing_pipe.closed_by_discord);
        let (healthy_pipe, _healthy_writes) = FakePipe::new(&[ready_frame()]);
        let (connector, opened) = FakeConnector::new(vec![closing_pipe, healthy_pipe]);
        let (client, events) = DiscordClient::start_with_timing(connector, fast_timing());

        client.send(connect(APPLICATION_ID));
        expect_connected(&events);
        closed_by_discord.store(true, Ordering::SeqCst);

        assert_eq!(next_event(&events), ClientEvent::Disconnected);
        expect_connected(&events);
        assert_eq!(opened.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn burst_sends_only_the_latest() {
        let mut script = vec![ready_frame()];
        script.extend((1..=6).map(|nonce| activity_reply(&nonce.to_string())));
        let (pipe, writes) = FakePipe::new(&script);
        let (connector, _opened) = FakeConnector::new(vec![pipe]);
        let (event_sender, events) = mpsc::channel();
        let mut worker = Worker::new(connector, fast_timing(), event_sender);
        let start = Instant::now();

        worker.handle_command(connect(APPLICATION_ID), start);
        expect_connected(&events);
        for update in 1..=6 {
            let activity = details(&format!("update {update}"));
            worker.handle_command(ClientCommand::SetActivity(Some(activity)), start);
        }
        for _ in 0..5 {
            assert!(matches!(next_event(&events), ClientEvent::Updated { .. }));
        }
        assert_eq!(
            next_event(&events),
            ClientEvent::Queued {
                send_in: UPDATE_WINDOW
            }
        );
        assert_eq!(sent_activities(&written_frames(&writes)).len(), 5);

        worker.run_due_work(start + UPDATE_WINDOW);
        assert!(matches!(next_event(&events), ClientEvent::Updated { .. }));
        let sent = sent_activities(&written_frames(&writes));
        assert_eq!(sent.len(), 6);
        assert_eq!(sent[5], details("update 6"));
    }

    #[test]
    fn newer_activity_replaces_the_queued_one() {
        let mut script = vec![ready_frame()];
        script.extend((1..=6).map(|nonce| activity_reply(&nonce.to_string())));
        let (pipe, writes) = FakePipe::new(&script);
        let (connector, _opened) = FakeConnector::new(vec![pipe]);
        let (event_sender, events) = mpsc::channel();
        let mut worker = Worker::new(connector, fast_timing(), event_sender);
        let start = Instant::now();

        worker.handle_command(connect(APPLICATION_ID), start);
        for update in 1..=7 {
            let activity = details(&format!("update {update}"));
            worker.handle_command(ClientCommand::SetActivity(Some(activity)), start);
        }
        worker.run_due_work(start + UPDATE_WINDOW);
        worker.run_due_work(start + UPDATE_WINDOW * 2);

        let sent = sent_activities(&written_frames(&writes));
        assert_eq!(sent.len(), 6);
        assert_eq!(sent[5], details("update 7"));
        let queued_count = events
            .try_iter()
            .filter(|event| matches!(event, ClientEvent::Queued { .. }))
            .count();
        assert_eq!(queued_count, 2);
    }

    #[test]
    fn invalid_client_id_stops_retrying() {
        let (rejecting_pipe, _rejecting_writes) =
            FakePipe::new(&[close_frame(4000, "Invalid Client ID")]);
        let (spare_pipe, _spare_writes) = FakePipe::new(&[ready_frame()]);
        let (connector, opened) = FakeConnector::new(vec![rejecting_pipe, spare_pipe]);
        let (client, events) = DiscordClient::start_with_timing(connector, fast_timing());

        client.send(connect(APPLICATION_ID));
        assert_eq!(next_event(&events), ClientEvent::Connecting { pipe: 0 });
        assert!(matches!(
            next_event(&events),
            ClientEvent::Error {
                code: Some(4000),
                ..
            }
        ));
        let several_reconnect_intervals = Duration::from_millis(250);
        assert_eq!(
            events.recv_timeout(several_reconnect_intervals),
            Err(mpsc::RecvTimeoutError::Timeout)
        );
        assert_eq!(opened.load(Ordering::SeqCst), 1);

        client.send(connect(APPLICATION_ID));
        expect_connected(&events);
    }

    #[test]
    fn missing_discord_is_offline_once_and_a_later_pipe_connects() {
        let (connector, _opened) = FakeConnector::new(Vec::new());
        let queue = connector.queue();
        let (client, events) = DiscordClient::start_with_timing(connector, fast_timing());

        client.send(connect(APPLICATION_ID));
        assert_eq!(next_event(&events), ClientEvent::Disconnected);
        let several_reconnect_intervals = Duration::from_millis(250);
        assert_eq!(
            events.recv_timeout(several_reconnect_intervals),
            Err(mpsc::RecvTimeoutError::Timeout)
        );

        let (pipe, _writes) = FakePipe::new(&[ready_frame()]);
        add_pipe(&queue, pipe);
        expect_connected(&events);
    }

    #[test]
    fn disconnect_stops_retrying_while_discord_is_missing() {
        let (connector, opened) = FakeConnector::new(Vec::new());
        let queue = connector.queue();
        let (client, events) = DiscordClient::start_with_timing(connector, fast_timing());

        client.send(connect(APPLICATION_ID));
        assert_eq!(next_event(&events), ClientEvent::Disconnected);
        client.send(ClientCommand::Disconnect);
        assert_eq!(next_event(&events), ClientEvent::Disconnected);

        let (pipe, _writes) = FakePipe::new(&[ready_frame()]);
        add_pipe(&queue, pipe);
        let several_reconnect_intervals = Duration::from_millis(250);
        assert_eq!(
            events.recv_timeout(several_reconnect_intervals),
            Err(mpsc::RecvTimeoutError::Timeout)
        );
        assert_eq!(opened.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn connect_after_disconnect_reports_offline_again() {
        let (connector, _opened) = FakeConnector::new(Vec::new());
        let (client, events) = DiscordClient::start_with_timing(connector, fast_timing());

        client.send(ClientCommand::Disconnect);
        assert_eq!(next_event(&events), ClientEvent::Disconnected);
        client.send(connect(APPLICATION_ID));
        assert_eq!(next_event(&events), ClientEvent::Disconnected);
        let several_reconnect_intervals = Duration::from_millis(250);
        assert_eq!(
            events.recv_timeout(several_reconnect_intervals),
            Err(mpsc::RecvTimeoutError::Timeout)
        );
    }

    #[test]
    fn connect_with_a_new_id_while_offline_reports_offline_again() {
        let (connector, _opened) = FakeConnector::new(Vec::new());
        let (client, events) = DiscordClient::start_with_timing(connector, fast_timing());

        client.send(connect(APPLICATION_ID));
        assert_eq!(next_event(&events), ClientEvent::Disconnected);
        client.send(connect(OTHER_APPLICATION_ID));
        assert_eq!(next_event(&events), ClientEvent::Disconnected);
        let several_reconnect_intervals = Duration::from_millis(250);
        assert_eq!(
            events.recv_timeout(several_reconnect_intervals),
            Err(mpsc::RecvTimeoutError::Timeout)
        );
    }
}
