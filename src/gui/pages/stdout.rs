use gpui_kit::{
    assets::IconName,
    component::{
        alert::Alert,
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{Input, InputEvent, InputState},
        scroll::ScrollableElement as _,
        tab::{Tab, TabBar},
        v_flex, ActiveTheme, Sizable as _,
    },
    gpui::{
        div, px, AnyElement, App, AppContext as _, ClipboardItem, Context, Entity, EventEmitter,
        FontWeight, HighlightStyle, InteractiveElement, IntoElement, ParentElement, Render,
        SharedString, Styled, StyledText, Subscription, UnderlineStyle, Window,
    },
};

use crate::{
    gui::{
        app_state::AppState,
        cli_line::{cli_command, single_line_template},
        pages::stdout_model::{
            filtered_groups, output_mode_index, placeholder_counts, placeholder_key_count,
            unknown_placeholder_alert, with_placeholder_appended, OUTPUT_MODES,
        },
        theme::AppColors,
        widgets::placeholder_chip::placeholder_chip,
    },
    output::{
        json::{save_changed_json, JsonStyle},
        text::{resolved_value, template_segments, TemplateSegment, DEFAULT_TEXT_TEMPLATE},
        OutputMode,
    },
};

const MAIN_COLUMN_WIDTH: (f32, f32) = (420., 520.);
const SIDE_COLUMN_WIDTH: (f32, f32) = (320., 340.);
const COLUMN_GAP: f32 = 16.;
const PLACEHOLDER_LIST_MAX_HEIGHT: f32 = 640.;
const JSON_PREVIEW_MAX_HEIGHT: f32 = 360.;
const PAGE_DESCRIPTION: &str = "One entry is printed per save change. Text mode uses the template below; both JSON modes ignore it.";
const TEMPLATE_HELP: &str =
    "Click a placeholder to append it. Unknown keys and stray braces are printed as-is.";
const TEMPLATE_IGNORED: &str = "Ignored in JSON modes. Switch to Text to use the template.";
const NO_ACTIVE_CHARACTER: &str = "no active character";
const EMPTY_LINE: &str = "(empty line)";
const NO_VALUE: &str = "–";
const FILTER_PLACEHOLDER: &str = "Filter, e.g. hp or bless";
const OUTPUT_MODE_LABELS: [&str; 3] = ["Text", "JSON", "Pretty JSON"];

/// Emitted after every edit to the stdout settings; the workspace saves them.
pub struct StdoutSettingsChanged;

impl EventEmitter<StdoutSettingsChanged> for StdoutPage {}

pub struct StdoutPage {
    state: Entity<AppState>,
    template_input: Entity<InputState>,
    filter_input: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl StdoutPage {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let template = state.read(cx).settings.stdout.text_template.clone();
        let template_input = cx.new(|cx| InputState::new(window, cx).default_value(template));
        let filter_input = cx.new(|cx| InputState::new(window, cx).placeholder(FILTER_PLACEHOLDER));
        let subscriptions = vec![
            cx.subscribe_in(&template_input, window, Self::on_template_event),
            cx.subscribe(&filter_input, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.observe(&state, |_, _, cx| cx.notify()),
        ];
        Self {
            state,
            template_input,
            filter_input,
            _subscriptions: subscriptions,
        }
    }

    fn on_template_event(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(event, InputEvent::Change) {
            return;
        }
        let typed = input.read(cx).value().to_string();
        let single_line = single_line_template(&typed);
        if single_line != typed {
            input.update(cx, |input, cx| {
                input.set_value(single_line.clone(), window, cx)
            });
        }
        self.edit_stdout_settings(cx, |stdout| stdout.text_template = single_line);
    }

    fn set_template(&mut self, template: String, window: &mut Window, cx: &mut Context<Self>) {
        self.template_input.update(cx, |input, cx| {
            input.set_value(template.clone(), window, cx)
        });
        self.edit_stdout_settings(cx, |stdout| stdout.text_template = template);
    }

    fn append_placeholder(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let template = self.state.read(cx).settings.stdout.text_template.clone();
        self.edit_stdout_settings(cx, |stdout| stdout.output_mode = OutputMode::Text);
        self.set_template(with_placeholder_appended(&template, key), window, cx);
    }

    fn select_output_mode(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(output_mode) = OUTPUT_MODES.get(index).copied() {
            self.edit_stdout_settings(cx, |stdout| stdout.output_mode = output_mode);
        }
    }

    fn edit_stdout_settings(
        &mut self,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut crate::gui::settings::StdoutSettings),
    ) {
        self.state.update(cx, |state, cx| {
            edit(&mut state.settings.stdout);
            cx.notify();
        });
        cx.emit(StdoutSettingsChanged);
    }

