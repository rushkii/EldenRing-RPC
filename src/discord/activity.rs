use super::settings::{DiscordSettings, TimestampMode};
use crate::output::text::render_template;
use crate::save::slot::CharacterSlot;
use serde_json::{json, Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresenceClock {
    pub now_ms: i64,
    pub app_started_ms: i64,
    pub connected_ms: Option<i64>,
    pub local_midnight_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ResolvedLengths {
    pub details: usize,
    pub state: usize,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct BuiltActivity {
    pub activity: Option<Value>,
    pub warnings: Vec<String>,
    pub lengths: ResolvedLengths,
}

const MIN_TEXT_CHARS: usize = 2;
const MAX_TEXT_CHARS: usize = 128;
const MAX_BUTTON_LABEL_CHARS: usize = 32;
const MAX_BUTTON_URL_CHARS: usize = 512;
const HTTPS_PREFIX: &str = "https://";

pub fn build_activity(
    settings: &DiscordSettings,
    slot: Option<&CharacterSlot>,
    clock: &PresenceClock,
) -> BuiltActivity {
    let Some(slot) = slot else {
        return BuiltActivity::default();
    };
    let mut warnings = Vec::new();
    let mut lengths = ResolvedLengths::default();
    let mut activity = Map::new();
    activity.insert("type".into(), json!(settings.activity_type.code()));
    activity.insert(
        "status_display_type".into(),
        json!(settings.status_display.code()),
    );

    lengths.details = insert_line(
        &mut activity,
        &mut warnings,
        "Details",
        "details",
        &render_template(&settings.details, slot),
    );
    insert_https_url(
        &mut activity,
        &mut warnings,
        "Details URL",
        "details_url",
        &settings.details_url,
    );
    lengths.state = insert_line(
        &mut activity,
        &mut warnings,
        "State",
        "state",
        &render_template(&settings.state, slot),
    );
    insert_https_url(
        &mut activity,
        &mut warnings,
        "State URL",
        "state_url",
        &settings.state_url,
    );

    insert_party(&mut activity, &mut warnings, settings);
    insert_assets(&mut activity, &mut warnings, settings, slot);
    insert_buttons(&mut activity, &mut warnings, settings);
    insert_timestamps(&mut activity, &mut warnings, settings, slot, clock);

    BuiltActivity {
        activity: Some(Value::Object(activity)),
        warnings,
        lengths,
    }
}

pub fn set_activity_command(pid: u32, activity: Option<&Value>, nonce: &str) -> Value {
    json!({
        "cmd": "SET_ACTIVITY",
        "args": { "pid": pid, "activity": activity },
        "nonce": nonce,
    })
}

fn cut_to_chars(text: &str, max_chars: usize) -> String {
    text.chars().take(max_chars).collect()
}

/// Returns the resolved length in characters before any cutting.
fn insert_line(
    activity: &mut Map<String, Value>,
    warnings: &mut Vec<String>,
    label: &str,
    key: &str,
    resolved: &str,
) -> usize {
    let length = resolved.chars().count();
    if length < MIN_TEXT_CHARS {
        warnings.push(format!(
            "{label} is shorter than {MIN_TEXT_CHARS} characters and is not sent."
        ));
        return length;
    }
    if length > MAX_TEXT_CHARS {
        warnings.push(format!(
            "{label} is longer than {MAX_TEXT_CHARS} characters and is cut."
        ));
    }
    activity.insert(key.into(), json!(cut_to_chars(resolved, MAX_TEXT_CHARS)));
    length
}

fn valid_https_url(url: &str) -> bool {
    url.starts_with(HTTPS_PREFIX)
}

fn insert_https_url(
    target: &mut Map<String, Value>,
    warnings: &mut Vec<String>,
    label: &str,
    key: &str,
    url: &str,
) {
    if url.is_empty() {
        return;
    }
    if valid_https_url(url) {
        target.insert(key.into(), json!(url));
    } else {
        warnings.push(format!("{label} must start with https:// and is not sent."));
    }
}

fn insert_party(
    activity: &mut Map<String, Value>,
    warnings: &mut Vec<String>,
    settings: &DiscordSettings,
) {
    let (size, max) = (settings.party_size, settings.party_max);
    if size == 0 && max == 0 {
        return;
    }
    if max > 0 && size <= max {
        activity.insert("party".into(), json!({ "size": [size, max] }));
    } else {
        warnings
            .push("Party needs a maximum above 0 and a size within it, so it is not sent.".into());
    }
}

fn insert_assets(
    activity: &mut Map<String, Value>,
    warnings: &mut Vec<String>,
    settings: &DiscordSettings,
    slot: &CharacterSlot,
) {
    let mut assets = Map::new();
    for (prefix, label, image) in [
        ("large", "Large image", &settings.large_image),
        ("small", "Small image", &settings.small_image),
    ] {
        if image.key.is_empty() {
            continue;
        }
        assets.insert(format!("{prefix}_image"), json!(image.key));
        let text = cut_to_chars(&render_template(&image.text, slot), MAX_TEXT_CHARS);
        if !text.is_empty() {
            assets.insert(format!("{prefix}_text"), json!(text));
        }
        insert_https_url(
            &mut assets,
            warnings,
            &format!("{label} URL"),
            &format!("{prefix}_url"),
            &image.url,
        );
    }
    if !assets.is_empty() {
        activity.insert("assets".into(), Value::Object(assets));
    }
}

fn insert_buttons(
    activity: &mut Map<String, Value>,
    warnings: &mut Vec<String>,
    settings: &DiscordSettings,
) {
    let mut buttons = Vec::new();
    for (index, button) in settings.buttons.iter().enumerate() {
        if button.text.is_empty() {
            continue;
        }
        let url_ok =
            valid_https_url(&button.url) && button.url.chars().count() <= MAX_BUTTON_URL_CHARS;
        if !url_ok {
            warnings.push(format!(
                "Button {} needs an https:// URL of at most {MAX_BUTTON_URL_CHARS} characters and is not sent.",
                index + 1
            ));
            continue;
        }
        buttons.push(json!({
            "label": cut_to_chars(&button.text, MAX_BUTTON_LABEL_CHARS),
            "url": button.url,
        }));
    }
    if !buttons.is_empty() {
        activity.insert("buttons".into(), Value::Array(buttons));
    }
}

fn insert_timestamps(
    activity: &mut Map<String, Value>,
    warnings: &mut Vec<String>,
    settings: &DiscordSettings,
    slot: &CharacterSlot,
    clock: &PresenceClock,
) {
    let start = match settings.timestamp {
        TimestampMode::SinceConnection => clock.connected_ms,
        TimestampMode::SinceUpdate => Some(clock.now_ms),
        TimestampMode::SinceAppStart => Some(clock.app_started_ms),
        TimestampMode::LocalTime => Some(clock.local_midnight_ms),
        TimestampMode::CharacterPlaytime => {
            let play_time_ms = i64::try_from(slot.play_time_ms).unwrap_or(i64::MAX);
            Some(clock.now_ms.saturating_sub(play_time_ms))
        }
        TimestampMode::Custom => settings.custom_start_ms,
        TimestampMode::None => return,
    };
    let Some(start) = start else {
        return;
    };
    let mut timestamps = Map::new();
    timestamps.insert("start".into(), json!(start));
    if settings.timestamp == TimestampMode::Custom {
        if let Some(end) = settings.custom_end_ms {
            if end > start {
                timestamps.insert("end".into(), json!(end));
            } else {
                warnings.push("Custom end is not after the start and is not sent.".into());
            }
        }
    }
    activity.insert("timestamps".into(), Value::Object(timestamps));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discord::settings::{ActivityType, ButtonSettings, StatusDisplay, TimestampMode};
    use crate::save::test_slot::synthetic_slot;

    const HOUR_MS: u64 = 3_600_000;

    fn clock() -> PresenceClock {
        PresenceClock {
            now_ms: 10_000_000,
            app_started_ms: 1_000,
            connected_ms: Some(2_000),
            local_midnight_ms: 500,
        }
    }

    fn slot() -> CharacterSlot {
        synthetic_slot("Kiizuha", 126, HOUR_MS)
    }

    fn build(settings: &DiscordSettings) -> BuiltActivity {
        build_activity(settings, Some(&slot()), &clock())
    }

    fn activity_of(settings: &DiscordSettings) -> Value {
        build(settings).activity.expect("activity")
    }

    fn timestamps_mode(mode: TimestampMode) -> DiscordSettings {
        DiscordSettings {
            timestamp: mode,
            custom_start_ms: Some(42),
            ..DiscordSettings::default()
        }
    }

    #[test]
    fn no_active_slot_clears_the_activity() {
        let built = build_activity(&DiscordSettings::default(), None, &clock());
        assert_eq!(built.activity, None);
        assert!(built.warnings.is_empty());
    }

    #[test]
    fn default_settings_resolve_details_and_state() {
        let built = build(&DiscordSettings::default());
        let activity = built.activity.expect("activity");
        assert_eq!(activity["details"], "Kiizuha · Lv 126");
        assert_eq!(activity["state"], "Runes 1234 · 1h 0m");
        assert_eq!(activity["type"], 0);
        assert_eq!(activity["status_display_type"], 0);
        assert!(activity.get("name").is_none());
        assert_eq!(built.lengths.details, "Kiizuha · Lv 126".chars().count());
        assert!(built.warnings.is_empty());
    }

    #[test]
    fn type_and_status_display_come_from_settings() {
        let settings = DiscordSettings {
            activity_type: ActivityType::Competing,
            status_display: StatusDisplay::Details,
            ..DiscordSettings::default()
        };
        let activity = activity_of(&settings);
        assert_eq!(activity["type"], 5);
        assert_eq!(activity["status_display_type"], 2);
    }

    #[test]
    fn short_details_is_omitted_with_a_warning() {
        let settings = DiscordSettings {
            details: "x".into(),
            state: "".into(),
            ..DiscordSettings::default()
        };
        let built = build(&settings);
        let activity = built.activity.expect("activity");
        assert!(activity.get("details").is_none());
        assert!(activity.get("state").is_none());
        assert!(built
            .warnings
            .contains(&"Details is shorter than 2 characters and is not sent.".to_string()));
        assert!(built
            .warnings
            .contains(&"State is shorter than 2 characters and is not sent.".to_string()));
    }

    #[test]
    fn long_state_is_cut_to_128_characters() {
        let settings = DiscordSettings {
            state: "é".repeat(200),
            ..DiscordSettings::default()
        };
        let built = build(&settings);
        let state = built.activity.expect("activity")["state"]
            .as_str()
            .expect("state")
            .to_string();
        assert_eq!(state.chars().count(), 128);
        assert_eq!(built.lengths.state, 200);
        assert_eq!(built.warnings.len(), 1);
    }

    #[test]
    fn non_https_urls_are_dropped() {
        let settings = DiscordSettings {
            details_url: "http://example.com".into(),
            state_url: "https://example.com/s".into(),
            ..DiscordSettings::default()
        };
        let built = build(&settings);
        let activity = built.activity.expect("activity");
        assert!(activity.get("details_url").is_none());
        assert_eq!(activity["state_url"], "https://example.com/s");
        assert_eq!(built.warnings.len(), 1);

        let silent = build(&DiscordSettings::default());
        assert!(silent.warnings.is_empty());
    }

    #[test]
    fn party_rules() {
        let party = |size, max| {
            build(&DiscordSettings {
                party_size: size,
                party_max: max,
                ..DiscordSettings::default()
            })
        };
        let none = party(0, 0);
        assert!(none.activity.expect("activity").get("party").is_none());
        assert!(none.warnings.is_empty());

        let valid = party(2, 4).activity.expect("activity");
        assert_eq!(valid["party"], json!({ "size": [2, 4] }));

        for (size, max) in [(5, 4), (1, 0)] {
            let built = party(size, max);
            assert!(built.activity.expect("activity").get("party").is_none());
            assert_eq!(built.warnings.len(), 1);
        }
    }

    #[test]
    fn images_and_buttons_rules() {
        let empty = activity_of(&DiscordSettings::default());
        assert!(empty.get("assets").is_none());
        assert!(empty.get("buttons").is_none());

        let mut settings = DiscordSettings::default();
        settings.large_image.key = "elden".into();
        settings.large_image.text = "{name}".into();
        settings.large_image.url = "https://example.com/l".into();
        settings.small_image.text = "ignored".into();
        let activity = activity_of(&settings);
        assert_eq!(
            activity["assets"],
            json!({
                "large_image": "elden",
                "large_text": "Kiizuha",
                "large_url": "https://example.com/l",
            })
        );

        settings.buttons[0] = ButtonSettings {
            text: "b".repeat(40),
            url: "https://example.com".into(),
        };
        settings.buttons[1] = ButtonSettings {
            text: "Bad".into(),
            url: "http://example.com".into(),
        };
        let built = build(&settings);
        let activity = built.activity.expect("activity");
        let buttons = activity["buttons"].as_array().expect("buttons");
        assert_eq!(buttons.len(), 1);
        assert_eq!(buttons[0]["label"].as_str().expect("label").len(), 32);
        assert_eq!(buttons[0]["url"], "https://example.com");
        assert_eq!(built.warnings.len(), 1);

        settings.buttons[0].url = format!("https://{}", "a".repeat(520));
        let built = build(&settings);
        assert!(built.activity.expect("activity").get("buttons").is_none());
        assert_eq!(built.warnings.len(), 2);
    }

    #[test]
    fn character_playtime_start_is_now_minus_playtime() {
        let activity = activity_of(&DiscordSettings::default());
        assert_eq!(activity["timestamps"], json!({ "start": 6_400_000 }));
    }

    #[test]
    fn each_timestamp_mode() {
        let start_of = |mode| {
            activity_of(&timestamps_mode(mode))
                .get("timestamps")
                .cloned()
        };
        assert_eq!(
            start_of(TimestampMode::SinceConnection),
            Some(json!({ "start": 2_000 }))
        );
        assert_eq!(
            start_of(TimestampMode::SinceUpdate),
            Some(json!({ "start": 10_000_000 }))
        );
        assert_eq!(
            start_of(TimestampMode::SinceAppStart),
            Some(json!({ "start": 1_000 }))
        );
        assert_eq!(
            start_of(TimestampMode::LocalTime),
            Some(json!({ "start": 500 }))
        );
        assert_eq!(
            start_of(TimestampMode::Custom),
            Some(json!({ "start": 42 }))
        );
        assert_eq!(start_of(TimestampMode::None), None);

        let disconnected = PresenceClock {
            connected_ms: None,
            ..clock()
        };
        let built = build_activity(
            &timestamps_mode(TimestampMode::SinceConnection),
            Some(&slot()),
            &disconnected,
        );
        assert!(built
            .activity
            .expect("activity")
            .get("timestamps")
            .is_none());
    }

    #[test]
    fn custom_end_before_start_is_dropped() {
        let mut settings = timestamps_mode(TimestampMode::Custom);
        settings.custom_end_ms = Some(42);
        let built = build(&settings);
        assert_eq!(
            built.activity.expect("activity")["timestamps"],
            json!({ "start": 42 })
        );
        assert_eq!(built.warnings.len(), 1);

        settings.custom_end_ms = Some(100);
        let built = build(&settings);
        assert_eq!(
            built.activity.expect("activity")["timestamps"],
            json!({ "start": 42, "end": 100 })
        );
        assert!(built.warnings.is_empty());
    }

    #[test]
    fn set_activity_command_shape() {
        let activity = json!({ "details": "hello" });
        assert_eq!(
            set_activity_command(7, Some(&activity), "n1"),
            json!({
                "cmd": "SET_ACTIVITY",
                "args": { "pid": 7, "activity": { "details": "hello" } },
                "nonce": "n1",
            })
        );
        assert_eq!(
            set_activity_command(7, None, "n2"),
            json!({
                "cmd": "SET_ACTIVITY",
                "args": { "pid": 7, "activity": null },
                "nonce": "n2",
            })
        );
    }

    #[test]
    fn settings_round_trip_through_json() {
        let mut settings = DiscordSettings {
            application_id: "100000000000000001".into(),
            activity_type: ActivityType::Watching,
            timestamp: TimestampMode::SinceAppStart,
            custom_start_ms: Some(5),
            ..DiscordSettings::default()
        };
        settings.buttons[1].text = "Site".into();
        let text = serde_json::to_string(&settings).expect("serialize");
        assert!(text.contains("\"since-app-start\""));
        let back: DiscordSettings = serde_json::from_str(&text).expect("deserialize");
        assert_eq!(back, settings);

        let partial: DiscordSettings = serde_json::from_str("{}").expect("defaults");
        assert_eq!(partial, DiscordSettings::default());
    }
}
