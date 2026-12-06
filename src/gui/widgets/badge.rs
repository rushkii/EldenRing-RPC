use gpui_kit::{
    component::h_flex,
    gpui::{
        div, prelude::FluentBuilder as _, px, Hsla, IntoElement, ParentElement, SharedString,
        Styled,
    },
};

const BADGE_HEIGHT: f32 = 20.;
const BADGE_DOT_SIZE: f32 = 6.;

/// shadcn badge (mira): status is always a word, the dot only reinforces it.
pub fn status_badge(
    label: impl Into<SharedString>,
    text_color: Hsla,
    fill: Hsla,
    with_dot: bool,
) -> impl IntoElement {
    h_flex()
        .flex_shrink_0()
        .h(px(BADGE_HEIGHT))
        .px(px(8.))
        .gap(px(5.))
        .rounded_full()
        .bg(fill)
        .text_color(text_color)
        .text_size(px(10.))
        .font_weight(gpui_kit::gpui::FontWeight::MEDIUM)
        .when(with_dot, |badge| {
            badge.child(div().size(px(BADGE_DOT_SIZE)).rounded_full().bg(text_color))
        })
        .child(label.into())
}

pub fn outline_badge(
    label: impl Into<SharedString>,
    text_color: Hsla,
    border: Hsla,
) -> impl IntoElement {
    h_flex()
        .flex_shrink_0()
        .h(px(BADGE_HEIGHT))
        .px(px(8.))
        .rounded_full()
        .border_1()
        .border_color(border)
        .text_color(text_color)
        .text_size(px(10.))
        .font_weight(gpui_kit::gpui::FontWeight::MEDIUM)
        .child(label.into())
}
