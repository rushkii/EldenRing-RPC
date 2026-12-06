use std::{
    error::Error,
    ffi::OsStr,
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError},
    },
};

use notify::{recommended_watcher, Event, EventKind, RecursiveMode, Watcher};

use crate::{
    config::{DEBOUNCE, STOP_POLL_INTERVAL},
    save_locator::masked_path,
    snapshot,
};

type WatchEvent = notify::Result<Event>;

pub fn watch_file(
    target: &Path,
    on_change: impl FnMut(&[u8]),
) -> Result<(), Box<dyn Error + Send + Sync>> {
    watch_file_until(target, &AtomicBool::new(false), on_change)
}

/// Like `watch_file`, but returns `Ok(())` within `STOP_POLL_INTERVAL` once
/// `stop_requested` is set, so the GUI can switch to another save.
pub fn watch_file_until(
    target: &Path,
    stop_requested: &AtomicBool,
    mut on_change: impl FnMut(&[u8]),
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let target_name = target.file_name().ok_or("path has no file name")?;
    let watch_dir = match target.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };

    // Watch the folder: the game may replace the save via rename, which drops a per-file watch.
    let (event_sender, event_receiver) = mpsc::channel();
    let mut fs_watcher = recommended_watcher(event_sender).map_err(without_paths)?;
    fs_watcher
        .watch(watch_dir, RecursiveMode::NonRecursive)
        .map_err(without_paths)?;

    let mut last_content_hash = None;
    emit_if_changed(target, &mut last_content_hash, &mut on_change);
    eprintln!("watching {} (Ctrl+C to stop)", masked_path(target));

    loop {
        if stop_requested.load(Ordering::Relaxed) {
            return Ok(());
        }
        let event = match event_receiver.recv_timeout(STOP_POLL_INTERVAL) {
            Ok(event) => event,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => return Err("file watcher stopped".into()),
        };
        if !is_save_write(&event, target_name) {
            continue;
        }
        if !wait_until_quiet(&event_receiver) {
            return Ok(());
        }
        emit_if_changed(target, &mut last_content_hash, &mut on_change);
    }
}

// notify's message lists the paths, which include the Steam ID folder.
fn without_paths(mut error: notify::Error) -> notify::Error {
    error.paths.clear();
    error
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

#[cfg(test)]
mod tests {
    use std::{
        fs,
        sync::{atomic::Ordering, mpsc, Arc},
        thread,
        time::Duration,
    };

    use super::*;
    use crate::test_scratch::ScratchDir;

    #[test]
    fn watcher_errors_drop_the_paths_that_hold_the_steam_id() {
        let error =
            notify::Error::path_not_found().add_path(r"C:\EldenRing\76561190000000001".into());

        assert_eq!(without_paths(error).to_string(), "No path was found.");
    }

    #[test]
    fn stops_when_requested() {
        let scratch = ScratchDir::new("watcher_stop");
        let target = scratch.path().join("ER0000.sl2");
        fs::write(&target, b"save").unwrap();
        let stop_requested = Arc::new(AtomicBool::new(false));
        let (finished_sender, finished_receiver) = mpsc::channel();

        let watcher_stop = Arc::clone(&stop_requested);
        thread::spawn(move || {
            let result =
                watch_file_until(&target, &watcher_stop, |_| {}).map_err(|e| e.to_string());
            let _ = finished_sender.send(result);
        });
        thread::sleep(Duration::from_millis(300));
        stop_requested.store(true, Ordering::Relaxed);

        let result = finished_receiver.recv_timeout(Duration::from_secs(2));
        assert_eq!(result, Ok(Ok(())));
    }
}
