use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{Local, Timelike as _};

use crate::discord::activity::PresenceClock;

pub fn presence_clock(
    now: SystemTime,
    app_started_at: SystemTime,
    connected_at: Option<SystemTime>,
) -> PresenceClock {
    PresenceClock {
        now_ms: unix_ms(now),
        app_started_ms: unix_ms(app_started_at),
        connected_ms: connected_at.map(unix_ms),
        local_midnight_ms: local_midnight_ms(now),
    }
}

/// Saturates instead of failing, so a clock set far off cannot panic.
pub fn unix_ms(moment: SystemTime) -> i64 {
    match moment.duration_since(UNIX_EPOCH) {
        Ok(since_epoch) => i64::try_from(since_epoch.as_millis()).unwrap_or(i64::MAX),
        Err(before_epoch) => i64::try_from(before_epoch.duration().as_millis())
            .map(|ms| -ms)
            .unwrap_or(i64::MIN),
    }
}

/// Today's local 00:00; on a day whose midnight is skipped by a DST change it
/// falls back to subtracting the local time of day.
fn local_midnight_ms(now: SystemTime) -> i64 {
    let local_now = chrono::DateTime::<Local>::from(now);
    local_now
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .and_then(|midnight| midnight.and_local_timezone(Local).earliest())
        .map(|midnight| midnight.timestamp_millis())
        .unwrap_or_else(|| {
            let since_midnight_ms = i64::from(local_now.num_seconds_from_midnight()) * 1000
                + i64::from(local_now.timestamp_subsec_millis());
            unix_ms(now).saturating_sub(since_midnight_ms)
        })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const ONE_DAY_MS: i64 = 24 * 60 * 60 * 1000;

    #[test]
    fn unix_ms_counts_from_the_epoch_and_saturates() {
        assert_eq!(unix_ms(UNIX_EPOCH), 0);
        assert_eq!(unix_ms(UNIX_EPOCH + Duration::from_millis(1500)), 1500);
        assert_eq!(unix_ms(UNIX_EPOCH - Duration::from_millis(250)), -250);
    }

    #[test]
    fn clock_uses_the_given_moments() {
        let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let started = now - Duration::from_secs(60);
        let connected = now - Duration::from_secs(5);

        let clock = presence_clock(now, started, Some(connected));

        assert_eq!(clock.now_ms, 1_800_000_000_000);
        assert_eq!(clock.app_started_ms, 1_800_000_000_000 - 60_000);
        assert_eq!(clock.connected_ms, Some(1_800_000_000_000 - 5_000));
        assert!(clock.local_midnight_ms <= clock.now_ms);
        assert!(clock.now_ms - clock.local_midnight_ms < ONE_DAY_MS + 60 * 60 * 1000);
    }
}
