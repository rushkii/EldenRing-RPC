use std::io::Write;

use crate::app::{emit_line, HandleOutcome};

/// The GUI's stdout: unlike the CLI, a closed pipe only stops the output.
pub struct StdoutSink {
    closed: bool,
}

impl StdoutSink {
    pub fn new() -> Self {
        Self { closed: false }
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn write_entry(&mut self, line: &str, stdout: &mut impl Write) {
        if self.closed {
            return;
        }
        if emit_line(stdout, line) == HandleOutcome::StdoutClosed {
            self.closed = true;
            eprintln!("stdout was closed; the GUI keeps running without stdout output");
        }
    }
}

impl Default for StdoutSink {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, Write};

    use super::*;

    struct ClosedPipe;

    impl Write for ClosedPipe {
        fn write(&mut self, _bytes: &[u8]) -> io::Result<usize> {
            Err(io::Error::from(io::ErrorKind::BrokenPipe))
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::from(io::ErrorKind::BrokenPipe))
        }
    }

    #[test]
    fn writes_one_line_per_entry() {
        let mut sink = StdoutSink::new();
        let mut stdout: Vec<u8> = Vec::new();
        sink.write_entry("first", &mut stdout);
        sink.write_entry("second", &mut stdout);
        assert_eq!(stdout, b"first\nsecond\n");
    }

    #[test]
    fn broken_pipe_stops_writing_but_not_the_app() {
        let mut sink = StdoutSink::new();
        sink.write_entry("lost", &mut ClosedPipe);
        assert!(sink.is_closed());

        let mut later_stdout: Vec<u8> = Vec::new();
        sink.write_entry("never written", &mut later_stdout);
        assert!(later_stdout.is_empty());
    }
}
