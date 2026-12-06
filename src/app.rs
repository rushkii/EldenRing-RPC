use std::{
    io::{self, Write},
    path::PathBuf,
};

use crate::{
    output::{
        json::{error_json, save_changed_json, JsonStyle},
        text::text_line,
        OutputMode,
    },
    pipeline::{PipelineError, ProcessedSave, SaveProcessor},
    save::{SaveFile, SlotState},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleOutcome {
    Continue,
    /// The stdout consumer is gone; the caller should stop the program.
    StdoutClosed,
}

/// CLI per-change step: run the shared pipeline, then format and emit one entry.
pub struct SaveChangeHandler {
    output_mode: OutputMode,
    text_template: String,
    processor: SaveProcessor,
}

impl SaveChangeHandler {
    pub fn new(output_mode: OutputMode, text_template: String, temp_root: PathBuf) -> Self {
        Self {
            output_mode,
            text_template,
            processor: SaveProcessor::new(temp_root),
        }
    }

    pub fn handle(&mut self, save_bytes: &[u8], stdout: &mut impl Write) -> HandleOutcome {
        match self.processor.process(save_bytes) {
            Ok(processed) => {
                if self.output_mode == OutputMode::Text {
                    report_unreadable_slots(&processed.save);
                }
                let entry = format_entry(&processed, self.output_mode, &self.text_template);
                emit_line(stdout, &entry)
            }
            Err(error) => {
                eprintln!("error: {}", error.stderr_message);
                match error_entry(&error, self.output_mode) {
                    Some(entry) => emit_line(stdout, &entry),
                    None => HandleOutcome::Continue,
                }
            }
        }
    }
}

/// One stdout entry for a parsed change, in the selected mode.
pub fn format_entry(
    processed: &ProcessedSave,
    output_mode: OutputMode,
    text_template: &str,
) -> String {
    match json_style(output_mode) {
        None => text_line(&processed.save, processed.active_slot, text_template),
        Some(style) => save_changed_json(&processed.save, processed.active_slot, style),
    }
}

/// Text mode reports errors on stderr only; JSON modes also emit an error event.
pub fn error_entry(error: &PipelineError, output_mode: OutputMode) -> Option<String> {
    json_style(output_mode).map(|style| error_json(&error.event_message, style))
}

fn json_style(output_mode: OutputMode) -> Option<JsonStyle> {
    match output_mode {
        OutputMode::Text => None,
        OutputMode::Json => Some(JsonStyle::Compact),
        OutputMode::PrettyJson => Some(JsonStyle::Pretty),
    }
}

/// Text mode has no error events on stdout, so bad slots are reported on stderr.
pub fn report_unreadable_slots(save: &SaveFile) {
    for (slot_index, state) in save.slots.iter().enumerate() {
        match state {
            SlotState::Corrupt => eprintln!("warning: slot {slot_index} is corrupt"),
            SlotState::Failed(error) => {
                eprintln!("warning: slot {slot_index} could not be parsed: {error}")
            }
            SlotState::Empty | SlotState::Parsed(_) => {}
        }
    }
}

pub fn emit_line(stdout: &mut impl Write, line: &str) -> HandleOutcome {
    let result = writeln!(stdout, "{line}").and_then(|()| stdout.flush());
    match result {
        Ok(()) => HandleOutcome::Continue,
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => HandleOutcome::StdoutClosed,
        Err(error) => {
            eprintln!("error: could not write to stdout: {error}");
            HandleOutcome::Continue
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::Value;

    use super::*;
    use crate::{
        output::text::DEFAULT_TEXT_TEMPLATE, save::test_fixture::load_fixture,
        test_scratch::ScratchDir,
    };

    struct FailingWriter {
        error_kind: io::ErrorKind,
    }

    impl Write for FailingWriter {
        fn write(&mut self, _bytes: &[u8]) -> io::Result<usize> {
            Err(io::Error::from(self.error_kind))
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::from(self.error_kind))
        }
    }

    fn run_handler(output_mode: OutputMode, test_name: &str) -> Option<String> {
        let fixture_bytes = load_fixture()?;
        let scratch = ScratchDir::new(test_name);
        let mut handler = SaveChangeHandler::new(
            output_mode,
            DEFAULT_TEXT_TEMPLATE.to_string(),
            scratch.path().to_path_buf(),
        );
        let mut sink: Vec<u8> = Vec::new();
        assert_eq!(
            handler.handle(&fixture_bytes, &mut sink),
            HandleOutcome::Continue
        );
        Some(String::from_utf8(sink).unwrap())
    }

    #[test]
    fn json_mode_writes_one_save_changed_line() {
        let Some(output) = run_handler(OutputMode::Json, "app_json") else {
            return;
        };
        assert_eq!(output.matches('\n').count(), 1);
        assert!(output.ends_with('\n'));
        let value: Value = serde_json::from_str(output.trim_end()).unwrap();
        assert_eq!(value["event"], "save_changed");
        assert_eq!(value["active_slot"], 1);
    }

    #[test]
    fn pretty_json_mode_writes_one_multiline_object() {
        let Some(output) = run_handler(OutputMode::PrettyJson, "app_pretty_json") else {
            return;
        };
        assert!(output.ends_with("}\n"));
        let value: Value = serde_json::from_str(&output).unwrap();
        assert_eq!(value["event"], "save_changed");
        assert_eq!(value["active_slot"], 1);
    }

    #[test]
    fn text_mode_writes_default_line() {
        let Some(output) = run_handler(OutputMode::Text, "app_text") else {
            return;
        };
        assert_eq!(
            output,
            "[slot 1] Kiizuha | Lv 126 | Runes 76851 | m60_49_53_00 | 63h 48m\n"
        );
    }

    #[test]
    fn unparsable_save_emits_error_json_only_in_json_mode() {
        let scratch = ScratchDir::new("app_garbage");
        let mut json_sink: Vec<u8> = Vec::new();
        SaveChangeHandler::new(
            OutputMode::Json,
            String::new(),
            scratch.path().to_path_buf(),
        )
        .handle(b"garbage", &mut json_sink);
        let mut text_sink: Vec<u8> = Vec::new();
        SaveChangeHandler::new(
            OutputMode::Text,
            String::new(),
            scratch.path().to_path_buf(),
        )
        .handle(b"garbage", &mut text_sink);

        let value: Value =
            serde_json::from_str(String::from_utf8(json_sink).unwrap().trim_end()).unwrap();
        assert_eq!(value["event"], "error");
        assert!(text_sink.is_empty());
    }

    #[test]
    fn temp_copy_failure_emits_error_json_only_in_json_mode() {
        let scratch = ScratchDir::new("app_temp_copy_failure");
        let file_as_temp_root = scratch.path().join("not-a-directory");
        fs::write(&file_as_temp_root, [0]).unwrap();

        let mut json_sink: Vec<u8> = Vec::new();
        SaveChangeHandler::new(OutputMode::Json, String::new(), file_as_temp_root.clone())
            .handle(b"any bytes", &mut json_sink);
        let mut text_sink: Vec<u8> = Vec::new();
        SaveChangeHandler::new(OutputMode::Text, String::new(), file_as_temp_root)
            .handle(b"any bytes", &mut text_sink);

        let json_output = String::from_utf8(json_sink).unwrap();
        assert_eq!(json_output.matches('\n').count(), 1);
        let value: Value = serde_json::from_str(json_output.trim_end()).unwrap();
        assert_eq!(value["event"], "error");
        assert!(value["message"]
            .as_str()
            .unwrap()
            .starts_with("could not write temp copy"));
        assert!(text_sink.is_empty());
    }

    #[test]
    fn broken_pipe_reports_stdout_closed() {
        let scratch = ScratchDir::new("app_broken_pipe");
        let mut closed_stdout = FailingWriter {
            error_kind: io::ErrorKind::BrokenPipe,
        };
        let outcome = SaveChangeHandler::new(
            OutputMode::Json,
            String::new(),
            scratch.path().to_path_buf(),
        )
        .handle(b"garbage", &mut closed_stdout);
        assert_eq!(outcome, HandleOutcome::StdoutClosed);
    }

    #[test]
    fn other_write_errors_continue() {
        let mut failing_stdout = FailingWriter {
            error_kind: io::ErrorKind::Other,
        };
        assert_eq!(
            emit_line(&mut failing_stdout, "line"),
            HandleOutcome::Continue
        );
    }
}
