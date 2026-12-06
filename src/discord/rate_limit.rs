use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub const MAX_UPDATES_PER_WINDOW: usize = 5;
pub const UPDATE_WINDOW: Duration = Duration::from_secs(20);

#[derive(Debug, Default)]
pub struct UpdateWindow {
    sent_at: VecDeque<Instant>,
}

impl UpdateWindow {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn wait_before_next(&self, now: Instant) -> Duration {
        let in_window: Vec<Instant> = self
            .sent_at
            .iter()
            .copied()
            .filter(|sent| now.saturating_duration_since(*sent) < UPDATE_WINDOW)
            .collect();
        if in_window.len() < MAX_UPDATES_PER_WINDOW {
            return Duration::ZERO;
        }
        let blocking = in_window[in_window.len() - MAX_UPDATES_PER_WINDOW];
        UPDATE_WINDOW.saturating_sub(now.saturating_duration_since(blocking))
    }

    pub fn record(&mut self, now: Instant) {
        while let Some(oldest) = self.sent_at.front() {
            if now.saturating_duration_since(*oldest) >= UPDATE_WINDOW {
                self.sent_at.pop_front();
            } else {
                break;
            }
        }
        self.sent_at.push_back(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(base: Instant, seconds: u64) -> Instant {
        base + Duration::from_secs(seconds)
    }

    #[test]
    fn five_updates_pass_immediately() {
        let base = Instant::now();
        let mut window = UpdateWindow::new();
        for second in 0..4 {
            assert_eq!(window.wait_before_next(at(base, second)), Duration::ZERO);
            window.record(at(base, second));
        }
        assert_eq!(window.wait_before_next(at(base, 4)), Duration::ZERO);
    }

    #[test]
    fn sixth_waits_until_the_oldest_expires() {
        let base = Instant::now();
        let mut window = UpdateWindow::new();
        for second in 0..5 {
            window.record(at(base, second));
        }
        assert_eq!(
            window.wait_before_next(at(base, 5)),
            Duration::from_secs(15)
        );
    }

    #[test]
    fn old_entries_leave_the_window() {
        let base = Instant::now();
        let mut window = UpdateWindow::new();
        for second in 0..5 {
            window.record(at(base, second));
        }
        assert_eq!(window.wait_before_next(at(base, 20)), Duration::ZERO);
        window.record(at(base, 25));
        assert_eq!(window.sent_at.len(), 1);
    }
}
