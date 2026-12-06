use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        checkbox::Checkbox,
        h_flex,
        searchable_list::SearchableVec,
        select::{Select, SelectEvent, SelectState},
        v_flex, ActiveTheme, IndexPath, Sizable as _,
    },
    gpui::{
        div, px, AppContext as _, Context, Entity, EventEmitter, IntoElement, ParentElement,
        Render, SharedString, Styled, Subscription, Window,
    },
};

use crate::gui::{
    app_state::AppState,
    fonts::{
        font_choices, installed_font_families, resolve_font_family, BUNDLED_MONO_FONT,
        BUNDLED_UI_FONT,
    },
    settings::FontSettings,
    widgets::{
        card::{card, card_title, page_header},
        page::centered_page,
    },
};

const PAGE_DESCRIPTION: &str = "Stored in %APPDATA%\\eldenring-rpc\\settings.json.";
const UI_FONT_HELP: &str = "Used for all interface text.";
const MONO_FONT_HELP: &str =
    "Used for paths, templates, and JSON. A monospaced font keeps columns aligned.";
const CLOSE_TO_TRAY_LABEL: &str = "Close to system tray";
const CLOSE_TO_TRAY_HELP: &str = "The close button keeps EldenRing RPC running in the notification area, so Discord stays updated. Quit from the tray icon's menu.";
const FONT_SELECT_WIDTH: f32 = 260.;
const SETTINGS_COLUMN_MAX_WIDTH: f32 = 720.;

type FontSelect = SelectState<SearchableVec<SharedString>>;

/// Emitted after a font choice changes; the workspace applies and saves it.
pub struct FontSettingsChanged;

impl EventEmitter<FontSettingsChanged> for SettingsPage {}

/// Emitted after a window behavior choice changes; the workspace saves it.
pub struct WindowSettingsChanged;

impl EventEmitter<WindowSettingsChanged> for SettingsPage {}

#[derive(Clone, Copy)]
enum FontRole {
    Interface,
    Monospace,
}

impl FontRole {
    fn bundled_family(self) -> &'static str {
        match self {
            Self::Interface => BUNDLED_UI_FONT,
            Self::Monospace => BUNDLED_MONO_FONT,
        }
    }

    fn chosen_family(self, fonts: &mut FontSettings) -> &mut String {
        match self {
            Self::Interface => &mut fonts.ui_font_family,
            Self::Monospace => &mut fonts.mono_font_family,
        }
    }
}

pub struct SettingsPage {
    state: Entity<AppState>,
    ui_font_select: Entity<FontSelect>,
    mono_font_select: Entity<FontSelect>,
    _subscriptions: Vec<Subscription>,
}

impl SettingsPage {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let installed = installed_font_families(cx);
        let mut fonts = state.read(cx).settings.fonts.clone();
        let ui_font_select = font_select(FontRole::Interface, &mut fonts, &installed, window, cx);
        let mono_font_select = font_select(FontRole::Monospace, &mut fonts, &installed, window, cx);
        let subscriptions = vec![
            cx.subscribe(&ui_font_select, |page, _, event, cx| {
                page.on_font_selected(FontRole::Interface, event, cx)
            }),
            cx.subscribe(&mono_font_select, |page, _, event, cx| {
                page.on_font_selected(FontRole::Monospace, event, cx)
            }),
        ];
        Self {
            state,
            ui_font_select,
            mono_font_select,
            _subscriptions: subscriptions,
        }
    }

    fn on_font_selected(
        &mut self,
        role: FontRole,
        event: &SelectEvent<SearchableVec<SharedString>>,
        cx: &mut Context<Self>,
    ) {
        let SelectEvent::Confirm(Some(family)) = event else {
            return;
        };
        let family = family.to_string();
        self.state.update(cx, |state, _| {
            *role.chosen_family(&mut state.settings.fonts) = family;
        });
        cx.emit(FontSettingsChanged);
    }

    fn reset_fonts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, _| {
            state.settings.fonts = FontSettings::default()
        });
        // The bundled family is always the first choice.
        for select in [&self.ui_font_select, &self.mono_font_select] {
            select.update(cx, |select, cx| {
                select.set_selected_index(Some(IndexPath::new(0)), window, cx)
            });
        }
        cx.emit(FontSettingsChanged);
    }

    fn window_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let close_to_tray = self.state.read(cx).settings.window.close_to_tray;
        let page = cx.entity().downgrade();
        card(cx).child(card_title("Window", cx)).child(
            v_flex()
                .gap(px(4.))
                .child(
                    Checkbox::new("close-to-tray")
                        .label(CLOSE_TO_TRAY_LABEL)
                        .checked(close_to_tray)
                        .on_click(move |checked, _, cx| {
                            let checked = *checked;
                            let _ = page.update(cx, |page, cx| {
                                page.state.update(cx, |state, _| {
                                    state.settings.window.close_to_tray = checked
                                });
                                cx.emit(WindowSettingsChanged);
                                cx.notify();
                            });
                        }),
                )
                .child(
                    div()
                        .pl(px(24.))
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .child(CLOSE_TO_TRAY_HELP),
                ),
        )
    }

    fn font_row(
        &self,
        label: &'static str,
        help: &'static str,
        select: &Entity<FontSelect>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        h_flex()
            .gap(px(16.))
            .justify_between()
            .child(
                v_flex()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(theme.foreground)
                            .child(label),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.muted_foreground)
                            .child(help),
                    ),
            )
            .child(
                div()
                    .w(px(FONT_SELECT_WIDTH))
                    .flex_shrink_0()
                    .child(Select::new(select).small()),
            )
    }
}

impl Render for SettingsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui_font_select = self.ui_font_select.clone();
        let mono_font_select = self.mono_font_select.clone();
        centered_page(
            "settings-page",
            SETTINGS_COLUMN_MAX_WIDTH,
            v_flex()
                .gap(px(20.))
                .child(page_header("Settings", PAGE_DESCRIPTION, cx))
                .child(self.window_card(cx))
                .child(
                    card(cx)
                        .child(
                            h_flex()
                                .justify_between()
                                .child(card_title("Fonts", cx))
                                .child(
                                    Button::new("reset-fonts")
                                        .small()
                                        .ghost()
                                        .label("Reset to bundled fonts")
                                        .on_click(cx.listener(|page, _, window, cx| {
                                            page.reset_fonts(window, cx)
                                        })),
                                ),
                        )
                        .child(self.font_row("Interface", UI_FONT_HELP, &ui_font_select, cx))
                        .child(div().h(px(1.)).bg(cx.theme().border))
                        .child(self.font_row("Monospace", MONO_FONT_HELP, &mono_font_select, cx)),
                ),
        )
    }
}

fn font_select(
    role: FontRole,
    fonts: &mut FontSettings,
    installed: &[String],
    window: &mut Window,
    cx: &mut Context<SettingsPage>,
) -> Entity<FontSelect> {
    let bundled = role.bundled_family();
    let choices = font_choices(bundled, installed);
    let current = resolve_font_family(role.chosen_family(fonts), bundled, installed);
    let selected = choices.iter().position(|family| *family == current);
    let items: Vec<SharedString> = choices.into_iter().map(SharedString::from).collect();
    cx.new(|cx| {
        SelectState::new(
            SearchableVec::new(items),
            selected.map(IndexPath::new),
            window,
            cx,
        )
        .searchable(true)
    })
}
