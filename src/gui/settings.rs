use std::{
    error::Error,
    fmt, fs, io,
    path::{Path, PathBuf},
};

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;

use crate::{
    config::APP_DATA_DIR_NAME,
    gui::{
        cli_line::single_line_template,
        fonts::{BUNDLED_MONO_FONT, BUNDLED_UI_FONT},
    },
    output::{text::DEFAULT_TEXT_TEMPLATE, OutputMode},
    temp_copy::is_inside,
};

const SETTINGS_FILE_NAME: &str = "settings.json";
const TEMP_FILE_EXTENSION: &str = "json.tmp";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StdoutSettings {
    pub output_mode: OutputMode,
    pub text_template: String,
}

impl Default for StdoutSettings {
    fn default() -> Self {
        Self {
            output_mode: OutputMode::Text,
            text_template: DEFAULT_TEXT_TEMPLATE.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FontSettings {
    pub ui_font_family: String,
    pub mono_font_family: String,
}

impl Default for FontSettings {
    fn default() -> Self {
        Self {
            ui_font_family: BUNDLED_UI_FONT.to_string(),
            mono_font_family: BUNDLED_MONO_FONT.to_string(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GuiSettings {
    pub stdout: StdoutSettings,
    pub fonts: FontSettings,
    pub manual_save_path: Option<PathBuf>,
    pub selected_profile: Option<PathBuf>,
}

#[derive(Debug)]
pub enum SettingsError {
    InsideSaveFolder { settings_dir: PathBuf },
    Io(io::Error),
    Serialize(serde_json::Error),
}

impl fmt::Display for SettingsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InsideSaveFolder { settings_dir } => write!(
                formatter,
                "the settings folder {} is inside the save folder; refusing to write there",
                settings_dir.display()
            ),
            Self::Io(error) => write!(formatter, "could not write settings: {error}"),
            Self::Serialize(error) => write!(formatter, "could not encode settings: {error}"),
        }
    }
}

impl Error for SettingsError {}

/// `<appdata>\eldenring-rpc\settings.json`.
pub fn settings_path(appdata_dir: &Path) -> PathBuf {
    appdata_dir.join(APP_DATA_DIR_NAME).join(SETTINGS_FILE_NAME)
}

/// A missing file is the normal first run; an unreadable one is reported and
/// left untouched until the user changes a setting.
pub fn load_settings(path: &Path) -> GuiSettings {
    let stored = match fs::read(path) {
        Ok(stored) => stored,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return GuiSettings::default(),
        Err(error) => {
            eprintln!(
                "warning: could not read settings {}: {error}; using defaults",
                path.display()
            );
            return GuiSettings::default();
        }
    };
    let stored: Value = match serde_json::from_slice(&stored) {
        Ok(stored) => stored,
        Err(error) => {
            eprintln!(
                "warning: settings {} are invalid ({error}); using defaults",
                path.display()
            );
            return GuiSettings::default();
        }
    };
    let mut settings = settings_from_json(&stored);
    settings.stdout.text_template = single_line_template(&settings.stdout.text_template);
    settings
}

// Field by field, so one hand-edited mistake resets only that field.
fn settings_from_json(stored: &Value) -> GuiSettings {
    let defaults = GuiSettings::default();
    let stdout = stored.get("stdout");
    let fonts = stored.get("fonts");
    GuiSettings {
        stdout: StdoutSettings {
            output_mode: field_or(stdout, "stdout.output_mode", defaults.stdout.output_mode),
            text_template: field_or(
                stdout,
                "stdout.text_template",
                defaults.stdout.text_template,
            ),
        },
        fonts: FontSettings {
            ui_font_family: field_or(fonts, "fonts.ui_font_family", defaults.fonts.ui_font_family),
            mono_font_family: field_or(
                fonts,
                "fonts.mono_font_family",
                defaults.fonts.mono_font_family,
            ),
        },
        manual_save_path: field_or(Some(stored), "manual_save_path", defaults.manual_save_path),
        selected_profile: field_or(Some(stored), "selected_profile", defaults.selected_profile),
    }
}

/// `dotted_name`'s last segment is the key inside `section`; the full name is
/// only for the warning.
fn field_or<T: DeserializeOwned>(section: Option<&Value>, dotted_name: &str, default: T) -> T {
    let key = dotted_name.rsplit('.').next().unwrap_or(dotted_name);
    let Some(stored) = section.and_then(|section| section.get(key)) else {
        return default;
    };
    T::deserialize(stored).unwrap_or_else(|error| {
        eprintln!("warning: setting {dotted_name} is invalid ({error}); using its default");
        default
    })
}

/// Writes atomically (temp file, then rename) and never inside `save_root`.
pub fn save_settings(
    path: &Path,
    save_root: &Path,
    settings: &GuiSettings,
) -> Result<(), SettingsError> {
    let settings_dir = path.parent().unwrap_or(Path::new("."));
    if is_inside(settings_dir, save_root) {
        return Err(SettingsError::InsideSaveFolder {
            settings_dir: settings_dir.to_path_buf(),
        });
    }
    let encoded = serde_json::to_vec_pretty(settings).map_err(SettingsError::Serialize)?;
    fs::create_dir_all(settings_dir).map_err(SettingsError::Io)?;
    let temp_path = path.with_extension(TEMP_FILE_EXTENSION);
    fs::write(&temp_path, encoded).map_err(SettingsError::Io)?;
    fs::rename(&temp_path, path).map_err(SettingsError::Io)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::{
        gui::fonts::{BUNDLED_MONO_FONT, BUNDLED_UI_FONT},
        test_scratch::ScratchDir,
    };

    #[test]
    fn missing_file_gives_defaults() {
        let scratch = ScratchDir::new("settings_missing");
        let settings = load_settings(&scratch.path().join("none.json"));
        assert_eq!(settings, GuiSettings::default());
        assert_eq!(settings.stdout.output_mode, OutputMode::Text);
        assert_eq!(settings.stdout.text_template, DEFAULT_TEXT_TEMPLATE);
    }

    #[test]
    fn corrupt_file_gives_defaults_and_is_left_alone() {
        let scratch = ScratchDir::new("settings_corrupt");
        let path = scratch.path().join("settings.json");
        fs::write(&path, b"{not json").unwrap();

        assert_eq!(load_settings(&path), GuiSettings::default());
        assert_eq!(fs::read(&path).unwrap(), b"{not json");
    }

    #[test]
    fn round_trip() {
        let scratch = ScratchDir::new("settings_round_trip");
        let save_root = scratch.path().join("EldenRing");
        let path = scratch.path().join("eldenring-rpc").join("settings.json");
        let mut settings = GuiSettings::default();
        settings.stdout.output_mode = OutputMode::PrettyJson;
        settings.stdout.text_template = "{name}".to_string();
        settings.manual_save_path = Some(scratch.path().join("ER0000.sl2"));

        save_settings(&path, &save_root, &settings).unwrap();

        assert_eq!(load_settings(&path), settings);
        assert!(!path.with_extension("json.tmp").exists());
        let stored = fs::read_to_string(&path).unwrap();
        assert!(stored.contains("\"pretty-json\""), "{stored}");
    }

    #[test]
    fn refuses_inside_save_root() {
        let scratch = ScratchDir::new("settings_inside_save_root");
        let save_root = scratch.path().join("EldenRing");
        let path = save_root.join("x").join("settings.json");

        let result = save_settings(&path, &save_root, &GuiSettings::default());

        assert!(matches!(
            result,
            Err(SettingsError::InsideSaveFolder { .. })
        ));
        assert!(!save_root.exists());
    }

    #[test]
    fn older_file_without_fonts_gets_bundled_fonts() {
        let scratch = ScratchDir::new("settings_without_fonts");
        let path = scratch.path().join("settings.json");
        fs::write(&path, br#"{"stdout": {"output_mode": "json"}}"#).unwrap();

        let settings = load_settings(&path);

        assert_eq!(settings.stdout.output_mode, OutputMode::Json);
        assert_eq!(settings.fonts.ui_font_family, BUNDLED_UI_FONT);
        assert_eq!(settings.fonts.mono_font_family, BUNDLED_MONO_FONT);
    }

    #[test]
    fn a_hand_edited_template_with_line_breaks_loads_as_one_line() {
        let scratch = ScratchDir::new("settings_multiline_template");
        let path = scratch.path().join("settings.json");
        fs::write(
            &path,
            br#"{"stdout": {"text_template": "{name}\r\nLv {level}"}}"#,
        )
        .unwrap();

        assert_eq!(
            load_settings(&path).stdout.text_template,
            "{name} Lv {level}"
        );
    }

    #[test]
    fn one_invalid_field_keeps_the_valid_ones() {
        let scratch = ScratchDir::new("settings_one_invalid_field");
        let path = scratch.path().join("settings.json");
        fs::write(
            &path,
            br#"{
                "stdout": {"output_mode": "xml", "text_template": "{name}"},
                "fonts": {"ui_font_family": 5, "mono_font_family": "Consolas"},
                "manual_save_path": "D:/Backups/ER0000.sl2",
                "selected_profile": ["not", "a", "path"]
            }"#,
        )
        .unwrap();

        let settings = load_settings(&path);

        assert_eq!(settings.stdout.output_mode, OutputMode::Text);
        assert_eq!(settings.stdout.text_template, "{name}");
        assert_eq!(settings.fonts.ui_font_family, BUNDLED_UI_FONT);
        assert_eq!(settings.fonts.mono_font_family, "Consolas");
        assert_eq!(
            settings.manual_save_path,
            Some(std::path::PathBuf::from("D:/Backups/ER0000.sl2"))
        );
        assert_eq!(settings.selected_profile, None);
    }

    #[test]
    fn settings_path_is_under_eldenring_rpc() {
        let appdata = std::path::Path::new(r"C:\Users\a\AppData\Roaming");
        assert_eq!(
            settings_path(appdata),
            appdata.join("eldenring-rpc").join("settings.json")
        );
    }
}
