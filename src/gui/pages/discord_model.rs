//! What the Discord page shows, without any GPUI types, so it can be tested.

use std::time::{Duration, SystemTime};

use chrono::{Local, NaiveDateTime, TimeZone as _};

use crate::{
    discord::{
        activity::ResolvedLengths,
        ipc::DiscordUser,
        settings::{ActivityType, StatusDisplay, TimestampMode},
    },
    gui::discord_status::DiscordStatus,
};

const APPLICATION_ID_DIGITS: std::ops::RangeInclusive<usize> = 17..=20;
const MAX_RESOLVED_TEXT_CHARS: usize = 128;
const LOCAL_DATETIME_FORMAT: &str = "%Y-%m-%d %H:%M";
const OFFLINE_TEXT: &str =
    "Discord isn't running. Start the Discord desktop app. We retry every 10 s.";
const RUNNING_TEXT: &str = "Discord is running. Enter your Application ID and press Connect.";
const CONNECTED_TEXT: &str = "Detected from the running Discord client over its local IPC pipe.";
const UNKNOWN_INITIAL: char = '?';

pub const ACTIVITY_TYPES: [(ActivityType, &str); 4] = [
    (ActivityType::Playing, "Playing"),
    (ActivityType::Listening, "Listening"),
    (ActivityType::Watching, "Watching"),
    (ActivityType::Competing, "Competing"),
];

pub const STATUS_DISPLAYS: [(StatusDisplay, &str); 3] = [
    (StatusDisplay::Name, "Name"),
    (StatusDisplay::State, "State"),
    (StatusDisplay::Details, "Details"),
];

