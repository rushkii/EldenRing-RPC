use std::{
    env,
    error::Error,
    ffi::OsStr,
    fmt, fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use crate::config::{SAVE_FILE_NAME, SAVE_FOLDER_NAME};

const STEAM_ID_LENGTH: usize = 17;
const STEAM_ID_VISIBLE_DIGITS: usize = 8;
const STEAM_ID_MASK: &str = "•••••••••";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveProfile {
    pub save_path: PathBuf,
    /// The newest modification time in the profile folder: the folder itself
    /// and every file in it, so the profile being played comes first.
    pub last_activity: SystemTime,
}

/// Every Steam profile folder that holds an `ER0000.sl2`, most recently
/// active first.
/// Never empty, so `most_active` needs no `Option`.
#[derive(Debug, PartialEq, Eq)]
pub struct DetectedSaves {
    profiles_most_active_first: Vec<SaveProfile>,
}

impl DetectedSaves {
    pub fn most_active(&self) -> &SaveProfile {
        &self.profiles_most_active_first[0]
    }

    pub fn profiles(&self) -> &[SaveProfile] {
        &self.profiles_most_active_first
    }
}

#[derive(Debug)]
pub enum LocateError {
    AppDataNotSet,
    CannotListSaveRoot {
        save_root: PathBuf,
        source: io::Error,
    },
    NoSaveFound {
        save_root: PathBuf,
    },
}

impl fmt::Display for LocateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AppDataNotSet => write!(formatter, "APPDATA is not set"),
            Self::CannotListSaveRoot { save_root, source } => {
                write!(formatter, "cannot list {}: {source}", save_root.display())
            }
            Self::NoSaveFound { save_root } => write!(
                formatter,
                "no {SAVE_FILE_NAME} found under {}; pass the save path as an argument",
                save_root.display()
            ),
        }
    }
}

impl Error for LocateError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::CannotListSaveRoot { source, .. } => Some(source),
            _ => None,
        }
    }
}

pub fn default_save_root() -> Result<PathBuf, LocateError> {
    let appdata_dir = env::var_os("APPDATA").ok_or(LocateError::AppDataNotSet)?;
    Ok(Path::new(&appdata_dir).join(SAVE_FOLDER_NAME))
}

pub fn detect_saves() -> Result<DetectedSaves, LocateError> {
    detect_saves_in(&default_save_root()?)
}

/// Lists `<save_root>\<steam id>\ER0000.sl2`. Only lists folders and reads
/// metadata; never opens a save.
pub fn detect_saves_in(save_root: &Path) -> Result<DetectedSaves, LocateError> {
    let profile_folders =
        fs::read_dir(save_root).map_err(|source| LocateError::CannotListSaveRoot {
            save_root: save_root.to_path_buf(),
            source,
        })?;
    let mut profiles: Vec<SaveProfile> = profile_folders
        .filter_map(Result::ok)
        .filter(|entry| is_steam_id(&entry.file_name()))
        .filter_map(|entry| {
            let profile_folder = entry.path();
            let save_path = profile_folder.join(SAVE_FILE_NAME);
            fs::metadata(&save_path)
                .ok()?
                .is_file()
                .then(|| SaveProfile {
                    save_path,
                    last_activity: last_activity(&profile_folder),
                })
        })
        .collect();
    if profiles.is_empty() {
        return Err(LocateError::NoSaveFound {
            save_root: save_root.to_path_buf(),
        });
    }
    profiles.sort_by(|first, second| {
        second
            .last_activity
            .cmp(&first.last_activity)
            .then_with(|| first.save_path.cmp(&second.save_path))
    });
    Ok(DetectedSaves {
        profiles_most_active_first: profiles,
    })
}

/// Writing a file updates only that file's time; creating or renaming one
/// (the game replaces its save) updates the folder's. Only metadata is read.
fn last_activity(profile_folder: &Path) -> SystemTime {
    let folder_time = modified_time(fs::metadata(profile_folder));
    let newest_file_time = fs::read_dir(profile_folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| modified_time(entry.metadata()))
        .max();
    newest_file_time.map_or(folder_time, |file_time| file_time.max(folder_time))
}

