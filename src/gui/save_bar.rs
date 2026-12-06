use std::path::PathBuf;

use gpui_kit::{
    assets::IconName,
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{Input, InputEvent, InputState},
        select::{Select, SelectEvent, SelectState},
        v_flex, ActiveTheme, IndexPath, Sizable as _,
    },
    gpui::{
        div, prelude::FluentBuilder as _, px, App, AppContext as _, Context, Entity, EventEmitter,
        FocusHandle, Focusable, FontWeight, InteractiveElement, IntoElement, ParentElement, Render,
        SharedString, Styled, Subscription, Window,
    },
};

use crate::{
    gui::{
        app_state::AppState,
        save_source::{profile_label, SaveSource},
        theme::AppColors,
        widgets::badge::{outline_badge, status_badge},
    },
    save_locator::masked_path,
};

const FIELD_HEIGHT: f32 = 28.;
const PATH_PLACEHOLDER: &str = "Paste the path to ER0000.sl2";
const NO_FILE_AT_PATH: &str = "No file at that path.";

pub enum SaveBarEvent {
    Browse,
    DetectAgain,
    ChooseFile(PathBuf),
    SelectProfile(usize),
}

impl EventEmitter<SaveBarEvent> for SaveBar {}

/// The bar at the top of every page (`docs/ui/save-path-bar.md`).
pub struct SaveBar {
    state: Entity<AppState>,
    path_input: Entity<InputState>,
    profile_select: Entity<SelectState<Vec<SharedString>>>,
    shown_profile_count: usize,
    path_error: Option<&'static str>,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl SaveBar {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let path_input = cx.new(|cx| InputState::new(window, cx).placeholder(PATH_PLACEHOLDER));
        let profile_select = cx.new(|cx| SelectState::new(Vec::new(), None, window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&path_input, window, Self::on_path_input_event),
            cx.subscribe_in(&profile_select, window, Self::on_profile_selected),
            cx.observe_in(&state, window, |save_bar, _, window, cx| {
                save_bar.sync_profile_options(window, cx);
                cx.notify();
            }),
        ];
        let mut save_bar = Self {
            state,
            path_input,
            profile_select,
            shown_profile_count: 0,
            path_error: None,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        save_bar.sync_profile_options(window, cx);
        save_bar
    }

    fn on_path_input_event(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::PressEnter { .. } => {
                let typed = input.read(cx).value();
                let path = PathBuf::from(typed.trim().trim_matches('"'));
                if path.is_file() {
                    self.path_error = None;
                    cx.emit(SaveBarEvent::ChooseFile(path));
                } else {
                    self.path_error = Some(NO_FILE_AT_PATH);
                }
                cx.notify();
            }
            InputEvent::Change => {
                if self.path_error.take().is_some() {
                    cx.notify();
                }
            }
            InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    fn on_profile_selected(
        &mut self,
        _: &Entity<SelectState<Vec<SharedString>>>,
        event: &SelectEvent<Vec<SharedString>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SelectEvent::Confirm(Some(label)) = event else {
            return;
        };
        let selected = (0..self.shown_profile_count).find(|index| profile_label(*index) == **label);
        if let Some(index) = selected {
            cx.emit(SaveBarEvent::SelectProfile(index));
        }
    }

    fn sync_profile_options(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (profile_count, selected) = match &self.state.read(cx).save_source {
            SaveSource::SeveralProfiles { profiles, selected } => (profiles.len(), *selected),
            _ => (0, 0),
        };
        if profile_count != self.shown_profile_count {
            let labels: Vec<SharedString> = (0..profile_count)
                .map(|index| profile_label(index).into())
                .collect();
            self.profile_select.update(cx, |select, cx| {
                select.set_items(labels, window, cx);
            });
            self.shown_profile_count = profile_count;
        }
        if profile_count > 0 {
            self.profile_select.update(cx, |select, cx| {
                select.set_selected_index(Some(IndexPath::new(selected)), window, cx);
            });
        }
    }

    fn browse_button(&self, primary: bool, cx: &mut Context<Self>) -> Button {
        let button = Button::new("browse-save")
            .small()
            .icon(IconName::FolderOpen)
            .label("Browse…")
            .tooltip("Choose a save file (Ctrl+O)")
            .on_click(cx.listener(|_, _, _, cx| cx.emit(SaveBarEvent::Browse)));
        if primary {
            button.primary()
        } else {
            button.outline()
        }
    }

    fn path_field(&self, save_source: &SaveSource, cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = AppColors::global(cx);
        let path_text = save_source
            .watched_path()
            .map(masked_path)
            .unwrap_or_default();
        let state_badge = match save_source {
            SaveSource::Detected { .. } => {
                status_badge("Auto-detected", colors.success, colors.success_fill, true)
                    .into_any_element()
            }
            SaveSource::SeveralProfiles { profiles, .. } => status_badge(
                format!("{} profiles", profiles.len()),
                colors.warning,
                colors.warning_fill,
                true,
            )
            .into_any_element(),
            SaveSource::Manual { .. } => {
                outline_badge("Manual", theme.foreground, theme.input).into_any_element()
            }
            SaveSource::Unreadable { .. } => status_badge(
                "Not a save",
                colors.destructive_text,
                colors.destructive_fill,
                false,
            )
            .into_any_element(),
            SaveSource::NotFound { .. } => div().into_any_element(),
        };
        h_flex()
            .flex_1()
            .min_w_0()
            .h(px(FIELD_HEIGHT))
            .px(px(8.))
            .gap(px(8.))
            .rounded(colors.control_radius)
            .border_1()
            .border_color(theme.input)
            .bg(colors.input_fill)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(theme.mono_font_family.clone())
                    .text_size(px(12.))
                    .text_color(theme.foreground)
                    .child(path_text),
            )
            .child(state_badge)
    }
}

