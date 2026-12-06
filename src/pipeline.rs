use std::{fs, path::PathBuf};

use crate::{active_slot::ActiveSlotTracker, save::SaveFile, temp_copy::write_temp_copy};

#[derive(Debug, Clone, PartialEq)]
pub struct ProcessedSave {
    pub save: SaveFile,
    pub active_slot: Option<usize>,
}

/// Why a change could not be read. The stderr message adds context for humans;
/// the event message is what JSON `error` events and the GUI show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineError {
    pub stderr_message: String,
    pub event_message: String,
}

impl PipelineError {
    fn same_message(message: String) -> Self {
        Self {
            stderr_message: message.clone(),
            event_message: message,
        }
    }
}

/// Per-change pipeline shared by the CLI and the GUI: temp copy, re-read,
/// parse, pick the active slot.
pub struct SaveProcessor {
    temp_root: PathBuf,
    tracker: ActiveSlotTracker,
}

impl SaveProcessor {
    pub fn new(temp_root: PathBuf) -> Self {
        Self {
            temp_root,
            tracker: ActiveSlotTracker::new(),
        }
    }

    pub fn process(&mut self, save_bytes: &[u8]) -> Result<ProcessedSave, PipelineError> {
        let copy_path = write_temp_copy(save_bytes, &self.temp_root).map_err(|error| {
            PipelineError::same_message(format!("could not write temp copy: {error}"))
        })?;
        let copied_bytes = fs::read(&copy_path).map_err(|error| {
            PipelineError::same_message(format!("could not read temp copy: {error}"))
        })?;
        let save = SaveFile::parse(&copied_bytes).map_err(|error| PipelineError {
            stderr_message: format!("could not parse save: {error}"),
            event_message: error.to_string(),
        })?;
        let active_slot = self.tracker.update(&copied_bytes, &save);
        Ok(ProcessedSave { save, active_slot })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{save::test_fixture::load_fixture, test_scratch::ScratchDir};

    #[test]
    fn garbage_bytes_report_wrong_file_size() {
        let scratch = ScratchDir::new("pipeline_garbage");
        let mut processor = SaveProcessor::new(scratch.path().to_path_buf());

        let error = processor.process(&[0u8; 16]).unwrap_err();

        assert!(
            error.event_message.contains("wrong file size 16"),
            "{}",
            error.event_message
        );
        assert!(error.stderr_message.starts_with("could not parse save: "));
    }

    #[test]
    fn fixture_picks_slot_1() {
        let Some(fixture_bytes) = load_fixture() else {
            return;
        };
        let scratch = ScratchDir::new("pipeline_fixture");
        let mut processor = SaveProcessor::new(scratch.path().to_path_buf());

        let processed = processor.process(&fixture_bytes).unwrap();

        assert_eq!(processed.active_slot, Some(1));
        assert!(processed.save.slot(1).is_some());
    }
}
