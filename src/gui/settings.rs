use std::{
    error::Error,
    fmt, fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    config::TEMP_COPY_DIR_NAME,
    gui::fonts::{BUNDLED_MONO_FONT, BUNDLED_UI_FONT},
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
    appdata_dir
        .join(TEMP_COPY_DIR_NAME)
        .join(SETTINGS_FILE_NAME)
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
    serde_json::from_slice(&stored).unwrap_or_else(|error| {
        eprintln!(
            "warning: settings {} are invalid ({error}); using defaults",
            path.display()
        );
        GuiSettings::default()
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
    fn settings_path_is_under_eldenring_rpc() {
        let appdata = std::path::Path::new(r"C:\Users\a\AppData\Roaming");
        assert_eq!(
            settings_path(appdata),
            appdata.join("eldenring-rpc").join("settings.json")
        );
    }
}
