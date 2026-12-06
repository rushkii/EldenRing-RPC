use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::{config::TEMP_COPY_DIR_NAME, save_locator::masked_path};

const TEMP_COPY_FILE_NAME: &str = "ER0000.sl2";

pub fn temp_copy_dir(temp_root: &Path) -> PathBuf {
    temp_root.join(TEMP_COPY_DIR_NAME)
}

/// The only file write in the program; it never receives the original save path.
pub fn write_temp_copy(save_bytes: &[u8], temp_root: &Path) -> io::Result<PathBuf> {
    let copy_dir = temp_copy_dir(temp_root);
    fs::create_dir_all(&copy_dir)?;
    let copy_path = copy_dir.join(TEMP_COPY_FILE_NAME);
    fs::write(&copy_path, save_bytes)?;
    Ok(copy_path)
}

/// Startup guard for CLI and GUI: the temp copy must never land next to the save.
pub fn check_watchable(save_path: &Path, temp_root: &Path) -> Result<(), String> {
    let save_folder = match save_path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let copy_dir = temp_copy_dir(temp_root);
    if is_inside(&copy_dir, save_folder) {
        return Err(format!(
            "the temp copy folder {} is inside the save folder {}; refusing to write there",
            masked_path(&copy_dir),
            masked_path(save_folder)
        ));
    }
    Ok(())
}

/// Whether `dir` is `parent` or lies below it, after resolving both paths.
pub fn is_inside(dir: &Path, parent: &Path) -> bool {
    resolve(dir).starts_with(resolve(parent))
}

// The copy dir may not exist yet, so canonicalize its deepest existing ancestor
// and re-append the rest; with no existing ancestor the path is used as given.
fn resolve(path: &Path) -> PathBuf {
    for ancestor in path.ancestors() {
        let (Ok(canonical_ancestor), Ok(remainder)) =
            (ancestor.canonicalize(), path.strip_prefix(ancestor))
        else {
            continue;
        };
        return canonical_ancestor.join(remainder);
    }
    path.to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        save::test_fixture::load_fixture, save::SaveFile, snapshot, test_scratch::ScratchDir,
    };

    #[test]
    fn writes_and_overwrites() {
        let scratch = ScratchDir::new("writes_and_overwrites");
        let first_path = write_temp_copy(&[1, 2, 3], scratch.path()).unwrap();
        assert_eq!(fs::read(&first_path).unwrap(), vec![1, 2, 3]);

        let second_path = write_temp_copy(&[4], scratch.path()).unwrap();
        assert_eq!(second_path, first_path);
        assert_eq!(fs::read(&second_path).unwrap(), vec![4]);
    }

    #[test]
    fn unwritable_root_is_error() {
        let scratch = ScratchDir::new("unwritable_root");
        let file_as_root = scratch.path().join("not-a-directory");
        fs::write(&file_as_root, [0]).unwrap();

        assert!(write_temp_copy(&[1], &file_as_root).is_err());
    }

    #[test]
    fn copy_dir_inside_save_folder_is_detected() {
        let scratch = ScratchDir::new("is_inside");
        let save_folder = scratch.path().join("save-folder");
        fs::create_dir_all(&save_folder).unwrap();

        assert!(is_inside(&save_folder, &save_folder));
        assert!(is_inside(&temp_copy_dir(&save_folder), &save_folder));
        assert!(is_inside(
            &temp_copy_dir(&save_folder.join("..").join("save-folder")),
            &save_folder
        ));
        assert!(!is_inside(&temp_copy_dir(scratch.path()), &save_folder));
        assert!(!is_inside(
            &scratch.path().join("save-folder-sibling"),
            &save_folder
        ));
    }

    #[test]
    fn nonexistent_paths_are_compared_as_given() {
        let parent = Path::new("no-such-root-for-elden-watch/save-folder");
        assert!(is_inside(&temp_copy_dir(parent), parent));
        assert!(!is_inside(
            Path::new("no-such-root-for-elden-watch/other"),
            parent
        ));
    }

    #[test]
    fn original_is_untouched() {
        if load_fixture().is_none() {
            return;
        }
        let original_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ER0000.sl2");
        let hash_before = snapshot::content_hash(&snapshot::read_stable(&original_path).unwrap());
        let modified_before = fs::metadata(&original_path).unwrap().modified().unwrap();

        let scratch = ScratchDir::new("original_is_untouched");
        let save_bytes = snapshot::read_stable(&original_path).unwrap();
        write_temp_copy(&save_bytes, scratch.path()).unwrap();
        SaveFile::parse(&save_bytes).unwrap();

        let hash_after = snapshot::content_hash(&snapshot::read_stable(&original_path).unwrap());
        let modified_after = fs::metadata(&original_path).unwrap().modified().unwrap();
        assert_eq!(hash_before, hash_after);
        assert_eq!(modified_before, modified_after);
    }

    #[test]
    fn guard_refuses_temp_inside_save_folder() {
        let scratch = ScratchDir::new("temp_copy_guard");
        let temp_root = scratch.path().to_path_buf();
        let inside = temp_root.join("eldenring-rpc").join("ER0000.sl2");

        assert!(check_watchable(&inside, &temp_root).is_err());
        assert!(check_watchable(&temp_root.join("saves").join("ER0000.sl2"), &temp_root).is_ok());
    }

    #[test]
    fn guard_message_masks_the_steam_id() {
        let scratch = ScratchDir::new("temp_copy_guard_mask");
        let temp_root = scratch.path().join("76561190000000001");
        let inside = temp_root.join("eldenring-rpc").join("ER0000.sl2");

        let message = check_watchable(&inside, &temp_root).unwrap_err();

        assert!(!message.contains("76561190000000001"), "{message}");
        assert!(message.contains("76561190•••••••••"), "{message}");
    }
}
