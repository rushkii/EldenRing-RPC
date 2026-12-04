use std::{
    collections::hash_map::DefaultHasher,
    fs::{self, File},
    hash::{Hash, Hasher},
    io::{self, Read},
    path::Path,
    thread,
    time::SystemTime,
};

use crate::config::{MAX_RETRIES, RETRY_DELAY};

#[derive(PartialEq)]
struct FileFingerprint {
    size: u64,
    modified_at: Option<SystemTime>,
}

pub fn read_stable(path: &Path) -> io::Result<Vec<u8>> {
    let mut last_error = None;

    for attempt in 1..=MAX_RETRIES {
        match read_once(path) {
            Ok(Some(file_bytes)) => return Ok(file_bytes),
            Ok(None) => {}
            Err(error) => last_error = Some(error),
        }
        thread::sleep(RETRY_DELAY * attempt);
    }

    Err(last_error.unwrap_or_else(|| io::Error::other("file kept changing while reading")))
}

pub fn content_hash(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

/// Returns `Ok(None)` when the file was modified during the read (torn read).
fn read_once(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let before = fingerprint(path)?;
    let mut file_bytes = Vec::with_capacity(before.size as usize);

    // Scoped so the handle is closed right after reading and never blocks the game.
    {
        let mut file = File::open(path)?;
        file.read_to_end(&mut file_bytes)?;
    }

    let after = fingerprint(path)?;
    let is_stable = before == after && file_bytes.len() as u64 == after.size;
    Ok(is_stable.then_some(file_bytes))
}

fn fingerprint(path: &Path) -> io::Result<FileFingerprint> {
    let metadata = fs::metadata(path)?;
    Ok(FileFingerprint {
        size: metadata.len(),
        modified_at: metadata.modified().ok(),
    })
}
