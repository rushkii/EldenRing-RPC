//! The watcher only sees writes, so the workspace polls whether the save is
//! still there, and whether one has appeared while none was found.

use std::path::Path;

use crate::gui::save_source::SaveSource;

/// The game may replace the save by delete + rename; one missing check inside
/// that gap must not drop the file.
const MISSES_BEFORE_RESOLVING: u32 = 2;

#[derive(Debug, Default)]
pub struct PresenceCheck {
    consecutive_misses: u32,
}

impl PresenceCheck {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the save source should be resolved again on this tick.
    pub fn should_resolve(
        &mut self,
        save_source: &SaveSource,
        file_exists: impl Fn(&Path) -> bool,
    ) -> bool {
        let Some(watched_path) = save_source.watched_path() else {
            return matches!(save_source, SaveSource::NotFound { .. });
        };
        if file_exists(watched_path) {
            self.consecutive_misses = 0;
            return false;
        }
        self.consecutive_misses += 1;
        if self.consecutive_misses < MISSES_BEFORE_RESOLVING {
            return false;
        }
        self.consecutive_misses = 0;
        true
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn detected() -> SaveSource {
        SaveSource::Detected {
            path: PathBuf::from(r"C:\saves\ER0000.sl2"),
        }
    }

    #[test]
    fn one_missing_check_is_tolerated() {
        let mut presence = PresenceCheck::new();

        assert!(!presence.should_resolve(&detected(), |_| false));
        assert!(presence.should_resolve(&detected(), |_| false));
    }

    #[test]
    fn a_present_file_resets_the_count() {
        let mut presence = PresenceCheck::new();

        assert!(!presence.should_resolve(&detected(), |_| false));
        assert!(!presence.should_resolve(&detected(), |_| true));
        assert!(!presence.should_resolve(&detected(), |_| false));
    }

    #[test]
    fn not_found_detects_again_on_every_tick() {
        let mut presence = PresenceCheck::new();
        let not_found = SaveSource::NotFound {
            message: String::new(),
        };

        assert!(presence.should_resolve(&not_found, |_| false));
        assert!(presence.should_resolve(&not_found, |_| false));
    }
}