fn modified_time(metadata: io::Result<fs::Metadata>) -> SystemTime {
    metadata
        .and_then(|metadata| metadata.modified())
        .unwrap_or(SystemTime::UNIX_EPOCH)
}

/// The Steam ID folder shown as its first 8 digits followed by `•`, so paths
/// can appear in the UI and in logs without the full Steam ID.
pub fn masked_path(path: &Path) -> String {
    let masked_components: Vec<String> = path
        .components()
        .map(|component| {
            let text = component.as_os_str().to_string_lossy();
            if is_steam_id(component.as_os_str()) {
                format!("{}{STEAM_ID_MASK}", &text[..STEAM_ID_VISIBLE_DIGITS])
            } else {
                text.into_owned()
            }
        })
        .collect();
    let joined: PathBuf = masked_components.iter().collect();
    joined.to_string_lossy().into_owned()
}

fn is_steam_id(folder_name: &OsStr) -> bool {
    folder_name.to_str().is_some_and(|name| {
        name.len() == STEAM_ID_LENGTH && name.bytes().all(|byte| byte.is_ascii_digit())
    })
}

#[cfg(test)]
mod tests {
    use std::{
        fs::File,
        time::{Duration, SystemTime},
    };

    use super::*;
    use crate::test_scratch::ScratchDir;

    const FIRST_FAKE_STEAM_ID: &str = "76561190000000001";
    const SECOND_FAKE_STEAM_ID: &str = "76561190000000002";

    fn create_save(save_root: &Path, profile_folder: &str, file_name: &str) -> PathBuf {
        let folder = save_root.join(profile_folder);
        fs::create_dir_all(&folder).unwrap();
        let save_path = folder.join(file_name);
        fs::write(&save_path, b"save").unwrap();
        save_path
    }

    fn set_modified(path: &Path, modified: SystemTime) {
        File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(modified)
            .unwrap();
    }

    fn save_paths(detected: &DetectedSaves) -> Vec<&Path> {
        detected
            .profiles()
            .iter()
            .map(|profile| profile.save_path.as_path())
            .collect()
    }

