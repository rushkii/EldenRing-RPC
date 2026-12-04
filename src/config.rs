use std::{env, error::Error, path::PathBuf, time::Duration};

// Temporary until profile selection exists.
pub const SAVE_PATH_TEMPLATE: &str = "%APPDATA%/EldenRing/{chooseProfileId}/ER0000.sl2";
pub const PROFILE_ID: &str = "<steam-id>";

pub const DEBOUNCE: Duration = Duration::from_millis(300);
pub const MAX_RETRIES: u32 = 8;
pub const RETRY_DELAY: Duration = Duration::from_millis(100);

pub fn default_save_path() -> Result<PathBuf, Box<dyn Error>> {
    let appdata_dir = env::var("APPDATA").map_err(|_| "APPDATA is not set")?;
    let save_path = SAVE_PATH_TEMPLATE
        .replace("%APPDATA%", &appdata_dir)
        .replace("{chooseProfileId}", PROFILE_ID);
    Ok(save_path.split('/').collect())
}

pub const TEMP_COPY_DIR_NAME: &str = "eldenring-rpc";
