use std::{
    env,
    error::Error,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use crate::config::{SAVE_FILE_NAME, SAVE_FOLDER_NAME};

const STEAM_ID_LENGTH: usize = 17;

#[derive(Debug, PartialEq, Eq)]
pub struct LocatedSave {
    pub path: PathBuf,
    pub profile_count: usize,
}

pub fn default_save_path() -> Result<LocatedSave, Box<dyn Error>> {
    let appdata_dir = env::var_os("APPDATA").ok_or("APPDATA is not set")?;
    find_save_in(&Path::new(&appdata_dir).join(SAVE_FOLDER_NAME))
}

/// Picks `<save_root>\<steam id>\ER0000.sl2`; with several profiles, the most
/// recently written save wins. Only lists folders and reads metadata.
pub fn find_save_in(save_root: &Path) -> Result<LocatedSave, Box<dyn Error>> {
    let profile_folders = fs::read_dir(save_root)
        .map_err(|error| format!("cannot list {}: {error}", save_root.display()))?;
    let mut saves: Vec<(SystemTime, PathBuf)> = profile_folders
        .filter_map(Result::ok)
        .filter(|entry| is_steam_id(&entry.file_name()))
        .filter_map(|entry| {
            let save_path = entry.path().join(SAVE_FILE_NAME);
            let metadata = fs::metadata(&save_path).ok()?;
            let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            metadata.is_file().then_some((modified, save_path))
        })
        .collect();
    let profile_count = saves.len();
    saves.sort_by(|newer, older| older.0.cmp(&newer.0).then_with(|| newer.1.cmp(&older.1)));
    let (_, path) = saves.into_iter().next().ok_or_else(|| {
        format!(
            "no {SAVE_FILE_NAME} found under {}; pass the save path as an argument",
            save_root.display()
        )
    })?;
    Ok(LocatedSave {
        path,
        profile_count,
    })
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

    #[test]
    fn finds_the_only_profile() {
        let scratch = ScratchDir::new("locator-single");
        let save_path = create_save(scratch.path(), FIRST_FAKE_STEAM_ID, SAVE_FILE_NAME);

        let located = find_save_in(scratch.path()).unwrap();

        assert_eq!(
            located,
            LocatedSave {
                path: save_path,
                profile_count: 1
            }
        );
    }

    #[test]
    fn ignores_folders_that_are_not_steam_ids() {
        let scratch = ScratchDir::new("locator-not-steam-id");
        create_save(scratch.path(), "Backup", SAVE_FILE_NAME);
        create_save(scratch.path(), "7656119000000000x", SAVE_FILE_NAME);
        create_save(scratch.path(), "123", SAVE_FILE_NAME);

        assert!(find_save_in(scratch.path()).is_err());
    }

    #[test]
    fn ignores_profiles_without_an_sl2_save() {
        let scratch = ScratchDir::new("locator-co2-only");
        create_save(scratch.path(), FIRST_FAKE_STEAM_ID, "ER0000.co2");
        let save_path = create_save(scratch.path(), SECOND_FAKE_STEAM_ID, SAVE_FILE_NAME);

        let located = find_save_in(scratch.path()).unwrap();

        assert_eq!(located.path, save_path);
        assert_eq!(located.profile_count, 1);
    }

    #[test]
    fn picks_the_most_recently_written_profile() {
        let scratch = ScratchDir::new("locator-newest");
        let older_save = create_save(scratch.path(), FIRST_FAKE_STEAM_ID, SAVE_FILE_NAME);
        let newer_save = create_save(scratch.path(), SECOND_FAKE_STEAM_ID, SAVE_FILE_NAME);
        let now = SystemTime::now();
        set_modified(&older_save, now - Duration::from_secs(3600));
        set_modified(&newer_save, now);

        let located = find_save_in(scratch.path()).unwrap();

        assert_eq!(located.path, newer_save);
        assert_eq!(located.profile_count, 2);
    }

    #[test]
    fn missing_or_empty_root_is_an_error() {
        let scratch = ScratchDir::new("locator-empty");

        assert!(find_save_in(scratch.path()).is_err());
        assert!(find_save_in(&scratch.path().join("missing")).is_err());
    }
}
