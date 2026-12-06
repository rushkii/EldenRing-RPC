use gpui_kit::{
    component::{h_flex, tooltip::Tooltip, ActiveTheme},
    gpui::{
        div, px, App, ClickEvent, InteractiveElement, IntoElement, ParentElement, SharedString,
        StatefulInteractiveElement, Styled, Window,
    },
};

use crate::gui::theme::AppColors;

const CHIP_HEIGHT: f32 = 24.;
const CHIP_RADIUS: f32 = 6.;

/// `{key}` followed by its live value; clicking inserts the key.
pub fn placeholder_chip(
    key: &'static str,
    value: String,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let colors = AppColors::global(cx);
    let tooltip_text: SharedString = format!("Insert {{{key}}}").into();
    h_flex()
        .id(SharedString::from(format!("placeholder-{key}")))
        .h(px(CHIP_HEIGHT))
        .px(px(8.))
        .gap(px(6.))
        .min_w_0()
        .rounded(px(CHIP_RADIUS))
        .border_1()
        .border_color(theme.input)
        .bg(colors.input_fill)
        .cursor_pointer()
        .hover(|chip| chip.bg(theme.muted))
        .text_size(px(11.))
        .child(
            div()
                .flex_shrink_0()
                .font_family(theme.mono_font_family.clone())
                .text_color(theme.foreground)
                .child(format!("{{{key}}}")),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(theme.muted_foreground)
                .child(value),
        )
        .tooltip(move |window, cx| Tooltip::new(tooltip_text.clone()).build(window, cx))
        .on_click(on_click)
}
