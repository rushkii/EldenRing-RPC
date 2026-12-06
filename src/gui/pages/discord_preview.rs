//! Render helpers of the Discord page for the image, button and Preview cards.
//! They hold no page state: the inputs and the preview lines are passed in.

use gpui_kit::{
    component::{
        h_flex,
        input::{Input, InputState},
        tooltip::Tooltip,
        v_flex, ActiveTheme, Sizable as _,
    },
    gpui::{
        div, prelude::FluentBuilder as _, px, App, Div, Entity, FontWeight, InteractiveElement,
        IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled,
    },
};

use crate::gui::{
    pages::discord_model::PreviewLines,
    theme::AppColors,
    widgets::card::{card, card_title},
};

const ROW_LABEL_WIDTH: f32 = 36.;
const CARD_PAIR_GAP: f32 = 16.;
const LARGE_IMAGE_SIZE: f32 = 64.;
const SMALL_IMAGE_SIZE: f32 = 24.;
const SMALL_IMAGE_OFFSET: f32 = -4.;
const PREVIEW_RADIUS: f32 = 8.;
const PREVIEW_BUTTON_HEIGHT: f32 = 28.;
/// The Discord client cannot be asked for the application name over IPC.
const APP_NAME: &str = "ELDEN RING";
const NO_IMAGE_LABEL: &str = "no image";
const NO_ACTIVITY_TEXT: &str =
    "No presence: there is no active character, so Discord shows nothing.";
const RATE_LIMIT_NOTE: &str = "Discord accepts about 5 updates per 20 s. Bursts of save changes are sent as one update, so Discord can lag a few seconds behind this preview.";

pub struct ImageInputs<'a> {
    pub key: &'a Entity<InputState>,
    pub text: &'a Entity<InputState>,
    pub url: &'a Entity<InputState>,
}

pub fn image_card(title: &'static str, inputs: ImageInputs, cx: &App) -> Div {
    card(cx)
        .flex_1()
        .min_w_0()
        .child(card_title(title, cx))
        .child(input_row("Key", inputs.key, cx))
        .child(input_row("Text", inputs.text, cx))
        .child(input_row("URL", inputs.url, cx))
}

pub fn button_card(
    title: &'static str,
    text: &Entity<InputState>,
    url: &Entity<InputState>,
    cx: &App,
) -> Div {
    card(cx)
        .flex_1()
        .min_w_0()
        .child(card_title(title, cx))
        .child(input_row("Text", text, cx))
        .child(input_row("URL", url, cx))
}

pub fn card_pair(left: Div, right: Div) -> Div {
    h_flex()
        .items_start()
        .gap(px(CARD_PAIR_GAP))
        .child(left)
        .child(right)
}

fn input_row(label: &'static str, input: &Entity<InputState>, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    h_flex()
        .gap(px(8.))
        .child(
            div()
                .w(px(ROW_LABEL_WIDTH))
                .flex_shrink_0()
                .text_size(px(12.))
                .text_color(theme.muted_foreground)
                .child(label),
        )
        .child(
            div().flex_1().min_w_0().child(
                Input::new(input)
                    .small()
                    .font_family(theme.mono_font_family.clone()),
            ),
        )
}

pub fn preview_card(lines: &PreviewLines, has_activity: bool, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let hover_texts = lines.hover_texts.iter().map(|hover_text| {
        div()
            .text_size(px(12.))
            .text_color(muted)
            .child(hover_text.clone())
    });
    card(cx)
        .child(card_title("Preview", cx))
        .child(if has_activity {
            presence_mock(lines, cx).into_any_element()
        } else {
            div()
                .text_size(px(12.))
                .text_color(muted)
                .child(NO_ACTIVITY_TEXT)
                .into_any_element()
        })
        .when(!lines.hover_texts.is_empty(), |card| {
            card.child(
                v_flex()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.foreground)
                            .child("Hover texts"),
                    )
                    .children(hover_texts),
            )
        })
        .child(
            div()
                .text_size(px(12.))
                .text_color(muted)
                .child(RATE_LIMIT_NOTE),
        )
}

/// Roughly the activity block of a Discord profile.
fn presence_mock(lines: &PreviewLines, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let text_line = |text: &Option<String>| {
        text.as_ref().map(|text| {
            div()
                .truncate()
                .text_size(px(12.))
                .text_color(theme.foreground)
                .child(text.clone())
        })
    };
    let buttons = lines.buttons.iter().map(|label| {
        h_flex()
            .h(px(PREVIEW_BUTTON_HEIGHT))
            .justify_center()
            .rounded(px(4.))
            .bg(theme.secondary)
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.secondary_foreground)
            .child(div().truncate().child(label.clone()))
    });
    v_flex()
        .p(px(12.))
        .gap(px(8.))
        .rounded(px(PREVIEW_RADIUS))
        .bg(theme.background)
        .child(
            div()
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.muted_foreground)
                .child(lines.type_label),
        )
        .child(
            h_flex()
                .items_start()
                .gap(px(12.))
                .child(image_placeholder(lines, cx))
                .child(
                    v_flex()
                        .min_w_0()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.foreground)
                                .child(APP_NAME),
                        )
                        .children(text_line(&lines.details))
                        .children(text_line(&lines.state))
                        .children(lines.counter.as_ref().map(|counter| {
                            div()
                                .text_size(px(12.))
                                .font_family(theme.mono_font_family.clone())
                                .text_color(AppColors::global(cx).success)
                                .child(counter.clone())
                        })),
                ),
        )
        .children(buttons)
}

/// The app cannot fetch assets by key, so the key itself is the picture.
fn image_placeholder(lines: &PreviewLines, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let label: SharedString = lines
        .large_image
        .clone()
        .unwrap_or_else(|| NO_IMAGE_LABEL.to_string())
        .into();
    div()
        .relative()
        .flex_shrink_0()
        .size(px(LARGE_IMAGE_SIZE))
        .child(
            h_flex()
                .size_full()
                .p(px(4.))
                .justify_center()
                .rounded(px(PREVIEW_RADIUS))
                .border_1()
                .border_color(theme.border)
                .bg(theme.muted)
                .text_size(px(9.))
                .font_family(theme.mono_font_family.clone())
                .text_color(theme.muted_foreground)
                .overflow_hidden()
                .child(div().text_center().line_clamp(3).child(label)),
        )
        .children(lines.small_image.as_ref().map(|small_key| {
            let tooltip_text: SharedString = format!("Small image: {small_key}").into();
            h_flex()
                .id("preview-small-image")
                .absolute()
                .right(px(SMALL_IMAGE_OFFSET))
                .bottom(px(SMALL_IMAGE_OFFSET))
                .size(px(SMALL_IMAGE_SIZE))
                .justify_center()
                .rounded_full()
                .border_2()
                .border_color(theme.background)
                .bg(theme.accent)
                .text_size(px(8.))
                .font_family(theme.mono_font_family.clone())
                .text_color(theme.accent_foreground)
                .overflow_hidden()
                .child(first_char_upper(small_key))
                .tooltip(move |window, cx| Tooltip::new(tooltip_text.clone()).build(window, cx))
        }))
}

fn first_char_upper(key: &str) -> String {
    key.chars()
        .next()
        .map(|first| first.to_uppercase().collect())
        .unwrap_or_default()
}
