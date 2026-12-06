use std::time::Duration;

pub const SAVE_FOLDER_NAME: &str = "EldenRing";
pub const SAVE_FILE_NAME: &str = "ER0000.sl2";

pub const DEBOUNCE: Duration = Duration::from_millis(300);
pub const MAX_RETRIES: u32 = 8;
pub const RETRY_DELAY: Duration = Duration::from_millis(100);
pub const STOP_POLL_INTERVAL: Duration = Duration::from_millis(200);

pub const TEMP_COPY_DIR_NAME: &str = "eldenring-rpc";
/// The GUI's folder under `%APPDATA%`; named apart from the temp copy folder
/// because the two live under different roots and may diverge.
pub const APP_DATA_DIR_NAME: &str = "eldenring-rpc";
