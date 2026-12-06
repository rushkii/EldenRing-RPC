use std::time::SystemTime;

use gpui_kit::{
    component::{h_flex, ActiveTheme},
    gpui::{
        div, px, App, ClickEvent, InteractiveElement, IntoElement, ParentElement,
        StatefulInteractiveElement, Styled, Window,
    },
};

use crate::gui::{app_state::AppState, save_source::SaveSource, theme::AppColors};

const STATUS_BAR_HEIGHT: f32 = 28.;
const STATUS_DOT_SIZE: f32 = 6.;
const DISCORD_STATUS_PLACEHOLDER: &str = "Discord · Offline";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatcherTone {
    Watching,
    Error,
    Idle,
}

/// The left half of the status bar, with the clock injected so it can be tested.
pub fn watcher_status(
    state: &AppState,
    format_time: impl Fn(SystemTime) -> String,
) -> (WatcherTone, String) {
    let Some(watched_path) = state.save_source.watched_path() else {
        return (WatcherTone::Idle, "Save not found".to_string());
    };
    if let Some(error) = &state.last_error {
        return (WatcherTone::Error, format!("Parse error: {error}"));
    }
    let file_name = watched_path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let text = match state.last_change {
        Some(changed_at) => format!(
            "Watching {file_name} · last change {}",
            format_time(changed_at)
        ),
        None => format!("Watching {file_name}"),
    };
    (WatcherTone::Watching, text)
}

pub fn local_clock_time(moment: SystemTime) -> String {
    chrono::DateTime::<chrono::Local>::from(moment)
        .format("%H:%M:%S")
        .to_string()
}

pub fn status_bar(
    state: &AppState,
    on_watcher_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_discord_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let colors = AppColors::global(cx);
    let (tone, text) = watcher_status(state, local_clock_time);
    let dot_color = match (tone, &state.save_source) {
        (WatcherTone::Watching, _) => colors.success,
        (WatcherTone::Error, _) | (_, SaveSource::Unreadable { .. }) => theme.danger,
        (WatcherTone::Idle, _) => theme.muted_foreground,
    };
    h_flex()
        .h(px(STATUS_BAR_HEIGHT))
        .flex_shrink_0()
        .px(px(24.))
        .justify_between()
        .border_t_1()
        .border_color(theme.border)
        .text_size(px(11.))
        .text_color(theme.muted_foreground)
        .child(
            h_flex()
                .id("watcher-status")
                .gap(px(6.))
                .cursor_pointer()
                .on_click(on_watcher_click)
                .child(div().size(px(STATUS_DOT_SIZE)).rounded_full().bg(dot_color))
                .child(text),
        )
        .child(
            div()
                .id("discord-status")
                .cursor_pointer()
                .on_click(on_discord_click)
                .child(DISCORD_STATUS_PLACEHOLDER),
        )
}

#[cfg(test)]
mod tests {
    use std::{path::PathBuf, time::SystemTime};

    use super::*;
    use crate::gui::{save_source::SaveSource, settings::GuiSettings};

    fn fixed_clock(_: SystemTime) -> String {
        "14:02:31".to_string()
    }

    fn state_with(save_source: SaveSource) -> AppState {
        AppState::new(save_source, GuiSettings::default())
    }

    #[test]
    fn watching_before_and_after_a_change() {
        let mut state = state_with(SaveSource::Detected {
            path: PathBuf::from(r"C:\saves\76561190000000001\ER0000.sl2"),
        });
        assert_eq!(
            watcher_status(&state, fixed_clock),
            (WatcherTone::Watching, "Watching ER0000.sl2".to_string())
        );

        state.last_change = Some(SystemTime::UNIX_EPOCH);
        assert_eq!(
            watcher_status(&state, fixed_clock),
            (
                WatcherTone::Watching,
                "Watching ER0000.sl2 · last change 14:02:31".to_string()
            )
        );
    }

    #[test]
    fn not_found_and_parse_error() {
        let not_found = state_with(SaveSource::NotFound {
            message: String::new(),
        });
        assert_eq!(
            watcher_status(&not_found, fixed_clock),
            (WatcherTone::Idle, "Save not found".to_string())
        );

        let mut failed = state_with(SaveSource::Detected {
            path: PathBuf::from(r"C:\saves\ER0000.sl2"),
        });
        failed.last_error = Some("BND4 at offset 0x0: bad magic".to_string());
        assert_eq!(
            watcher_status(&failed, fixed_clock),
            (
                WatcherTone::Error,
                "Parse error: BND4 at offset 0x0: bad magic".to_string()
            )
        );
    }
}
