use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::config::TEMP_COPY_DIR_NAME;

const TEMP_COPY_FILE_NAME: &str = "ER0000.sl2";

/// The only file write in the program; it never receives the original save path.
pub fn write_temp_copy(save_bytes: &[u8], temp_root: &Path) -> io::Result<PathBuf> {
    let copy_dir = temp_root.join(TEMP_COPY_DIR_NAME);
    fs::create_dir_all(&copy_dir)?;
    let copy_path = copy_dir.join(TEMP_COPY_FILE_NAME);
    fs::write(&copy_path, save_bytes)?;
    Ok(copy_path)
}

#[cfg(test)]
mod tests {
    use std::{env, process};

    use super::*;
    use crate::{save::test_fixture::load_fixture, save::SaveFile, snapshot};

    fn unique_test_dir(test_name: &str) -> PathBuf {
        env::temp_dir().join(format!("eldenring-rpc-test-{}-{test_name}", process::id()))
    }

    #[test]
    fn writes_and_overwrites() {
        let test_root = unique_test_dir("writes_and_overwrites");
        let first_path = write_temp_copy(&[1, 2, 3], &test_root).unwrap();
        assert_eq!(fs::read(&first_path).unwrap(), vec![1, 2, 3]);

        let second_path = write_temp_copy(&[4], &test_root).unwrap();
        assert_eq!(second_path, first_path);
        assert_eq!(fs::read(&second_path).unwrap(), vec![4]);

        fs::remove_dir_all(&test_root).unwrap();
    }

    #[test]
    fn unwritable_root_is_error() {
        let test_root = unique_test_dir("unwritable_root");
        fs::create_dir_all(&test_root).unwrap();
        let file_as_root = test_root.join("not-a-directory");
        fs::write(&file_as_root, [0]).unwrap();

        assert!(write_temp_copy(&[1], &file_as_root).is_err());

        fs::remove_dir_all(&test_root).unwrap();
    }

    #[test]
    fn original_is_untouched() {
        if load_fixture().is_none() {
            return;
        }
        let original_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ER0000.sl2");
        let hash_before = snapshot::content_hash(&snapshot::read_stable(&original_path).unwrap());
        let modified_before = fs::metadata(&original_path).unwrap().modified().unwrap();

        let test_root = unique_test_dir("original_is_untouched");
        let save_bytes = snapshot::read_stable(&original_path).unwrap();
        write_temp_copy(&save_bytes, &test_root).unwrap();
        SaveFile::parse(&save_bytes).unwrap();
        fs::remove_dir_all(&test_root).unwrap();

        let hash_after = snapshot::content_hash(&snapshot::read_stable(&original_path).unwrap());
        let modified_after = fs::metadata(&original_path).unwrap().modified().unwrap();
        assert_eq!(hash_before, hash_after);
        assert_eq!(modified_before, modified_after);
    }
}
