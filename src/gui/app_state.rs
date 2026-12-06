use std::time::{Duration, SystemTime};

use crate::{
    discord::activity::BuiltActivity,
    gui::{
        discord_status::DiscordStatus, save_feed::SaveEvent, save_source::SaveSource,
        settings::GuiSettings,
    },
    pipeline::{PipelineError, PipelineErrorKind, ProcessedSave},
    save::slot::CharacterSlot,
};

const PARSE_ERROR_LABEL: &str = "Parse error: ";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Stdout,
    Discord,
    Settings,
}

/// The single GUI model (`docs/gui/architecture.md`).
pub struct AppState {
    pub save_source: SaveSource,
    pub last_change: Option<SystemTime>,
    pub save: Option<ProcessedSave>,
    pub stale: bool,
    pub last_error: Option<String>,
    pub settings: GuiSettings,
    pub page: Page,
    pub discord: DiscordStatus,
    /// The last activity built from the active slot, sent or not.
    pub presence: BuiltActivity,
    pub presence_updated_at: Option<SystemTime>,
    pub presence_queued_for: Option<Duration>,
    pub connected_at: Option<SystemTime>,
    /// Set by Connect (auto or user), cleared by Disconnect: whether a lost
    /// connection should be retried. The page shows Disconnect while it is set.
    pub discord_connection_wanted: bool,
    /// From the 5 s process-list check.
    pub game_running: bool,
    pub app_started_at: SystemTime,
    /// The resolved source a parse failure replaced, restored on the next success.
    source_before_failure: Option<SaveSource>,
}

impl AppState {
    pub fn new(save_source: SaveSource, settings: GuiSettings) -> Self {
        Self {
            save_source,
            last_change: None,
            save: None,
            stale: false,
            last_error: None,
            settings,
            page: Page::Stdout,
            discord: DiscordStatus::Offline,
            presence: BuiltActivity::default(),
            presence_updated_at: None,
            presence_queued_for: None,
            connected_at: None,
            discord_connection_wanted: false,
            game_running: false,
            app_started_at: SystemTime::now(),
            source_before_failure: None,
        }
    }

    /// A failed change keeps the last good save on screen, marked stale.
    pub fn apply(&mut self, event: SaveEvent) {
        match event {
            SaveEvent::Changed { processed, at } => {
                if let Some(source) = self.source_before_failure.take() {
                    self.save_source = source;
                }
                self.save = Some(processed);
                self.stale = false;
                self.last_error = None;
                self.last_change = Some(at);
            }
            SaveEvent::Failed { error, at } => {
                self.record_failure(error);
                self.last_change = Some(at);
            }
        }
    }

    /// Returns whether the watched file changed; a new file starts with no
    /// character, so the old one is never shown as if it were current.
    pub fn switch_source(&mut self, save_source: SaveSource) -> bool {
        let file_changed = save_source.watched_path() != self.save_source.watched_path();
        self.save_source = save_source;
        self.source_before_failure = None;
        if file_changed {
            self.save = None;
            self.stale = false;
            self.last_error = None;
            self.last_change = None;
            self.set_presence(BuiltActivity::default());
        }
        file_changed
    }

    /// A new build supersedes whatever the client had queued.
    pub fn set_presence(&mut self, presence: BuiltActivity) {
        self.presence = presence;
        self.presence_queued_for = None;
    }

    pub fn active_slot(&self) -> Option<&CharacterSlot> {
        let processed = self.save.as_ref()?;
        processed.save.slot(processed.active_slot?)
    }

    fn record_failure(&mut self, error: PipelineError) {
        if self.save.is_some() {
            self.stale = true;
        } else if error.kind == PipelineErrorKind::Parse && self.source_before_failure.is_none() {
            let unreadable = self
                .save_source
                .clone()
                .into_unreadable(error.event_message.clone());
            self.source_before_failure = Some(std::mem::replace(&mut self.save_source, unreadable));
        }
        self.last_error = Some(match error.kind {
            PipelineErrorKind::Parse => format!("{PARSE_ERROR_LABEL}{}", error.event_message),
            PipelineErrorKind::TempCopy => error.event_message,
        });
    }
}

#[cfg(test)]
mod tests {
    use std::{path::PathBuf, time::Duration};

    use serde_json::json;

    use super::*;
    use crate::{
        discord::activity::{BuiltActivity, ResolvedLengths},
        gui::{save_source::SaveSource, settings::GuiSettings},
        pipeline::{PipelineErrorKind, SaveProcessor},
        save::test_fixture::load_fixture,
        test_scratch::ScratchDir,
    };

    fn temp_copy_error() -> PipelineError {
        PipelineError {
            kind: PipelineErrorKind::TempCopy,
            stderr_message: "could not write temp copy: disk full".to_string(),
            event_message: "could not write temp copy: disk full".to_string(),
        }
    }

    fn parse_error() -> PipelineError {
        PipelineError {
            kind: PipelineErrorKind::Parse,
            stderr_message: "could not parse save: BND4 at offset 0x0: bad magic".to_string(),
            event_message: "BND4 at offset 0x0: bad magic".to_string(),
        }
    }

