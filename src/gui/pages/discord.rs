use gpui_kit::{
    assets::IconName,
    component::{v_flex, ActiveTheme, Icon},
    gpui::{div, px, App, IntoElement, ParentElement, Styled},
};

use crate::gui::widgets::card::{card, page_header};

const PAGE_DESCRIPTION: &str = "Shows the active character as your Discord Rich Presence.";
const NOT_AVAILABLE_TITLE: &str = "Not available yet";
const NOT_AVAILABLE_BODY: &str = "Discord Rich Presence comes in the next part. Until then, use the Stdout page to send each change to another tool.";
const CONTENT_MAX_WIDTH: f32 = 720.;

/// Placeholder until the Discord IPC client and editor (Part 2) exist, so the
/// sidebar item leads somewhere instead of doing nothing.
pub fn discord_page(cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    v_flex()
        .flex_1()
        .min_h_0()
        .p(px(24.))
        .gap(px(20.))
        .max_w(px(CONTENT_MAX_WIDTH))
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
                    ),
            ),
        )
}
