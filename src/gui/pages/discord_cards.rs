//! Render helpers of the Discord page that need no page state: the Account
//! card and the action footer.

use std::time::SystemTime;

use gpui_kit::{
    assets::IconName,
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        spinner::Spinner,
        v_flex, ActiveTheme, Disableable as _, Icon, Sizable as _,
    },
    gpui::{
        div, prelude::FluentBuilder as _, px, AnyElement, App, FontWeight, IntoElement,
        ParentElement, Styled,
    },
};

use crate::gui::{
    discord_status::DiscordStatus,
    pages::{
        discord::DiscordPageRequest,
        discord_model::{account_card_text, footer_text, initial_letter, ActionAvailability},
    },
    sidebar::discord_badge,
    status_bar::local_clock_time,
    theme::AppColors,
    widgets::{
        badge::status_badge,
        card::{card, card_title},
    },
};

const AVATAR_SIZE: f32 = 40.;
const ERROR_BORDER_OPACITY: f32 = 0.4;

pub fn account_card(
    status: &DiscordStatus,
    waiting_for_game: bool,
    connection_wanted: bool,
    cx: &App,
) -> impl IntoElement {
    let colors = AppColors::global(cx);
    let theme = cx.theme();
    let (chip, body) = account_card_text(status, waiting_for_game, connection_wanted);
    let (_, chip_text, chip_fill) = discord_badge(status, cx);
    let identity: Option<AnyElement> = match status {
        DiscordStatus::Connected { user, .. } => Some(
            h_flex()
                .gap(px(12.))
                .child(
                    avatar_circle(cx)
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(initial_letter(user).to_string()),
                )
                .child(
                    v_flex()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.foreground)
                                .child(user.display_name().to_string()),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(12.))
                                .text_color(theme.muted_foreground)
                                .child(format!("@{}", user.username)),
                        ),
                )
                .into_any_element(),
        ),
        DiscordStatus::Connecting { .. } => Some(
            avatar_circle(cx)
                .child(Spinner::new().color(theme.muted_foreground))
                .into_any_element(),
        ),
        DiscordStatus::Offline | DiscordStatus::Running { .. } | DiscordStatus::Error { .. } => {
            None
        }
    };
    let is_error = matches!(status, DiscordStatus::Error { .. });
    card(cx)
        .when(is_error, |card| {
            card.border_color(colors.destructive_text.opacity(ERROR_BORDER_OPACITY))
        })
        .child(
            h_flex()
                .justify_between()
                .child(card_title("Account", cx))
                .child(status_badge(chip, chip_text, chip_fill, true)),
        )
        .children(identity)
        .child(
            div()
                .text_size(px(12.))
                .text_color(if is_error {
                    colors.destructive_text
                } else {
                    theme.muted_foreground
                })
                .child(body),
        )
}

fn avatar_circle(cx: &App) -> gpui_kit::gpui::Div {
    div()
        .size(px(AVATAR_SIZE))
        .flex_shrink_0()
        .rounded_full()
        .bg(cx.theme().muted)
        .flex()
        .items_center()
        .justify_center()
}

pub fn footer_bar(
    availability: ActionAvailability,
    updated_at: Option<SystemTime>,
    queued_until: Option<SystemTime>,
    on_request: impl Fn(DiscordPageRequest, &mut App) + Clone + 'static,
    cx: &App,
) -> impl IntoElement {
    let status_line = footer_text(
        updated_at,
        queued_until,
        SystemTime::now(),
        local_clock_time,
    );
    let on_connect = on_request.clone();
    let on_disconnect = on_request.clone();
    h_flex()
        .gap(px(8.))
        .child(
            Button::new("discord-connect")
                .small()
                .outline()
                .label("Connect")
                .disabled(!availability.connect)
                .on_click(move |_, _, cx| on_connect(DiscordPageRequest::Connect, cx)),
        )
        .child(
            Button::new("discord-disconnect")
                .small()
                .outline()
                .label("Disconnect")
                .disabled(!availability.disconnect)
                .on_click(move |_, _, cx| on_disconnect(DiscordPageRequest::Disconnect, cx)),
        )
        .child(div().flex_1())
        .child(
            div()
                .text_size(px(12.))
                .text_color(cx.theme().muted_foreground)
                .child(status_line),
        )
        .child(
            Button::new("discord-update-presence")
                .small()
                .primary()
                .icon(Icon::new(IconName::Send))
                .label("Update presence")
                .tooltip("Ctrl+Enter")
                .disabled(!availability.update)
                .on_click(move |_, _, cx| on_request(DiscordPageRequest::UpdatePresence, cx)),
        )
}
