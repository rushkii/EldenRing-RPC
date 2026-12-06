use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, PoisonError,
    },
    thread,
    time::SystemTime,
};

use futures::channel::mpsc::{unbounded, UnboundedReceiver};

use crate::{
    pipeline::{PipelineError, ProcessedSave, SaveProcessor},
    watcher::watch_file_until,
};

pub enum SaveEvent {
    Changed {
        processed: ProcessedSave,
        at: SystemTime,
    },
    Failed {
        error: PipelineError,
        at: SystemTime,
    },
}

/// Every feed writes the same temp copy. Dropping a feed does not wait for its
/// thread, so an old and a new feed may overlap; this keeps their writes apart.
static TEMP_COPY_WRITER: Mutex<()> = Mutex::new(());

/// Watches one save on a background thread; dropping it asks the watcher to
/// stop without blocking the UI thread on it.
pub struct SaveFeed {
    stop_requested: Arc<AtomicBool>,
}

impl SaveFeed {
    pub fn start(
        save_path: PathBuf,
        temp_root: PathBuf,
    ) -> (SaveFeed, UnboundedReceiver<SaveEvent>) {
        let (event_sender, event_receiver) = unbounded();
        let stop_requested = Arc::new(AtomicBool::new(false));
        let watcher_stop = Arc::clone(&stop_requested);
        thread::spawn(move || {
            let mut processor = SaveProcessor::new(temp_root);
            let result = watch_file_until(&save_path, &watcher_stop, |save_bytes| {
                let at = SystemTime::now();
                let processed = {
                    let _only_writer = TEMP_COPY_WRITER
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner);
                    processor.process(save_bytes)
                };
                let event = match processed {
                    Ok(processed) => SaveEvent::Changed { processed, at },
                    Err(error) => {
                        eprintln!("error: {}", error.stderr_message);
                        SaveEvent::Failed { error, at }
                    }
                };
                let _ = event_sender.unbounded_send(event);
            });
            if let Err(error) = result {
                eprintln!("error: watcher stopped: {error}");
            }
        });
        let feed = SaveFeed { stop_requested };
        (feed, event_receiver)
    }
}

impl Drop for SaveFeed {
    fn drop(&mut self) {
        self.stop_requested.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        sync::mpsc,
        thread,
        time::{Duration, Instant},
    };

    use futures::StreamExt;

    use super::*;
    use crate::test_scratch::ScratchDir;

    #[test]
    fn emits_failed_for_non_save_file_and_stops_on_drop() {
        let scratch = ScratchDir::new("save_feed_non_save");
        let save_path = scratch.path().join("ER0000.sl2");
        fs::write(&save_path, b"not a save").unwrap();
        let temp_root = scratch.path().join("temp");

        let (feed, mut events) = SaveFeed::start(save_path, temp_root);
        let (event_sender, event_receiver) = mpsc::channel();
        thread::spawn(move || {
            let _ = event_sender.send(futures::executor::block_on(events.next()));
        });
        let event = event_receiver
            .recv_timeout(Duration::from_secs(2))
            .expect("an event arrives")
            .expect("the channel is open");

        match event {
            SaveEvent::Failed { error, .. } => {
                assert!(
                    error.event_message.contains("wrong file size"),
                    "{}",
                    error.event_message
                )
            }
            SaveEvent::Changed { .. } => panic!("a non-save file must not parse"),
        }
        let drop_started = Instant::now();
        drop(feed);
        assert!(drop_started.elapsed() < Duration::from_millis(50));
    }

    #[test]
    fn the_watcher_thread_ends_after_drop() {
        let scratch = ScratchDir::new("save_feed_stops");
        let save_path = scratch.path().join("ER0000.sl2");
        fs::write(&save_path, b"not a save").unwrap();

        let (feed, mut events) = SaveFeed::start(save_path, scratch.path().join("temp"));
        drop(feed);
        let (closed_sender, closed_receiver) = mpsc::channel();
        thread::spawn(move || {
            while futures::executor::block_on(events.next()).is_some() {}
            let _ = closed_sender.send(());
        });

        closed_receiver
            .recv_timeout(Duration::from_secs(2))
            .expect("the thread drops its sender once it stops");
    }
}
