use std::path::{Path, PathBuf};

use crate::save_locator::{DetectedSaves, LocateError};

const NOT_FOUND_MESSAGE: &str = r"No ER0000.sl2 under %APPDATA%\EldenRing. Choose the file, or start the game once so it creates one.";
const UNSUPPORTED_SAVE_HINT: &str = " Only PC .sl2 saves are supported.";

/// The five states of the save file bar (`docs/ui/save-path-bar.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveSource {
    Detected {
        path: PathBuf,
    },
    SeveralProfiles {
        profiles: Vec<PathBuf>,
        selected: usize,
    },
    NotFound {
        message: String,
    },
    Manual {
        path: PathBuf,
    },
    Unreadable {
        path: PathBuf,
        message: String,
    },
}

impl SaveSource {
    pub fn watched_path(&self) -> Option<&Path> {
        match self {
            Self::Detected { path } | Self::Manual { path } | Self::Unreadable { path, .. } => {
                Some(path)
            }
            Self::SeveralProfiles { profiles, selected } => {
                profiles.get(*selected).map(PathBuf::as_path)
            }
            Self::NotFound { .. } => None,
        }
    }

    /// The path the CLI needs to watch the same file; `None` when its own
    /// detection (most active profile) already picks it.
    pub fn cli_save_path(&self) -> Option<&Path> {
        match self {
            Self::Detected { .. } | Self::NotFound { .. } => None,
            Self::SeveralProfiles { selected: 0, .. } => None,
            _ => self.watched_path(),
        }
    }

    /// The file exists but is not a save the parser understands.
    pub fn into_unreadable(self, parser_message: String) -> SaveSource {
        match self.watched_path() {
            Some(path) => SaveSource::Unreadable {
                path: path.to_path_buf(),
                message: format!("{parser_message}.{UNSUPPORTED_SAVE_HINT}"),
            },
            None => self,
        }
    }
}

/// A manual path wins while the file exists; otherwise detection decides.
pub fn resolve_save_source(
    manual_path: Option<&Path>,
    selected_profile: Option<&Path>,
    detection: Result<DetectedSaves, LocateError>,
) -> SaveSource {
    if let Some(manual_path) = manual_path.filter(|path| path.is_file()) {
        return SaveSource::Manual {
            path: manual_path.to_path_buf(),
        };
    }
    let Ok(detected) = detection else {
        return SaveSource::NotFound {
            message: NOT_FOUND_MESSAGE.to_string(),
        };
    };
    let profiles: Vec<PathBuf> = detected
        .profiles()
        .iter()
        .map(|profile| profile.save_path.clone())
        .collect();
    if profiles.len() == 1 {
        return SaveSource::Detected {
            path: detected.most_active().save_path.clone(),
        };
    }
    let selected = selected_profile
        .and_then(|selected_path| profiles.iter().position(|path| path == selected_path))
        .unwrap_or(0);
    SaveSource::SeveralProfiles { profiles, selected }
}

