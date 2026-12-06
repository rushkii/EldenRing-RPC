use gpui_kit::{
    component::{v_flex, ActiveTheme},
    gpui::{div, px, App, Div, FontWeight, IntoElement, ParentElement, Styled},
};

use crate::gui::theme::AppColors;

pub fn card(cx: &App) -> Div {
    let colors = AppColors::global(cx);
    v_flex()
        .p(px(16.))
        .gap(px(12.))
        .rounded(colors.card_radius)
        .border_1()
        .border_color(colors.card_border)
        .bg(colors.card)
}

pub fn card_title(title: &'static str, cx: &App) -> impl IntoElement {
    div()
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().foreground)
        .child(title)
}

pub fn page_header(title: &'static str, description: &'static str, cx: &App) -> Div {
    let theme = cx.theme();
    v_flex()
        .gap(px(4.))
        .min_w_0()
        .child(
            div()
                .text_size(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.foreground)
                .child(title),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(theme.muted_foreground)
                .child(description),
        )
}
