use std::{
    error::Error,
    ffi::OsStr,
    path::Path,
    sync::mpsc::{self, Receiver, RecvTimeoutError},
};

use notify::{recommended_watcher, Event, EventKind, RecursiveMode, Watcher};

use crate::{config::DEBOUNCE, snapshot};

type WatchEvent = notify::Result<Event>;

pub fn watch_file(target: &Path, mut on_change: impl FnMut(&[u8])) -> Result<(), Box<dyn Error>> {
    let target_name = target.file_name().ok_or("path has no file name")?;
    let watch_dir = match target.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };

    // Watch the folder: the game may replace the save via rename, which drops a per-file watch.
    let (event_sender, event_receiver) = mpsc::channel();
    let mut fs_watcher = recommended_watcher(event_sender)?;
    fs_watcher.watch(watch_dir, RecursiveMode::NonRecursive)?;

    let mut last_content_hash = None;
    emit_if_changed(target, &mut last_content_hash, &mut on_change);
    eprintln!("watching {} (Ctrl+C to stop)", target.display());

    loop {
        let event = event_receiver.recv()?;
        if !is_save_write(&event, target_name) {
            continue;
        }
        if !wait_until_quiet(&event_receiver) {
            return Ok(());
        }
        emit_if_changed(target, &mut last_content_hash, &mut on_change);
    }
}

// Access events are ignored, otherwise our own reads would retrigger the watcher.
fn is_save_write(event: &WatchEvent, target_name: &OsStr) -> bool {
    let Ok(event) = event else { return false };
    matches!(event.kind, EventKind::Create(_) | EventKind::Modify(_))
        && event
            .paths
            .iter()
            .any(|path| path.file_name() == Some(target_name))
}

/// Returns `false` when the watcher channel closed.
fn wait_until_quiet(event_receiver: &Receiver<WatchEvent>) -> bool {
    loop {
        match event_receiver.recv_timeout(DEBOUNCE) {
            Ok(_) => continue,
            Err(RecvTimeoutError::Timeout) => return true,
            Err(RecvTimeoutError::Disconnected) => return false,
        }
    }
}

fn emit_if_changed(
    target: &Path,
    last_content_hash: &mut Option<u64>,
    on_change: &mut impl FnMut(&[u8]),
) {
    let file_bytes = match snapshot::read_stable(target) {
        Ok(file_bytes) => file_bytes,
        Err(error) => {
            eprintln!("giving up on this change: {error}");
            return;
        }
    };

    let content_hash = snapshot::content_hash(&file_bytes);
    if *last_content_hash == Some(content_hash) {
        return;
    }
    *last_content_hash = Some(content_hash);
    on_change(&file_bytes);
}