/// Whether a fresh detection found the player on another profile. A manual or
/// unreadable save is never switched away, and a pinned profile resolves to
/// itself, so neither moves.
pub fn moved_to_another_profile(current: &SaveSource, fresh: &SaveSource) -> bool {
    let follows_detection = |source: &SaveSource| {
        matches!(
            source,
            SaveSource::Detected { .. } | SaveSource::SeveralProfiles { .. }
        )
    };
    follows_detection(current)
        && follows_detection(fresh)
        && current.watched_path() != fresh.watched_path()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileChoice {
    /// Profile 1 is always the active one, so choosing it means "follow".
    FollowActive,
    Pin(PathBuf),
}

pub fn profile_choice(profiles: &[PathBuf], index: usize) -> Option<ProfileChoice> {
    match index {
        0 if !profiles.is_empty() => Some(ProfileChoice::FollowActive),
        _ => profiles.get(index).cloned().map(ProfileChoice::Pin),
    }
}

pub fn profile_label(index: usize) -> String {
    if index == 0 {
        "Profile 1 (active)".to_string()
    } else {
        format!("Profile {}", index + 1)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs::{self, File},
        time::{Duration, SystemTime},
    };

    use super::*;
    use crate::{save_locator::detect_saves_in, test_scratch::ScratchDir};

    const FIRST_FAKE_STEAM_ID: &str = "76561190000000001";
    const SECOND_FAKE_STEAM_ID: &str = "76561190000000002";

    fn create_save(save_root: &Path, steam_id: &str, age: Duration) -> PathBuf {
        let folder = save_root.join(steam_id);
        fs::create_dir_all(&folder).unwrap();
        let save_path = folder.join("ER0000.sl2");
        fs::write(&save_path, b"save").unwrap();
        File::options()
            .write(true)
            .open(&save_path)
            .unwrap()
            .set_modified(SystemTime::now() - age)
            .unwrap();
        save_path
    }

    #[test]
    fn cli_names_the_save_only_when_detection_would_pick_another() {
        let first = PathBuf::from(r"C:\EldenRing\76561190000000001\ER0000.sl2");
        let second = PathBuf::from(r"C:\EldenRing\76561190000000002\ER0000.sl2");
        let profiles = vec![first.clone(), second.clone()];

        assert_eq!(
            SaveSource::Detected {
                path: first.clone()
            }
            .cli_save_path(),
            None
        );
        assert_eq!(
            SaveSource::SeveralProfiles {
                profiles: profiles.clone(),
                selected: 0
            }
            .cli_save_path(),
            None
        );
        assert_eq!(
            SaveSource::SeveralProfiles {
                profiles,
                selected: 1
            }
            .cli_save_path(),
            Some(second.as_path())
        );
        assert_eq!(
            SaveSource::Manual {
                path: first.clone()
            }
            .cli_save_path(),
            Some(first.as_path())
        );
    }

    #[test]
    fn one_profile_is_detected() {
        let scratch = ScratchDir::new("source_one");
        let save_path = create_save(scratch.path(), FIRST_FAKE_STEAM_ID, Duration::ZERO);

        let source = resolve_save_source(None, None, detect_saves_in(scratch.path()));

        assert_eq!(source, SaveSource::Detected { path: save_path });
    }

    #[test]
    fn two_profiles_select_the_most_active_by_default() {
        let scratch = ScratchDir::new("source_two");
        let older = create_save(
            scratch.path(),
            FIRST_FAKE_STEAM_ID,
            Duration::from_secs(3600),
        );
        let newer = create_save(scratch.path(), SECOND_FAKE_STEAM_ID, Duration::ZERO);

        let source = resolve_save_source(None, None, detect_saves_in(scratch.path()));

        assert_eq!(
            source,
            SaveSource::SeveralProfiles {
                profiles: vec![newer.clone(), older],
                selected: 0
            }
        );
        assert_eq!(source.watched_path(), Some(newer.as_path()));
    }

    #[test]
    fn selected_profile_is_honoured() {
        let scratch = ScratchDir::new("source_selected");
        let older = create_save(
            scratch.path(),
            FIRST_FAKE_STEAM_ID,
            Duration::from_secs(3600),
        );
        create_save(scratch.path(), SECOND_FAKE_STEAM_ID, Duration::ZERO);

        let source = resolve_save_source(None, Some(&older), detect_saves_in(scratch.path()));

        assert_eq!(source.watched_path(), Some(older.as_path()));
    }

    #[test]
    fn missing_root_is_not_found() {
        let scratch = ScratchDir::new("source_missing");

        let source =
            resolve_save_source(None, None, detect_saves_in(&scratch.path().join("missing")));

        assert_eq!(
            source,
            SaveSource::NotFound {
                message: r"No ER0000.sl2 under %APPDATA%\EldenRing. Choose the file, or start the game once so it creates one.".to_string()
            }
        );
        assert_eq!(source.watched_path(), None);
    }

    #[test]
    fn manual_path_wins_while_it_exists() {
        let scratch = ScratchDir::new("source_manual");
        create_save(scratch.path(), FIRST_FAKE_STEAM_ID, Duration::ZERO);
        let manual = scratch.path().join("backup.sl2");
        fs::write(&manual, b"save").unwrap();

        let source = resolve_save_source(Some(&manual), None, detect_saves_in(scratch.path()));

        assert_eq!(source, SaveSource::Manual { path: manual });
    }

    #[test]
    fn stale_manual_path_falls_back_to_detection() {
        let scratch = ScratchDir::new("source_stale_manual");
        let detected = create_save(scratch.path(), FIRST_FAKE_STEAM_ID, Duration::ZERO);
        let gone = scratch.path().join("deleted.sl2");

        let source = resolve_save_source(Some(&gone), None, detect_saves_in(scratch.path()));

        assert_eq!(source, SaveSource::Detected { path: detected });
    }

    #[test]
    fn unreadable_keeps_path_and_explains_scope() {
        let source = SaveSource::Manual {
            path: PathBuf::from(r"D:\Downloads\ER0000.co2"),
        }
        .into_unreadable("BND4 at offset 0x0: bad magic".to_string());

        assert_eq!(
            source,
            SaveSource::Unreadable {
                path: PathBuf::from(r"D:\Downloads\ER0000.co2"),
                message: "BND4 at offset 0x0: bad magic. Only PC .sl2 saves are supported."
                    .to_string()
            }
        );
    }

    fn several(profiles: &[&PathBuf], selected: usize) -> SaveSource {
        SaveSource::SeveralProfiles {
            profiles: profiles.iter().map(|path| (*path).clone()).collect(),
            selected,
        }
    }

    #[test]
    fn a_profile_that_became_active_is_followed() {
        let first = PathBuf::from(r"C:\EldenRing\76561190000000001\ER0000.sl2");
        let second = PathBuf::from(r"C:\EldenRing\76561190000000002\ER0000.sl2");

        let watching = several(&[&first, &second], 0);
        let fresh = several(&[&second, &first], 0);

        assert!(moved_to_another_profile(&watching, &fresh));
    }

    #[test]
    fn the_same_profile_still_active_is_not_a_move() {
        let first = PathBuf::from(r"C:\EldenRing\76561190000000001\ER0000.sl2");
        let second = PathBuf::from(r"C:\EldenRing\76561190000000002\ER0000.sl2");

        assert!(!moved_to_another_profile(
            &several(&[&first, &second], 0),
            &several(&[&first, &second], 0)
        ));
        // A pinned profile resolves to itself even when another is newer.
        assert!(!moved_to_another_profile(
            &several(&[&first, &second], 1),
            &several(&[&second, &first], 0)
        ));
    }

    #[test]
    fn a_new_profile_folder_that_is_active_is_followed() {
        let first = PathBuf::from(r"C:\EldenRing\76561190000000001\ER0000.sl2");
        let second = PathBuf::from(r"C:\EldenRing\76561190000000002\ER0000.sl2");

        assert!(moved_to_another_profile(
            &SaveSource::Detected {
                path: first.clone()
            },
            &several(&[&second, &first], 0)
        ));
    }

    #[test]
    fn a_manual_or_unreadable_save_is_never_switched_away() {
        let first = PathBuf::from(r"C:\EldenRing\76561190000000001\ER0000.sl2");
        let second = PathBuf::from(r"C:\EldenRing\76561190000000002\ER0000.sl2");
        let fresh = several(&[&second, &first], 0);

        assert!(!moved_to_another_profile(
            &SaveSource::Manual {
                path: first.clone()
            },
            &fresh
        ));
        assert!(!moved_to_another_profile(
            &SaveSource::Unreadable {
                path: first.clone(),
                message: "bad magic".into()
            },
            &fresh
        ));
    }

    #[test]
    fn choosing_the_active_profile_follows_detection_and_others_pin() {
        let first = PathBuf::from(r"C:\EldenRing\76561190000000001\ER0000.sl2");
        let second = PathBuf::from(r"C:\EldenRing\76561190000000002\ER0000.sl2");
        let profiles = [first, second.clone()];

        assert_eq!(
            profile_choice(&profiles, 0),
            Some(ProfileChoice::FollowActive)
        );
        assert_eq!(
            profile_choice(&profiles, 1),
            Some(ProfileChoice::Pin(second))
        );
        assert_eq!(profile_choice(&profiles, 2), None);
    }

    #[test]
    fn the_first_profile_is_labelled_active() {
        assert_eq!(profile_label(0), "Profile 1 (active)");
        assert_eq!(profile_label(1), "Profile 2");
    }
}