/// Discord snowflakes are 17 to 20 decimal digits.
pub fn is_valid_application_id(text: &str) -> bool {
    APPLICATION_ID_DIGITS.contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// The status chip and the line under it on the Account card.
pub fn account_card_text(status: &DiscordStatus) -> (&'static str, String) {
    let body = match status {
        DiscordStatus::Offline => OFFLINE_TEXT.to_string(),
        DiscordStatus::Running { .. } => RUNNING_TEXT.to_string(),
        DiscordStatus::Connecting { pipe } => format!("Handshake on discord-ipc-{pipe}"),
        DiscordStatus::Connected { .. } => CONNECTED_TEXT.to_string(),
        DiscordStatus::Error { message, .. } => message.clone(),
    };
    (status.label(), body)
}

pub fn lengths_line(lengths: ResolvedLengths) -> String {
    format!(
        "Resolved lengths: details {}/{MAX_RESOLVED_TEXT_CHARS} · state {}/{MAX_RESOLVED_TEXT_CHARS}",
        lengths.details, lengths.state
    )
}

pub fn timestamp_options() -> [(TimestampMode, &'static str); 7] {
    [
        (TimestampMode::SinceConnection, "Since last connection"),
        (TimestampMode::SinceUpdate, "Since last presence update"),
        (TimestampMode::SinceAppStart, "Since EldenRing RPC started"),
        (TimestampMode::LocalTime, "Your local time"),
        (
            TimestampMode::CharacterPlaytime,
            "Character playtime (save)",
        ),
        (TimestampMode::Custom, "Custom timestamp"),
        (TimestampMode::None, "None"),
    ]
}

/// `YYYY-MM-DD HH:MM` in local time, as Unix milliseconds. A local time that a
/// DST change skips has no instant and gives `None`.
pub fn parse_local_datetime(text: &str) -> Option<i64> {
    NaiveDateTime::parse_from_str(text.trim(), LOCAL_DATETIME_FORMAT)
        .ok()?
        .and_local_timezone(Local)
        .earliest()
        .map(|moment| moment.timestamp_millis())
}

/// The inverse of [`parse_local_datetime`], to fill the inputs from settings.
pub fn format_local_datetime(unix_ms: i64) -> String {
    Local
        .timestamp_millis_opt(unix_ms)
        .earliest()
        .map(|moment| moment.format(LOCAL_DATETIME_FORMAT).to_string())
        .unwrap_or_default()
}

/// A pending send is more useful to see than the last one, so it wins.
pub fn footer_text(
    updated_at: Option<SystemTime>,
    queued_for: Option<Duration>,
    format_time: impl Fn(SystemTime) -> String,
) -> String {
    match (queued_for, updated_at) {
        (Some(wait), _) => format!("Queued, sending in {} s", whole_seconds_up(wait)),
        (None, Some(updated_at)) => format!("Updated {}", format_time(updated_at)),
        (None, None) => String::new(),
    }
}

fn whole_seconds_up(wait: Duration) -> u64 {
    wait.as_secs() + u64::from(wait.subsec_nanos() > 0)
}

pub fn initial_letter(user: &DiscordUser) -> char {
    user.display_name()
        .chars()
        .next()
        .and_then(|first| first.to_uppercase().next())
        .unwrap_or(UNKNOWN_INITIAL)
}

/// Which footer buttons work right now.
#[derive(Clone, Copy)]
pub struct ActionAvailability {
    pub connect: bool,
    pub disconnect: bool,
    pub update: bool,
}

impl ActionAvailability {
    /// `session_open` and not the status decides sending: a rejected update
    /// turns the status to Error while the session stays usable. A wanted
    /// connection may be retrying in the background, so Disconnect stays
    /// available to stop it; Connect does too, to apply an edited ID.
    pub fn new(
        status: &DiscordStatus,
        session_open: bool,
        connection_wanted: bool,
        application_id_valid: bool,
    ) -> Self {
        let connecting = matches!(status, DiscordStatus::Connecting { .. });
        Self {
            connect: !session_open && !connecting && application_id_valid,
            disconnect: session_open || connecting || connection_wanted,
            update: session_open,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn user(username: &str, global_name: Option<&str>) -> DiscordUser {
        DiscordUser {
            id: "200000000000000002".to_string(),
            username: username.to_string(),
            global_name: global_name.map(str::to_string),
            avatar: None,
        }
    }

    #[test]
    fn application_id_validation() {
        assert!(is_valid_application_id("10000000000000000"));
        assert!(is_valid_application_id("100000000000000001"));
        assert!(is_valid_application_id("10000000000000000000"));
        assert!(!is_valid_application_id(""));
        assert!(!is_valid_application_id("1000000000000000"));
        assert!(!is_valid_application_id("100000000000000000000"));
        assert!(!is_valid_application_id("10000000000000000a"));
        assert!(!is_valid_application_id(" 100000000000000001"));
        assert!(!is_valid_application_id(
            "１００００００００００００００００"
        ));
    }

    #[test]
    fn account_texts_per_status() {
        assert_eq!(
            account_card_text(&DiscordStatus::Offline),
            (
                "Offline",
                "Discord isn't running. Start the Discord desktop app. We retry every 10 s."
                    .to_string()
            )
        );
        assert_eq!(
            account_card_text(&DiscordStatus::Running { pipe: 0 }),
            (
                "Running",
                "Discord is running. Enter your Application ID and press Connect.".to_string()
            )
        );
        assert_eq!(
            account_card_text(&DiscordStatus::Connecting { pipe: 3 }),
            ("Connecting", "Handshake on discord-ipc-3".to_string())
        );
        assert_eq!(
            account_card_text(&DiscordStatus::Connected {
                user: user("tarnished", Some("Tarnished")),
                pipe: 0
            }),
            (
                "Connected",
                "Detected from the running Discord client over its local IPC pipe.".to_string()
            )
        );
        let rejected = "Application ID rejected. Check the ID in the Discord Developer Portal, then press Connect.";
        assert_eq!(
            account_card_text(&DiscordStatus::Error {
                code: Some(4000),
                message: rejected.to_string()
            }),
            ("Error", rejected.to_string())
        );
    }

    #[test]
    fn lengths_line_format() {
        assert_eq!(
            lengths_line(ResolvedLengths {
                details: 19,
                state: 22
            }),
            "Resolved lengths: details 19/128 · state 22/128"
        );
    }

    #[test]
    fn timestamp_option_labels_in_spec_order() {
        assert_eq!(
            timestamp_options(),
            [
                (TimestampMode::SinceConnection, "Since last connection"),
                (TimestampMode::SinceUpdate, "Since last presence update"),
                (TimestampMode::SinceAppStart, "Since EldenRing RPC started"),
                (TimestampMode::LocalTime, "Your local time"),
                (
                    TimestampMode::CharacterPlaytime,
                    "Character playtime (save)"
                ),
                (TimestampMode::Custom, "Custom timestamp"),
                (TimestampMode::None, "None"),
            ]
        );
    }

    #[test]
    fn custom_datetime_parsing() {
        let expected = NaiveDate::from_ymd_opt(2026, 12, 5)
            .and_then(|date| date.and_hms_opt(21, 0, 0))
            .and_then(|moment| Local.from_local_datetime(&moment).earliest())
            .map(|moment| moment.timestamp_millis());
        assert!(expected.is_some());

        assert_eq!(parse_local_datetime("2026-12-05 21:00"), expected);
        assert_eq!(parse_local_datetime("  2026-12-05 21:00 "), expected);
        assert_eq!(parse_local_datetime("2026-12-05"), None);
        assert_eq!(parse_local_datetime("2026-12-05 25:00"), None);
        assert_eq!(parse_local_datetime("yesterday evening"), None);
        assert_eq!(parse_local_datetime(""), None);
    }

    #[test]
    fn custom_datetime_round_trips_through_its_text() {
        let parsed = parse_local_datetime("2026-12-05 21:30");
        assert_eq!(
            parsed.map(format_local_datetime).as_deref(),
            Some("2026-12-05 21:30")
        );
    }

    #[test]
    fn footer_prefers_the_queue() {
        let format_time = |_| "14:02:31".to_string();
        let updated = Some(SystemTime::UNIX_EPOCH);

        assert_eq!(
            footer_text(updated, Some(Duration::from_millis(5_200)), format_time),
            "Queued, sending in 6 s"
        );
        assert_eq!(footer_text(updated, None, format_time), "Updated 14:02:31");
        assert_eq!(footer_text(None, None, format_time), "");
    }

    #[test]
    fn initial_letter_of_display_name() {
        assert_eq!(initial_letter(&user("tarnished", Some("melina"))), 'M');
        assert_eq!(initial_letter(&user("tarnished", None)), 'T');
        assert_eq!(initial_letter(&user("", Some(""))), '?');
    }

    #[test]
    fn connect_needs_a_valid_id_and_no_session() {
        let running = DiscordStatus::Running { pipe: 0 };
        assert!(ActionAvailability::new(&running, false, false, true).connect);
        assert!(!ActionAvailability::new(&running, false, false, false).connect);
        assert!(!ActionAvailability::new(&running, true, true, true).connect);
        assert!(
            !ActionAvailability::new(&DiscordStatus::Connecting { pipe: 0 }, false, true, true)
                .connect
        );
    }

    #[test]
    fn a_rejected_update_keeps_sending_available() {
        let error = DiscordStatus::Error {
            code: Some(4000),
            message: "rejected".to_string(),
        };
        let availability = ActionAvailability::new(&error, true, true, true);
        assert!(availability.update);
        assert!(availability.disconnect);
        assert!(!availability.connect);
    }

    #[test]
    fn a_wanted_connection_can_be_stopped_while_it_retries() {
        for status in [
            DiscordStatus::Offline,
            DiscordStatus::Running { pipe: 0 },
            DiscordStatus::Error {
                code: None,
                message: "lost".to_string(),
            },
        ] {
            let retrying = ActionAvailability::new(&status, false, true, true);
            assert!(retrying.disconnect);
            assert!(!retrying.update);
            // Connect stays available so an edited Application ID can be applied.
            assert!(retrying.connect);

            let idle = ActionAvailability::new(&status, false, false, true);
            assert!(!idle.disconnect);
        }
    }
}
