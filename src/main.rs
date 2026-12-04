#[allow(dead_code)]
mod active_slot;
#[allow(dead_code)]
mod cli;
mod config;
#[allow(dead_code)]
mod output;
#[allow(dead_code)]
mod save;
mod snapshot;
#[allow(dead_code)]
mod temp_copy;
mod watcher;

use std::{env, error::Error, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let save_path = match env::args().nth(1) {
        Some(path_arg) => PathBuf::from(path_arg),
        None => config::default_save_path()?,
    };

    watcher::watch_file(&save_path, handle_save_change)
}

fn handle_save_change(save_bytes: &[u8]) {
    println!(
        "changed: {} bytes, hash {:016x}",
        save_bytes.len(),
        snapshot::content_hash(save_bytes)
    );
}
