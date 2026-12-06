use gpui_kit::{
    assets::IconName,
    component::{v_flex, ActiveTheme, Icon},
    gpui::{div, px, App, IntoElement, ParentElement, Styled},
};

use crate::gui::{
    discord_status::DiscordStatus,
    widgets::{
        card::{card, page_header},
        page::centered_page,
    },
};

const PAGE_DESCRIPTION: &str = "Shows the active character as your Discord Rich Presence.";
const NOT_AVAILABLE_TITLE: &str = "Rich Presence is not available yet";
const NOT_AVAILABLE_BODY: &str = "It comes in the next part. Until then, use the Stdout page to send each change to another tool.";
const OFFLINE_DETAIL: &str =
    "Discord isn't running. Start the Discord desktop app; this is checked every 10 s.";
const CONTENT_MAX_WIDTH: f32 = 720.;

/// Placeholder until the Discord IPC client and editor (Part 2) exist, so the
/// sidebar item leads somewhere instead of doing nothing.
pub fn discord_page(discord: &DiscordStatus, cx: &App) -> impl IntoElement {
    let detail = match discord {
        DiscordStatus::Running { pipe } => {
            format!("Discord is running (found on discord-ipc-{pipe}).")
        }
        DiscordStatus::Connecting { pipe } => {
            format!("Connecting to Discord on discord-ipc-{pipe}.")
        }
        DiscordStatus::Connected { user, .. } => {
            format!("Connected as {}.", user.display_name())
        }
        DiscordStatus::Error { message, .. } => message.clone(),
        DiscordStatus::Offline => OFFLINE_DETAIL.to_string(),
    };
    let theme = cx.theme();
    let content = v_flex()
        .gap(px(20.))
        .child(page_header("Discord", PAGE_DESCRIPTION, cx))
        .child(
            card(cx).items_center().py(px(32.)).child(
                v_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Icon::new(IconName::Radio)
                            .size(px(24.))
                            .text_color(theme.muted_foreground),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .text_color(theme.foreground)
                            .child(NOT_AVAILABLE_TITLE),
                    )
                    .child(
                        div()
                            .max_w(px(420.))
                            .text_center()
                            .text_size(px(12.))
                            .text_color(theme.muted_foreground)
                            .child(NOT_AVAILABLE_BODY),
                    )
                    .child(
                        div()
                            .max_w(px(420.))
                            .text_center()
                            .text_size(px(12.))
                            .text_color(theme.muted_foreground)
                            .child(detail),
                    ),
            ),
        );
    centered_page("discord-page", CONTENT_MAX_WIDTH, content)
}
