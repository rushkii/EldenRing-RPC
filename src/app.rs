use std::{fs, io::Write, path::PathBuf};

use crate::{
    active_slot::ActiveSlotTracker,
    cli::OutputMode,
    output::{
        json::{error_json, save_changed_json, JsonStyle},
        text::text_line,
    },
    save::{SaveFile, SlotState},
    temp_copy::write_temp_copy,
};

/// Runs the per-change pipeline: temp copy, re-read, parse, format, emit.
pub struct SaveChangeHandler {
    output_mode: OutputMode,
    text_template: String,
    temp_root: PathBuf,
    tracker: ActiveSlotTracker,
}

impl SaveChangeHandler {
    pub fn new(output_mode: OutputMode, text_template: String, temp_root: PathBuf) -> Self {
        Self {
            output_mode,
            text_template,
            temp_root,
            tracker: ActiveSlotTracker::new(),
        }
    }

    pub fn handle(&mut self, save_bytes: &[u8], stdout: &mut impl Write) {
        let copy_path = match write_temp_copy(save_bytes, &self.temp_root) {
            Ok(copy_path) => copy_path,
            Err(error) => {
                eprintln!("error: could not write temp copy: {error}");
                return;
            }
        };
        let copied_bytes = match fs::read(&copy_path) {
            Ok(copied_bytes) => copied_bytes,
            Err(error) => {
                eprintln!("error: could not read temp copy: {error}");
                return;
            }
        };
        let save = match SaveFile::parse(&copied_bytes) {
            Ok(save) => save,
            Err(error) => {
                eprintln!("error: could not parse save: {error}");
                if let Some(style) = json_style(self.output_mode) {
                    emit_line(stdout, &error_json(&error.to_string(), style));
                }
                return;
            }
        };
        let active_slot = self.tracker.update(&copied_bytes, &save);
        let line = match self.output_mode {
            OutputMode::Text => {
                report_unreadable_slots(&save);
                text_line(&save, active_slot, &self.text_template)
            }
            OutputMode::Json | OutputMode::PrettyJson => {
                let style = json_style(self.output_mode).expect("JSON modes have a style");
                save_changed_json(&save, active_slot, style)
            }
        };
        emit_line(stdout, &line);
    }
}

fn json_style(output_mode: OutputMode) -> Option<JsonStyle> {
    match output_mode {
        OutputMode::Text => None,
        OutputMode::Json => Some(JsonStyle::Compact),
        OutputMode::PrettyJson => Some(JsonStyle::Pretty),
    }
}

fn report_unreadable_slots(save: &SaveFile) {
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

fn emit_line(stdout: &mut impl Write, line: &str) {
    let result = writeln!(stdout, "{line}").and_then(|()| stdout.flush());
    if let Err(error) = result {
        eprintln!("error: could not write to stdout: {error}");
    }
}

#[cfg(test)]
mod tests {
    use std::{env, process};

    use serde_json::Value;

    use super::*;
    use crate::{output::text::DEFAULT_TEXT_TEMPLATE, save::test_fixture::load_fixture};

    fn unique_temp_root(test_name: &str) -> PathBuf {
        env::temp_dir().join(format!("eldenring-rpc-app-{}-{test_name}", process::id()))
    }

    fn run_handler(output_mode: OutputMode, test_name: &str) -> Option<String> {
        let fixture_bytes = load_fixture()?;
        let temp_root = unique_temp_root(test_name);
        let mut handler = SaveChangeHandler::new(
            output_mode,
            DEFAULT_TEXT_TEMPLATE.to_string(),
            temp_root.clone(),
        );
        let mut sink: Vec<u8> = Vec::new();
        handler.handle(&fixture_bytes, &mut sink);
        let _ = fs::remove_dir_all(&temp_root);
        Some(String::from_utf8(sink).unwrap())
    }

    #[test]
    fn json_mode_writes_one_save_changed_line() {
        let Some(output) = run_handler(OutputMode::Json, "json") else {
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
        let Some(output) = run_handler(OutputMode::PrettyJson, "pretty-json") else {
            return;
        };
        assert!(output.ends_with("}\n"));
        let value: Value = serde_json::from_str(&output).unwrap();
        assert_eq!(value["event"], "save_changed");
        assert_eq!(value["active_slot"], 1);
    }

    #[test]
    fn text_mode_writes_default_line() {
        let Some(output) = run_handler(OutputMode::Text, "text") else {
            return;
        };
        assert_eq!(
            output,
            "[slot 1] Kiizuha | Lv 126 | Runes 76851 | m60_49_53_00 | 63h 48m\n"
        );
    }

    #[test]
    fn unparsable_save_emits_error_json_only_in_json_mode() {
        let temp_root = unique_temp_root("garbage");
        let mut json_sink: Vec<u8> = Vec::new();
        SaveChangeHandler::new(OutputMode::Json, String::new(), temp_root.clone())
            .handle(b"garbage", &mut json_sink);
        let mut text_sink: Vec<u8> = Vec::new();
        SaveChangeHandler::new(OutputMode::Text, String::new(), temp_root.clone())
            .handle(b"garbage", &mut text_sink);
        let _ = fs::remove_dir_all(&temp_root);

        let value: Value =
            serde_json::from_str(String::from_utf8(json_sink).unwrap().trim_end()).unwrap();
        assert_eq!(value["event"], "error");
        assert!(text_sink.is_empty());
    }
}
