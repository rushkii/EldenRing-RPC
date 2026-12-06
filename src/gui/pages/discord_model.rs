//! What the Discord page shows, without any GPUI types, so it can be tested.

use std::time::{Duration, SystemTime};

use chrono::{Local, NaiveDateTime, TimeZone as _};
use serde_json::Value;

use crate::{
    discord::{
        activity::{BuiltActivity, ResolvedLengths},
        ipc::DiscordUser,
        settings::{ActivityType, DiscordSettings, StatusDisplay, TimestampMode},
    },
    gui::discord_status::DiscordStatus,
};

const APPLICATION_ID_DIGITS: std::ops::RangeInclusive<usize> = 17..=20;
const MAX_RESOLVED_TEXT_CHARS: usize = 128;
const LOCAL_DATETIME_FORMAT: &str = "%Y-%m-%d %H:%M";
const OFFLINE_TEXT: &str = "Discord isn't running. Start the Discord desktop app.";
const OFFLINE_RETRYING_TEXT: &str =
    "Discord isn't running. Start the Discord desktop app. We retry every 10 s.";
const RUNNING_TEXT: &str = "Discord is running. Enter your Application ID and press Connect.";
const WAITING_FOR_GAME_TEXT: &str =
    "Discord is running. EldenRing RPC connects when Elden Ring starts.";
const CONNECTED_TEXT: &str = "Detected from the running Discord client over its local IPC pipe.";
const UNKNOWN_INITIAL: char = '?';
const QUEUED_DUE_TEXT: &str = "Queued, sending now";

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

/// The ID the startup and game-start auto-connects use: the same check as
/// the Connect button, so a half-typed ID never handshakes.
pub fn connectable_application_id(text: &str) -> Option<&str> {
    let trimmed = text.trim();
    is_valid_application_id(trimmed).then_some(trimmed)
}

