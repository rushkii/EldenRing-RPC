//! Fonts embedded in the GUI binary, and which installed fonts can replace them.

use std::borrow::Cow;

use gpui_kit::gpui::App;

pub const BUNDLED_UI_FONT: &str = "Inter";
pub const BUNDLED_MONO_FONT: &str = "JetBrains Mono";

const BUNDLED_FONT_FILES: [&[u8]; 5] = [
    include_bytes!("../../assets/fonts/inter/Inter-Regular.ttf"),
    include_bytes!("../../assets/fonts/inter/Inter-Medium.ttf"),
    include_bytes!("../../assets/fonts/inter/Inter-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/jetbrains-mono/JetBrainsMono-Regular.ttf"),
    include_bytes!("../../assets/fonts/jetbrains-mono/JetBrainsMono-Medium.ttf"),
];

pub fn register_bundled_fonts(cx: &App) {
    let fonts = BUNDLED_FONT_FILES.map(Cow::Borrowed).to_vec();
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("warning: could not load the bundled fonts: {error}");
    }
}

/// Families that can be chosen; names starting with `.` are platform-internal.
pub fn installed_font_families(cx: &App) -> Vec<String> {
    cx.text_system()
        .all_font_names()
        .into_iter()
        .filter(|family| !family.starts_with('.'))
        .collect()
}

/// The bundled family first, then every other installed family, sorted and
/// without duplicates.
pub fn font_choices(bundled_family: &str, installed_families: &[String]) -> Vec<String> {
    let mut others: Vec<String> = installed_families
        .iter()
        .filter(|family| family.as_str() != bundled_family)
        .cloned()
        .collect();
    others.sort_unstable_by_key(|family| family.to_lowercase());
    others.dedup();
    let mut choices = vec![bundled_family.to_string()];
    choices.extend(others);
    choices
}

/// A family that is no longer installed falls back to the bundled one, so a
/// stale setting never leaves the GUI on an unknown font.
pub fn resolve_font_family(chosen: &str, bundled_family: &str, installed: &[String]) -> String {
    if installed.iter().any(|family| family == chosen) {
        chosen.to_string()
    } else {
        bundled_family.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn choices_start_with_the_bundled_font() {
        let choices = font_choices(
            BUNDLED_UI_FONT,
            &installed(&["Segoe UI", "Arial", "Inter", "Arial"]),
        );

        assert_eq!(choices, ["Inter", "Arial", "Segoe UI"]);
    }

    #[test]
    fn uninstalled_choice_falls_back_to_the_bundled_font() {
        let available = installed(&["Segoe UI", "Inter"]);

        assert_eq!(
            resolve_font_family("Segoe UI", BUNDLED_UI_FONT, &available),
            "Segoe UI"
        );
        assert_eq!(
            resolve_font_family("Removed Font", BUNDLED_UI_FONT, &available),
            "Inter"
        );
        assert_eq!(
            resolve_font_family(BUNDLED_UI_FONT, BUNDLED_UI_FONT, &[]),
            "Inter"
        );
    }
}