    fn detected_state() -> AppState {
        AppState::new(
            SaveSource::Detected {
                path: PathBuf::from(r"C:\saves\ER0000.sl2"),
            },
            GuiSettings::default(),
        )
    }

    #[test]
    fn switching_to_another_file_clears_the_old_character() {
        let Some(fixture_bytes) = load_fixture() else {
            return;
        };
        let scratch = ScratchDir::new("app_state_switch");
        let processed = SaveProcessor::new(scratch.path().to_path_buf())
            .process(&fixture_bytes)
            .unwrap();
        let mut state = detected_state();
        state.apply(SaveEvent::Changed {
            processed,
            at: SystemTime::UNIX_EPOCH,
        });
        let same_file = state.save_source.clone();

        assert!(!state.switch_source(same_file));
        assert!(state.save.is_some());

        let other_file = SaveSource::Manual {
            path: PathBuf::from(r"D:\Backups\ER0000.sl2"),
        };
        assert!(state.switch_source(other_file.clone()));
        assert_eq!(state.save_source, other_file);
        assert!(state.save.is_none());
        assert!(!state.stale);
        assert!(state.last_change.is_none());
        assert!(state.last_error.is_none());
    }

    fn built_presence(details: &str) -> BuiltActivity {
        BuiltActivity {
            activity: Some(json!({ "details": details })),
            warnings: vec!["State is empty, so Discord will not show it.".to_string()],
            lengths: ResolvedLengths {
                details: details.chars().count(),
                state: 0,
            },
        }
    }

    #[test]
    fn set_presence_stores_the_build_and_clears_the_queue() {
        let mut state = detected_state();
        state.presence_queued_for = Some(Duration::from_secs(3));
        let presence = built_presence("Limgrave");

        state.set_presence(presence.clone());

        assert_eq!(state.presence, presence);
        assert!(state.presence_queued_for.is_none());
    }

    #[test]
    fn switching_source_clears_the_presence() {
        let mut state = detected_state();
        state.set_presence(built_presence("Limgrave"));
        state.presence_queued_for = Some(Duration::from_secs(3));

        let other_file = SaveSource::Manual {
            path: PathBuf::from(r"D:\Backups\ER0000.sl2"),
        };
        assert!(state.switch_source(other_file));

        assert!(state.presence.activity.is_none());
        assert!(state.presence_queued_for.is_none());
    }

    #[test]
    fn first_failure_marks_source_unreadable() {
        let mut state = detected_state();

        state.apply(SaveEvent::Failed {
            error: parse_error(),
            at: SystemTime::UNIX_EPOCH,
        });

        assert!(matches!(state.save_source, SaveSource::Unreadable { .. }));
        assert!(!state.stale);
        assert_eq!(
            state.last_error.as_deref(),
            Some("Parse error: BND4 at offset 0x0: bad magic")
        );
        assert!(state.active_slot().is_none());
    }

    #[test]
    fn success_after_a_first_failure_restores_the_source() {
        let Some(fixture_bytes) = load_fixture() else {
            return;
        };
        let scratch = ScratchDir::new("app_state_recover");
        let processed = SaveProcessor::new(scratch.path().to_path_buf())
            .process(&fixture_bytes)
            .unwrap();
        let mut state = detected_state();
        let original_source = state.save_source.clone();
        state.apply(SaveEvent::Failed {
            error: parse_error(),
            at: SystemTime::UNIX_EPOCH,
        });
        assert!(matches!(state.save_source, SaveSource::Unreadable { .. }));

        state.apply(SaveEvent::Changed {
            processed,
            at: SystemTime::UNIX_EPOCH,
        });

        assert_eq!(state.save_source, original_source);
        assert!(state.last_error.is_none());
    }

    #[test]
    fn temp_copy_failure_does_not_call_the_file_unreadable() {
        let mut state = detected_state();

        state.apply(SaveEvent::Failed {
            error: temp_copy_error(),
            at: SystemTime::UNIX_EPOCH,
        });

        assert!(matches!(state.save_source, SaveSource::Detected { .. }));
        assert_eq!(
            state.last_error.as_deref(),
            Some("could not write temp copy: disk full")
        );
    }

    #[test]
    fn failure_keeps_last_good_save_and_marks_stale() {
        let Some(fixture_bytes) = load_fixture() else {
            return;
        };
        let scratch = ScratchDir::new("app_state_stale");
        let processed = SaveProcessor::new(scratch.path().to_path_buf())
            .process(&fixture_bytes)
            .unwrap();
        let mut state = detected_state();
        state.apply(SaveEvent::Changed {
            processed,
            at: SystemTime::UNIX_EPOCH,
        });
        assert_eq!(state.active_slot().map(|slot| slot.slot_index), Some(1));

        state.apply(SaveEvent::Failed {
            error: parse_error(),
            at: SystemTime::UNIX_EPOCH,
        });

        assert!(state.stale);
        assert!(matches!(state.save_source, SaveSource::Detected { .. }));
        assert_eq!(state.active_slot().map(|slot| slot.slot_index), Some(1));
    }
}
