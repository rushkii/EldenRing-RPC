use std::{
    env, fs,
    path::{Path, PathBuf},
    process,
};

use crate::config::TEMP_COPY_DIR_NAME;

const TESTS_DIR_NAME: &str = "tests";

/// Per-test directory under `%TEMP%\eldenring-rpc\tests\`; removed on drop so a
/// failing assert still cleans up.
pub struct ScratchDir {
    path: PathBuf,
}

impl ScratchDir {
    pub fn new(test_name: &str) -> Self {
        let path = env::temp_dir()
            .join(TEMP_COPY_DIR_NAME)
            .join(TESTS_DIR_NAME)
            .join(format!("{}-{test_name}", process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("scratch dir is creatable");
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}