    fn header(&self, output_mode: OutputMode, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let page = cx.entity().downgrade();
        h_flex()
            .items_start()
            .justify_between()
            .gap(px(16.))
            .child(
                v_flex()
                    .gap(px(4.))
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child("Stdout"),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.muted_foreground)
                            .child(PAGE_DESCRIPTION),
                    ),
            )
            .child(
                TabBar::new("output-mode")
                    .segmented()
                    .small()
                    .selected_index(output_mode_index(output_mode))
                    .on_click(move |index, _, cx| {
                        let _ = page.update(cx, |page, cx| page.select_output_mode(*index, cx));
                    })
                    .children(OUTPUT_MODE_LABELS.map(|label| Tab::new().label(label))),
            )
    }

    fn template_card(&self, output_mode: OutputMode, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let json_mode = output_mode != OutputMode::Text;
        card(cx)
            .child(
                h_flex()
                    .justify_between()
                    .child(card_title("Template", &theme))
                    .child(
                        Button::new("reset-template")
                            .small()
                            .ghost()
                            .label("Reset to default")
                            .on_click(cx.listener(|page, _, window, cx| {
                                page.set_template(DEFAULT_TEXT_TEMPLATE.to_string(), window, cx)
                            })),
                    ),
            )
            .child(
                Input::new(&self.template_input)
                    .large()
                    .font_family(theme.mono_font_family.clone())
                    .disabled(json_mode),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted_foreground)
                    .child(if json_mode {
                        TEMPLATE_IGNORED
                    } else {
                        TEMPLATE_HELP
                    }),
            )
    }

    fn preview_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let colors = AppColors::global(cx);
        let state = self.state.read(cx);
        let stdout = &state.settings.stdout;
        let cli_line = cli_command(stdout.output_mode, &stdout.text_template);

        let (meta, body, alert): (Option<String>, AnyElement, Option<String>) =
            match stdout.output_mode {
                OutputMode::Text => match state.active_slot() {
                    Some(slot) => {
                        let segments = template_segments(&stdout.text_template, slot);
                        let counts = placeholder_counts(&segments);
                        (
                            Some(format!(
                                "{} placeholders · {} unknown",
                                counts.total, counts.unknown
                            )),
                            highlighted_preview(&segments, &theme, colors),
                            unknown_placeholder_alert(&segments),
                        )
                    }
                    None => (None, muted_mono(NO_ACTIVE_CHARACTER, &theme), None),
                },
                json_mode => {
                    let style = if json_mode == OutputMode::PrettyJson {
                        JsonStyle::Pretty
                    } else {
                        JsonStyle::Compact
                    };
                    let body = match &state.save {
                        Some(processed) => div()
                            .id("json-preview")
                            .max_h(px(JSON_PREVIEW_MAX_HEIGHT))
                            .overflow_y_scrollbar()
                            .child(
                                div()
                                    .font_family(theme.mono_font_family.clone())
                                    .text_size(px(12.))
                                    .text_color(theme.foreground)
                                    .child(save_changed_json(
                                        &processed.save,
                                        processed.active_slot,
                                        style,
                                    )),
                            )
                            .into_any_element(),
                        None => muted_mono(NO_ACTIVE_CHARACTER, &theme),
                    };
                    (None, body, None)
                }
            };

        card(cx)
            .child(
                h_flex()
                    .justify_between()
                    .child(card_title("Preview", &theme))
                    .children(meta.map(|meta| {
                        div()
                            .text_size(px(12.))
                            .text_color(theme.muted_foreground)
                            .child(meta)
                    })),
            )
            .child(body)
            .children(alert.map(|message| Alert::error("unknown-placeholder", message).small()))
            .child(div().h(px(1.)).bg(theme.border))
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.muted_foreground)
                            .child("CLI"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(theme.mono_font_family.clone())
                            .text_size(px(12.))
                            .text_color(theme.foreground)
                            .child(cli_line.clone()),
                    )
                    .child(
                        Button::new("copy-cli")
                            .small()
                            .ghost()
                            .icon(IconName::Copy)
                            .tooltip("Copy command")
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(cli_line.clone()))
                            }),
                    ),
            )
    }

    fn placeholders_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let filter = self.filter_input.read(cx).value().to_string();
        let active_slot = self.state.read(cx).active_slot().cloned();
        let subtitle = if active_slot.is_some() {
            format!(
                "{} keys · values from the active slot",
                placeholder_key_count()
            )
        } else {
            format!("{} keys · {NO_ACTIVE_CHARACTER}", placeholder_key_count())
        };

        let mut groups = v_flex().gap(px(12.));
        for (group_name, keys) in filtered_groups(&filter) {
            let mut chips = h_flex().flex_wrap().gap(px(6.));
            for key in keys {
                let value = active_slot
                    .as_ref()
                    .and_then(|slot| resolved_value(slot, key))
                    .unwrap_or_else(|| NO_VALUE.to_string());
                let page = cx.entity().downgrade();
                chips = chips.child(placeholder_chip(
                    key,
                    value,
                    move |_, window, cx| {
                        let _ =
                            page.update(cx, |page, cx| page.append_placeholder(key, window, cx));
                    },
                    cx,
                ));
            }
            groups = groups.child(
                v_flex()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.muted_foreground)
                            .child(group_name.to_uppercase()),
                    )
                    .child(chips),
            );
        }

        card(cx)
            .child(
                v_flex()
                    .gap(px(2.))
                    .child(card_title("Placeholders", &theme))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.muted_foreground)
                            .child(subtitle),
                    ),
            )
            .child(Input::new(&self.filter_input).small().cleanable(true))
            .child(
                div()
                    .id("placeholder-list")
                    .max_h(px(PLACEHOLDER_LIST_MAX_HEIGHT))
                    .overflow_y_scrollbar()
                    .child(groups),
            )
    }
}