impl Focusable for SaveBar {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for SaveBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let save_source = self.state.read(cx).save_source.clone();
        let theme = cx.theme().clone();
        let colors_destructive = AppColors::global(cx).destructive_text;
        let not_found = matches!(save_source, SaveSource::NotFound { .. });

        let field = if not_found {
            div()
                .flex_1()
                .min_w_0()
                .child(
                    Input::new(&self.path_input)
                        .small()
                        .font_family(theme.mono_font_family.clone())
                        .border_color(theme.danger),
                )
                .into_any_element()
        } else {
            self.path_field(&save_source, cx).into_any_element()
        };

        let message = match (&save_source, self.path_error) {
            (_, Some(path_error)) => Some(path_error.to_string()),
            (SaveSource::NotFound { message }, None) => Some(message.clone()),
            (SaveSource::Unreadable { message, .. }, None) => Some(message.clone()),
            _ => None,
        };

        v_flex()
            .track_focus(&self.focus_handle)
            .px(px(24.))
            .pb(px(12.))
            .gap(px(6.))
            .border_b_1()
            .border_color(theme.border)
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.muted_foreground)
                            .child("SAVE FILE"),
                    )
                    .child(field)
                    .when(self.shown_profile_count > 0, |row| {
                        row.child(
                            div()
                                .w(px(200.))
                                .flex_shrink_0()
                                .child(Select::new(&self.profile_select).small()),
                        )
                    })
                    .child(self.browse_button(not_found, cx))
                    .when(matches!(save_source, SaveSource::Manual { .. }), |row| {
                        row.child(
                            Button::new("use-auto-detect")
                                .small()
                                .link()
                                .label("Use auto-detect")
                                .on_click(
                                    cx.listener(|_, _, _, cx| cx.emit(SaveBarEvent::DetectAgain)),
                                ),
                        )
                    })
                    .child(
                        Button::new("detect-save")
                            .small()
                            .ghost()
                            .icon(IconName::RefreshCw)
                            .tooltip("Detect again (Ctrl+R)")
                            .on_click(
                                cx.listener(|_, _, _, cx| cx.emit(SaveBarEvent::DetectAgain)),
                            ),
                    ),
            )
            .children(message.map(|message| {
                div()
                    .text_size(px(12.))
                    .text_color(if not_found {
                        theme.muted_foreground
                    } else {
                        colors_destructive
                    })
                    .child(message)
            }))
    }
}