/// The status chip and the line under it on the Account card.
/// `waiting_for_game`: an Application ID is set and the connection follows
/// the game, which is not running, so pressing Connect is not the next step.
/// `connection_wanted`: the client retries, so Offline may promise it.
pub fn account_card_text(
    status: &DiscordStatus,
    waiting_for_game: bool,
    connection_wanted: bool,
) -> (&'static str, String) {
    let body = match status {
        DiscordStatus::Offline if connection_wanted => OFFLINE_RETRYING_TEXT.to_string(),
        DiscordStatus::Offline => OFFLINE_TEXT.to_string(),
        DiscordStatus::Running { .. } if waiting_for_game => WAITING_FOR_GAME_TEXT.to_string(),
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
/// The queue is a deadline, so the text counts down as the page re-renders.
pub fn footer_text(
    updated_at: Option<SystemTime>,
    queued_until: Option<SystemTime>,
    now: SystemTime,
    format_time: impl Fn(SystemTime) -> String,
) -> String {
    match (queued_until, updated_at) {
        (Some(deadline), _) => match deadline.duration_since(now) {
            Ok(wait) if !wait.is_zero() => {
                format!("Queued, sending in {} s", whole_seconds_up(wait))
            }
            _ => QUEUED_DUE_TEXT.to_string(),
        },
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

/// What the Preview card shows, read from the built activity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewLines {
    pub type_label: &'static str,
    pub large_image: Option<String>,
    pub small_image: Option<String>,
    pub details: Option<String>,
    pub state: Option<String>,
    pub counter: Option<String>,
    pub buttons: Vec<String>,
    pub hover_texts: Vec<String>,
}

/// Uses only the resolved values in `built.activity`, so the preview shows
/// exactly what is sent; templates are never resolved again here.
pub fn preview_lines(
    built: &BuiltActivity,
    settings: &DiscordSettings,
    now_ms: i64,
) -> PreviewLines {
    let activity = built.activity.as_ref();
    let text_at = |pointer: &str| {
        activity
            .and_then(|activity| activity.pointer(pointer))
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    let hover_texts = [
        ("Large image", "/assets/large_text"),
        ("Small image", "/assets/small_text"),
    ]
    .into_iter()
    .filter_map(|(label, pointer)| text_at(pointer).map(|text| format!("{label}: {text}")))
    .collect();
    let buttons = activity
        .and_then(|activity| activity.get("buttons"))
        .and_then(Value::as_array)
        .map(|buttons| {
            buttons
                .iter()
                .filter_map(|button| button.get("label").and_then(Value::as_str))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    PreviewLines {
        type_label: upper_case_type_label(settings.activity_type),
        large_image: text_at("/assets/large_image"),
        small_image: text_at("/assets/small_image"),
        details: text_at("/details"),
        state: text_at("/state"),
        counter: activity
            .and_then(|activity| activity.get("timestamps"))
            .and_then(|timestamps| counter_text(timestamps, now_ms)),
        buttons,
        hover_texts,
    }
}

fn upper_case_type_label(activity_type: ActivityType) -> &'static str {
    match activity_type {
        ActivityType::Playing => "PLAYING",
        ActivityType::Listening => "LISTENING TO",
        ActivityType::Watching => "WATCHING",
        ActivityType::Competing => "COMPETING IN",
    }
}

/// An end makes Discord count down, otherwise it counts up from the start.
fn counter_text(timestamps: &Value, now_ms: i64) -> Option<String> {
    if let Some(end) = timestamps.get("end").and_then(Value::as_i64) {
        let left = whole_seconds_between(now_ms, end);
        let (hours, minutes, seconds) = (left / 3600, left / 60 % 60, left % 60);
        return Some(if hours > 0 {
            format!("{hours}:{minutes:02}:{seconds:02} left")
        } else {
            format!("{minutes:02}:{seconds:02} left")
        });
    }
    let start = timestamps.get("start").and_then(Value::as_i64)?;
    let elapsed = whole_seconds_between(start, now_ms);
    let (hours, minutes, seconds) = (elapsed / 3600, elapsed / 60 % 60, elapsed % 60);
    Some(format!("{hours}:{minutes:02}:{seconds:02} elapsed"))
}

/// Clamps to zero when `to` is before `from`, and saturates instead of overflowing.
fn whole_seconds_between(from_ms: i64, to_ms: i64) -> i64 {
    to_ms.saturating_sub(from_ms).max(0) / 1000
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
    fn auto_connect_uses_the_same_id_check_as_the_connect_button() {
        assert_eq!(
            connectable_application_id("100000000000000001"),
            Some("100000000000000001")
        );
        assert_eq!(
            connectable_application_id("  100000000000000001 "),
            Some("100000000000000001")
        );
        assert_eq!(connectable_application_id(""), None);
        assert_eq!(connectable_application_id("   "), None);
        assert_eq!(connectable_application_id("1000000"), None);
        assert_eq!(connectable_application_id("10000000000000000a"), None);
    }

    #[test]
    fn a_running_discord_waits_for_the_game_when_set_to_follow_it() {
        assert_eq!(
            account_card_text(&DiscordStatus::Running { pipe: 0 }, true, false),
            (
                "Running",
                "Discord is running. EldenRing RPC connects when Elden Ring starts.".to_string()
            )
        );
        assert_eq!(
            account_card_text(&DiscordStatus::Offline, true, true).1,
            account_card_text(&DiscordStatus::Offline, false, true).1
        );
    }

    #[test]
    fn offline_promises_a_retry_only_while_a_connection_is_wanted() {
        assert_eq!(
            account_card_text(&DiscordStatus::Offline, false, true).1,
            "Discord isn't running. Start the Discord desktop app. We retry every 10 s."
        );
        assert_eq!(
            account_card_text(&DiscordStatus::Offline, false, false).1,
            "Discord isn't running. Start the Discord desktop app."
        );
        assert_eq!(
            account_card_text(&DiscordStatus::Offline, true, false).1,
            "Discord isn't running. Start the Discord desktop app."
        );
    }

    #[test]
    fn account_texts_per_status() {
        assert_eq!(
            account_card_text(&DiscordStatus::Offline, false, true),
            (
                "Offline",
                "Discord isn't running. Start the Discord desktop app. We retry every 10 s."
                    .to_string()
            )
        );
        assert_eq!(
            account_card_text(&DiscordStatus::Running { pipe: 0 }, false, false),
            (
                "Running",
                "Discord is running. Enter your Application ID and press Connect.".to_string()
            )
        );
        assert_eq!(
            account_card_text(&DiscordStatus::Connecting { pipe: 3 }, false, false),
            ("Connecting", "Handshake on discord-ipc-3".to_string())
        );
        assert_eq!(
            account_card_text(
                &DiscordStatus::Connected {
                    user: user("tarnished", Some("Tarnished")),
                    pipe: 0
                },
                false,
                false
            ),
            (
                "Connected",
                "Detected from the running Discord client over its local IPC pipe.".to_string()
            )
        );
        let rejected = "Application ID rejected. Check the ID in the Discord Developer Portal, then press Connect.";
        assert_eq!(
            account_card_text(
                &DiscordStatus::Error {
                    code: Some(4000),
                    message: rejected.to_string()
                },
                false,
                false
            ),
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
        let now = SystemTime::UNIX_EPOCH;
        let updated = Some(now);
        let deadline = Some(now + Duration::from_millis(5_200));

        assert_eq!(
            footer_text(updated, deadline, now, format_time),
            "Queued, sending in 6 s"
        );
        assert_eq!(
            footer_text(updated, None, now, format_time),
            "Updated 14:02:31"
        );
        assert_eq!(footer_text(None, None, now, format_time), "");
    }

    #[test]
    fn the_queued_footer_counts_down_to_the_deadline() {
        let format_time = |_| "14:02:31".to_string();
        let start = SystemTime::UNIX_EPOCH;
        let deadline = Some(start + Duration::from_secs(19));

        assert_eq!(
            footer_text(None, deadline, start, format_time),
            "Queued, sending in 19 s"
        );
        assert_eq!(
            footer_text(None, deadline, start + Duration::from_secs(10), format_time),
            "Queued, sending in 9 s"
        );
        assert_eq!(
            footer_text(None, deadline, start + Duration::from_secs(19), format_time),
            "Queued, sending now"
        );
        assert_eq!(
            footer_text(None, deadline, start + Duration::from_secs(25), format_time),
            "Queued, sending now"
        );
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

    fn built(activity: serde_json::Value) -> BuiltActivity {
        BuiltActivity {
            activity: Some(activity),
            ..BuiltActivity::default()
        }
    }

    const NOW_MS: i64 = 1_000_000_000_000;
    const MINUTE_MS: i64 = 60_000;
    const HOUR_MS: i64 = 60 * MINUTE_MS;

    #[test]
    fn preview_from_built_activity() {
        let activity = serde_json::json!({
            "type": 3,
            "details": "Tarnished · Lv 126",
            "state": "Runes 76851 · 63h 48m",
            "timestamps": { "start": NOW_MS - 63 * HOUR_MS - 48 * MINUTE_MS },
            "assets": {
                "large_image": "elden_ring",
                "large_text": "Limgrave",
                "small_image": "https://example.com/rune.png",
                "small_text": "Lv 126",
            },
            "buttons": [
                { "label": "Get EldenRing RPC", "url": "https://example.com" },
                { "label": "Profile", "url": "https://example.com/me" },
            ],
        });
        let settings = DiscordSettings {
            activity_type: ActivityType::Watching,
            // Raw templates must never reach the preview.
            details: "{name}".to_string(),
            ..DiscordSettings::default()
        };

        let lines = preview_lines(&built(activity), &settings, NOW_MS);

        assert_eq!(lines.type_label, "WATCHING");
        assert_eq!(lines.details.as_deref(), Some("Tarnished · Lv 126"));
        assert_eq!(lines.state.as_deref(), Some("Runes 76851 · 63h 48m"));
        assert_eq!(lines.counter.as_deref(), Some("63:48:00 elapsed"));
        assert_eq!(lines.buttons, ["Get EldenRing RPC", "Profile"]);
        assert_eq!(
            lines.hover_texts,
            ["Large image: Limgrave", "Small image: Lv 126"]
        );
        assert_eq!(lines.large_image.as_deref(), Some("elden_ring"));
        assert_eq!(
            lines.small_image.as_deref(),
            Some("https://example.com/rune.png")
        );
    }

    #[test]
    fn preview_type_labels_are_upper_case() {
        let expected = [
            (ActivityType::Playing, "PLAYING"),
            (ActivityType::Listening, "LISTENING TO"),
            (ActivityType::Watching, "WATCHING"),
            (ActivityType::Competing, "COMPETING IN"),
        ];
        for (activity_type, label) in expected {
            let settings = DiscordSettings {
                activity_type,
                ..DiscordSettings::default()
            };
            let lines = preview_lines(&BuiltActivity::default(), &settings, NOW_MS);
            assert_eq!(lines.type_label, label);
        }
    }

    #[test]
    fn preview_counter_elapsed_and_left() {
        let settings = DiscordSettings::default();
        let counter = |timestamps: serde_json::Value| {
            preview_lines(
                &built(serde_json::json!({ "timestamps": timestamps })),
                &settings,
                NOW_MS,
            )
            .counter
        };

        assert_eq!(
            counter(serde_json::json!({ "start": NOW_MS - 5 * MINUTE_MS - 7_000 })).as_deref(),
            Some("0:05:07 elapsed")
        );
        assert_eq!(
            counter(serde_json::json!({ "start": NOW_MS - 10 * MINUTE_MS, "end": NOW_MS + 12 * MINUTE_MS })).as_deref(),
            Some("12:00 left")
        );
        assert_eq!(
            counter(serde_json::json!({ "start": NOW_MS, "end": NOW_MS + 2 * HOUR_MS + 999 }))
                .as_deref(),
            Some("2:00:00 left")
        );
        // A start in the future and an end in the past clamp to zero.
        assert_eq!(
            counter(serde_json::json!({ "start": NOW_MS + MINUTE_MS })).as_deref(),
            Some("0:00:00 elapsed")
        );
        assert_eq!(
            counter(serde_json::json!({ "start": NOW_MS - HOUR_MS, "end": NOW_MS - MINUTE_MS }))
                .as_deref(),
            Some("00:00 left")
        );
        assert!(counter(serde_json::json!({ "start": i64::MIN })).is_some());
        assert_eq!(counter(serde_json::json!({})), None);
        assert_eq!(counter(serde_json::json!({ "start": "soon" })), None);
    }

    #[test]
    fn preview_without_activity_is_empty() {
        let lines = preview_lines(
            &BuiltActivity::default(),
            &DiscordSettings::default(),
            NOW_MS,
        );
        assert_eq!(lines.type_label, "PLAYING");
        assert_eq!(lines.details, None);
        assert_eq!(lines.state, None);
        assert_eq!(lines.counter, None);
        assert!(lines.buttons.is_empty());
        assert!(lines.hover_texts.is_empty());
        assert_eq!(lines.large_image, None);
        assert_eq!(lines.small_image, None);
    }
}