impl Render for StdoutPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let output_mode = self.state.read(cx).settings.stdout.output_mode;
        div()
            .id("stdout-page")
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .child(
                v_flex()
                    .p(px(24.))
                    .gap(px(20.))
                    .child(self.header(output_mode, cx))
                    .child(
                        h_flex()
                            .flex_wrap()
                            .items_start()
                            .gap(px(COLUMN_GAP))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w(px(MAIN_COLUMN_WIDTH.0))
                                    .max_w(px(MAIN_COLUMN_WIDTH.1))
                                    .gap(px(COLUMN_GAP))
                                    .child(self.template_card(output_mode, cx))
                                    .child(self.preview_card(cx)),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w(px(SIDE_COLUMN_WIDTH.0))
                                    .max_w(px(SIDE_COLUMN_WIDTH.1))
                                    .child(self.placeholders_card(cx)),
                            ),
                    ),
            )
    }
}

fn card(cx: &App) -> gpui_kit::gpui::Div {
    let colors = AppColors::global(cx);
    v_flex()
        .p(px(16.))
        .gap(px(12.))
        .rounded(colors.card_radius)
        .border_1()
        .border_color(colors.card_border)
        .bg(colors.card)
}

fn card_title(title: &'static str, theme: &gpui_kit::component::Theme) -> impl IntoElement {
    div()
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.foreground)
        .child(title)
}

fn muted_mono(text: &'static str, theme: &gpui_kit::component::Theme) -> AnyElement {
    div()
        .font_family(theme.mono_font_family.clone())
        .text_size(px(13.))
        .text_color(theme.ring)
        .child(text)
        .into_any_element()
}

fn highlighted_preview(
    segments: &[TemplateSegment],
    theme: &gpui_kit::component::Theme,
    colors: &AppColors,
) -> AnyElement {
    if segments.is_empty() {
        return muted_mono(EMPTY_LINE, theme);
    }
    let mut text = String::new();
    let mut highlights = Vec::new();
    for segment in segments {
        let start = text.len();
        let style = match segment {
            TemplateSegment::Literal(literal) => {
                text.push_str(literal);
                None
            }
            TemplateSegment::Resolved { value, .. } => {
                text.push_str(value);
                Some(HighlightStyle {
                    color: Some(colors.resolved_value),
                    background_color: Some(colors.resolved_value_fill),
                    ..Default::default()
                })
            }
            TemplateSegment::Unknown(unknown) => {
                text.push_str(unknown);
                Some(HighlightStyle {
                    color: Some(colors.destructive_text),
                    underline: Some(UnderlineStyle {
                        thickness: px(1.),
                        color: Some(colors.destructive_text),
                        wavy: true,
                    }),
                    ..Default::default()
                })
            }
        };
        if let Some(style) = style.filter(|_| text.len() > start) {
            highlights.push((start..text.len(), style));
        }
    }
    div()
        .font_family(theme.mono_font_family.clone())
        .text_size(px(13.))
        .text_color(theme.foreground)
        .child(StyledText::new(SharedString::from(text)).with_highlights(highlights))
        .into_any_element()
}
