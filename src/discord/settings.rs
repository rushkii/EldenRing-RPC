use serde::{Deserialize, Serialize};

const DEFAULT_DETAILS: &str = "{name} · Lv {level}";
const DEFAULT_STATE: &str = "Runes {runes} · {playtime}";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ActivityType {
    #[default]
    Playing,
    Listening,
    Watching,
    Competing,
}

impl ActivityType {
    pub fn code(self) -> u8 {
        match self {
            ActivityType::Playing => 0,
            ActivityType::Listening => 2,
            ActivityType::Watching => 3,
            ActivityType::Competing => 5,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ActivityType::Playing => "Playing",
            ActivityType::Listening => "Listening to",
            ActivityType::Watching => "Watching",
            ActivityType::Competing => "Competing in",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StatusDisplay {
    #[default]
    Name,
    State,
    Details,
}

impl StatusDisplay {
    pub fn code(self) -> u8 {
        match self {
            StatusDisplay::Name => 0,
            StatusDisplay::State => 1,
            StatusDisplay::Details => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TimestampMode {
    SinceConnection,
    SinceUpdate,
    SinceAppStart,
    LocalTime,
    #[default]
    CharacterPlaytime,
    Custom,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ImageSettings {
    pub key: String,
    pub text: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ButtonSettings {
    pub text: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiscordSettings {
    pub application_id: String,
    pub activity_type: ActivityType,
    pub status_display: StatusDisplay,
    pub details: String,
    pub details_url: String,
    pub state: String,
    pub state_url: String,
    pub party_size: u32,
    pub party_max: u32,
    pub timestamp: TimestampMode,
    pub custom_start_ms: Option<i64>,
    pub custom_end_ms: Option<i64>,
    pub large_image: ImageSettings,
    pub small_image: ImageSettings,
    pub buttons: [ButtonSettings; 2],
    pub update_on_save_change: bool,
    /// Connect when Elden Ring starts and disconnect when it quits, instead
    /// of staying connected whenever an Application ID is set.
    pub connect_while_game_runs: bool,
}

impl Default for DiscordSettings {
    fn default() -> Self {
        DiscordSettings {
            application_id: String::new(),
            activity_type: ActivityType::default(),
            status_display: StatusDisplay::default(),
            details: DEFAULT_DETAILS.to_string(),
            details_url: String::new(),
            state: DEFAULT_STATE.to_string(),
            state_url: String::new(),
            party_size: 0,
            party_max: 0,
            timestamp: TimestampMode::default(),
            custom_start_ms: None,
            custom_end_ms: None,
            large_image: ImageSettings::default(),
            small_image: ImageSettings::default(),
            buttons: [ButtonSettings::default(), ButtonSettings::default()],
            update_on_save_change: true,
            connect_while_game_runs: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connecting_follows_the_game_by_default() {
        assert!(DiscordSettings::default().connect_while_game_runs);
    }

    #[test]
    fn an_older_discord_section_follows_the_game() {
        let stored: DiscordSettings =
            serde_json::from_str(r#"{"application_id": "100000000000000001"}"#).unwrap();

        assert!(stored.connect_while_game_runs);
    }
}