    #[test]
    #[cfg(windows)]
    fn masks_the_steam_id_next_to_a_non_utf8_folder() {
        use std::{ffi::OsString, os::windows::ffi::OsStringExt};

        const UNPAIRED_SURROGATE: u16 = 0xD800;
        let odd_folder = OsString::from_wide(&[u16::from(b'a'), UNPAIRED_SURROGATE]);
        let path = Path::new(r"D:\")
            .join(odd_folder)
            .join("76561190000000001")
            .join("ER0000.sl2");

        assert_eq!(
            masked_path(&path),
            "D:\\a\u{FFFD}\\76561190•••••••••\\ER0000.sl2"
        );
    }

    #[test]
    fn masks_only_the_steam_id_folder() {
        assert!(masked_path(Path::new(
            r"C:\Users\a\AppData\Roaming\EldenRing\76561190000000001\ER0000.sl2"
        ))
        .ends_with(r"EldenRing\76561190•••••••••\ER0000.sl2"));
        assert_eq!(
            masked_path(Path::new(r"D:\Backups\ER0000.sl2")),
            r"D:\Backups\ER0000.sl2"
        );
        assert_eq!(
            masked_path(Path::new(r"D:\1234567890123456\ER0000.sl2")),
            r"D:\1234567890123456\ER0000.sl2"
        );
    }

    #[test]
    fn finds_the_only_profile() {
        let scratch = ScratchDir::new("locator-single");
        let save_path = create_save(scratch.path(), FIRST_FAKE_STEAM_ID, SAVE_FILE_NAME);

        let detected = detect_saves_in(scratch.path()).unwrap();

        assert_eq!(detected.most_active().save_path, save_path);
        assert_eq!(save_paths(&detected), [save_path.as_path()]);
    }

    #[test]
    fn ignores_folders_that_are_not_steam_ids() {
        let scratch = ScratchDir::new("locator-not-steam-id");
        create_save(scratch.path(), "Backup", SAVE_FILE_NAME);
        create_save(scratch.path(), "7656119000000000x", SAVE_FILE_NAME);
        create_save(scratch.path(), "123", SAVE_FILE_NAME);

        assert!(matches!(
            detect_saves_in(scratch.path()),
            Err(LocateError::NoSaveFound { .. })
        ));
    }

    #[test]
    fn ignores_profiles_without_an_sl2_save() {
        let scratch = ScratchDir::new("locator-co2-only");
        create_save(scratch.path(), FIRST_FAKE_STEAM_ID, "ER0000.co2");
        let save_path = create_save(scratch.path(), SECOND_FAKE_STEAM_ID, SAVE_FILE_NAME);

        let detected = detect_saves_in(scratch.path()).unwrap();

        assert_eq!(save_paths(&detected), [save_path.as_path()]);
    }

    #[test]
    fn lists_every_profile_most_active_first() {
        let scratch = ScratchDir::new("locator-newest");
        let older_save = create_save(scratch.path(), FIRST_FAKE_STEAM_ID, SAVE_FILE_NAME);
        let newer_save = create_save(scratch.path(), SECOND_FAKE_STEAM_ID, SAVE_FILE_NAME);
        let now = SystemTime::now();
        set_modified(&older_save, now - Duration::from_secs(3600));
        set_modified(&newer_save, now);

        let detected = detect_saves_in(scratch.path()).unwrap();

        assert_eq!(detected.most_active().save_path, newer_save);
        assert_eq!(
            save_paths(&detected),
            [newer_save.as_path(), older_save.as_path()]
        );
    }

    #[test]
    fn empty_root_has_no_save() {
        let scratch = ScratchDir::new("locator-empty");

        assert!(matches!(
            detect_saves_in(scratch.path()),
            Err(LocateError::NoSaveFound { .. })
        ));
    }

    #[test]
    fn missing_root_cannot_be_listed() {
        let scratch = ScratchDir::new("locator-missing");

        assert!(matches!(
            detect_saves_in(&scratch.path().join("missing")),
            Err(LocateError::CannotListSaveRoot { .. })
        ));
    }

    #[test]
    fn a_newer_file_beside_the_save_marks_the_profile_as_active() {
        let scratch = ScratchDir::new("locator-active-by-folder");
        let first_save = create_save(scratch.path(), FIRST_FAKE_STEAM_ID, SAVE_FILE_NAME);
        let second_save = create_save(scratch.path(), SECOND_FAKE_STEAM_ID, SAVE_FILE_NAME);
        let now = SystemTime::now();
        set_modified(&first_save, now - Duration::from_secs(3600));
        set_modified(&second_save, now - Duration::from_secs(1800));
        let first_backup = first_save.with_file_name("ER0000.sl2.bak");
        fs::write(&first_backup, b"backup").unwrap();
        set_modified(&first_backup, now);

        let detected = detect_saves_in(scratch.path()).unwrap();

        assert_eq!(detected.most_active().save_path, first_save);
    }

    #[test]
    fn last_activity_is_the_newest_time_in_the_profile_folder() {
        let scratch = ScratchDir::new("locator-last-activity");
        let save_path = create_save(scratch.path(), FIRST_FAKE_STEAM_ID, SAVE_FILE_NAME);
        let now = SystemTime::now();
        let older = now - Duration::from_secs(7200);
        set_modified(&save_path, older);
        let cloud_file = save_path.with_file_name("steam_autocloud.vdf");
        fs::write(&cloud_file, b"cloud").unwrap();
        set_modified(&cloud_file, older + Duration::from_secs(60));

        let detected = detect_saves_in(scratch.path()).unwrap();

        // The folder itself was written just now, when the files were created.
        assert!(detected.most_active().last_activity > older + Duration::from_secs(60));
    }
}
