use gpui_kit::{
    assets::IconName,
    component::{h_flex, v_flex, ActiveTheme, Icon},
    gpui::{
        div, prelude::FluentBuilder as _, px, App, ClickEvent, FontWeight, Hsla,
        InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window,
    },
};

use crate::{
    gui::{
        app_state::{AppState, Page},
        discord_status::DiscordStatus,
        theme::AppColors,
        widgets::badge::status_badge,
    },
    output::text::resolved_value,
};

const SIDEBAR_WIDTH: f32 = 220.;
const APP_MARK_SIZE: f32 = 32.;
const MENU_BUTTON_HEIGHT: f32 = 32.;
const AVATAR_SIZE: f32 = 32.;
const NO_CHARACTER: &str = "No active character";

pub fn sidebar(
    state: &AppState,
    on_open_stdout: impl Fn(&ClickEvent, &mut Window, &mut App) + Clone + 'static,
    on_open_discord: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_open_settings: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let page = state.page;
    v_flex()
        .w(px(SIDEBAR_WIDTH))
        .h_full()
        .flex_shrink_0()
        .p(px(8.))
        .gap(px(8.))
        .bg(theme.sidebar)
        .border_r_1()
        .border_color(theme.sidebar_border)
        .child(header(cx))
        .child(
            v_flex()
                .gap(px(2.))
                .child(
                    div()
                        .px(px(8.))
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .text_size(px(11.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.muted_foreground)
                        .child("Outputs"),
                )
                .child(menu_button(
                    "menu-stdout",
                    IconName::SquareTerminal,
                    "Stdout",
                    page == Page::Stdout,
                    None,
                    Some(on_open_stdout.clone()),
                    cx,
                ))
                .child(menu_button(
                    "menu-discord",
                    IconName::Radio,
                    "Discord",
                    page == Page::Discord,
                    Some(discord_badge(&state.discord, cx)),
                    Some(on_open_discord),
                    cx,
                )),
        )
        .child(div().flex_1())
        .child(menu_button(
            "menu-settings",
            IconName::Settings,
            "Settings",
            page == Page::Settings,
            None,
            Some(on_open_settings),
            cx,
        ))
        .child(character_card(state, on_open_stdout, cx))
}

pub fn discord_badge(discord: &DiscordStatus, cx: &App) -> (&'static str, Hsla, Hsla) {
    let colors = AppColors::global(cx);
    let label = discord.label();
    match discord {
        DiscordStatus::Running { .. } | DiscordStatus::Connected { .. } => {
            (label, colors.success, colors.success_fill)
        }
        DiscordStatus::Connecting { .. } => (label, colors.warning, colors.warning_fill),
        DiscordStatus::Error { .. } => (label, colors.destructive_text, colors.destructive_fill),
        DiscordStatus::Offline => (label, cx.theme().muted_foreground, cx.theme().muted),
    }
}

fn header(cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    h_flex()
        .gap(px(8.))
        .p(px(4.))
        .child(
            div()
                .size(px(APP_MARK_SIZE))
                .flex_shrink_0()
                .rounded(px(8.))
                .bg(theme.primary)
                .text_color(theme.primary_foreground)
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::new(IconName::Swords).size(px(16.))),
        )
        .child(
            v_flex()
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child("EldenRing RPC"),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted_foreground)
                        .child(concat!("v", env!("CARGO_PKG_VERSION"))),
                ),
        )
}

fn menu_button(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    active: bool,
    status: Option<(&'static str, Hsla, Hsla)>,
    on_click: Option<impl Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let colors = AppColors::global(cx);
    let hover_fill = theme.sidebar_accent;
    let active_fill = theme.sidebar_accent;
    let mut button = h_flex()
        .id(id)
        .h(px(MENU_BUTTON_HEIGHT))
        .px(px(8.))
        .gap(px(8.))
        .rounded(px(8.))
        .text_size(px(12.))
        .text_color(if active {
            theme.foreground
        } else {
            colors.sidebar_item_foreground
        })
        .when(active, |button| {
            button.bg(active_fill).font_weight(FontWeight::MEDIUM)
        })
        .hover(move |style| style.bg(hover_fill))
        .child(Icon::new(icon).size(px(16.)))
        .child(div().flex_1().child(label));
    if let Some((label, text_color, fill)) = status {
        button = button.child(status_badge(label, text_color, fill, false));
    }
    if let Some(on_click) = on_click {
        button = button.cursor_pointer().on_click(on_click);
    }
    button
}

fn character_card(
    state: &AppState,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let colors = AppColors::global(cx);
    let slot = state.active_slot();
    let name = slot
        .and_then(|slot| resolved_value(slot, "name"))
        .unwrap_or_else(|| NO_CHARACTER.to_string());
    let initial = slot
        .and_then(|slot| slot.stats.name.chars().next())
        .map(|first| first.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());
    let details = slot.map(|slot| {
        let value = |key| resolved_value(slot, key).unwrap_or_default();
        format!(
            "Slot {} · Lv {} · {}",
            value("slot"),
            value("level"),
            value("playtime")
        )
    });
    let hover_fill = theme.sidebar_accent;
    let mut text = v_flex().flex_1().min_w_0().child(
        h_flex()
            .gap(px(6.))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.foreground)
                    .truncate()
                    .child(name),
            )
            .children(
                state
                    .stale
                    .then(|| status_badge("Stale", colors.warning, colors.warning_fill, false)),
            ),
    );
    if let Some(details) = details {
        text = text.child(
            div()
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .truncate()
                .child(details),
        );
    }
    h_flex()
        .id("active-character")
        .gap(px(8.))
        .p(px(8.))
        .rounded(px(8.))
        .cursor_pointer()
        .hover(move |style| style.bg(hover_fill))
        .on_click(on_click)
        .child(
            div()
                .size(px(AVATAR_SIZE))
                .flex_shrink_0()
                .rounded(px(8.))
                .bg(theme.muted)
                .text_color(theme.foreground)
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .flex()
                .items_center()
                .justify_center()
                .child(initial),
        )
        .child(text)
}
