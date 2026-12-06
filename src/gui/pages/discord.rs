use std::time::{Duration, SystemTime};

use gpui_kit::{
    assets::IconName,
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{Input, InputEvent, InputState, NumberInput},
        radio::RadioGroup,
        select::{Select, SelectEvent, SelectState},
        switch::Switch,
        v_flex, ActiveTheme, Icon, IndexPath, Sizable as _,
    },
    gpui::{
        div, prelude::FluentBuilder as _, px, AnyElement, AppContext as _, Context, Div, Entity,
        EventEmitter, IntoElement, ParentElement, Render, SharedString, Styled, Subscription, Task,
        Window,
    },
};

use crate::{
    discord::settings::DiscordSettings,
    gui::{
        app_state::AppState,
        pages::{
            discord_cards::{account_card, footer_bar},
            discord_model::{
                format_local_datetime, is_valid_application_id, lengths_line, parse_local_datetime,
                preview_lines, timestamp_options, ActionAvailability, ACTIVITY_TYPES,
                STATUS_DISPLAYS,
            },
            discord_preview::{button_card, card_pair, image_card, preview_card, ImageInputs},
        },
        presence_clock::unix_ms,
        theme::AppColors,
        widgets::{
            card::{card, card_title, page_header},
            page::centered_page,
        },
    },
};

const MAIN_COLUMN_WIDTH: (f32, f32) = (420., 520.);
const SIDE_COLUMN_WIDTH: (f32, f32) = (320., 340.);
const COLUMN_GAP: f32 = 16.;
const PAGE_MAX_WIDTH: f32 = MAIN_COLUMN_WIDTH.1 + COLUMN_GAP + SIDE_COLUMN_WIDTH.1;
const FIELD_LABEL_WIDTH: f32 = 56.;
const URL_INPUT_WIDTH: f32 = 150.;
const SELECT_WIDTH: f32 = 116.;
const PARTY_INPUT_WIDTH: f32 = 96.;
const PAGE_DESCRIPTION: &str = "Rich Presence fed by the save. Text fields accept the Stdout placeholders and are re-resolved on each save change.";
const APPLICATION_HELP: &str = "Use your own app from the Discord Developer Portal. Image keys come from its Rich Presence assets.";
const APPLICATION_ID_HINT: &str = "An Application ID is 17 to 20 digits.";
const PARTY_HELP: &str = "0 of 0 hides the party";
const CUSTOM_START_HINT: &str =
    "Custom needs a Start like 2026-12-05 21:00; without it no timestamp is sent.";
const DATETIME_PLACEHOLDER: &str = "2026-12-05 21:00";
const URL_PLACEHOLDER: &str = "URL (optional)";
const BUTTON_URL_PLACEHOLDER: &str = "https://";
const IMAGE_KEY_PLACEHOLDER: &str = "Asset key or https:// URL";
const HOVER_TEXT_PLACEHOLDER: &str = "Hover text, accepts {placeholders}";
const BUTTON_TEXT_PLACEHOLDER: &str = "Label, empty hides the button";
const LARGE_IMAGE_FIELDS: [TextField; 3] = [
    TextField::LargeImageKey,
    TextField::LargeImageText,
    TextField::LargeImageUrl,
];
const SMALL_IMAGE_FIELDS: [TextField; 3] = [
    TextField::SmallImageKey,
    TextField::SmallImageText,
    TextField::SmallImageUrl,
];
const COUNTER_REFRESH: Duration = Duration::from_secs(1);
const UPDATE_ON_SAVE_CHANGE: &str = "Update on save change";
const CONNECT_WHILE_GAME_RUNS: &str = "Connect while Elden Ring runs";

type LabelSelect = SelectState<Vec<SharedString>>;

/// Emitted after every edit to the Discord settings; the workspace rebuilds
/// the preview and saves them.
pub struct DiscordSettingsChanged;

/// A footer button press, handled by the workspace that owns the client.
pub enum DiscordPageRequest {
    Connect,
    Disconnect,
    UpdatePresence,
    OpenPlaceholderList,
}

impl EventEmitter<DiscordSettingsChanged> for DiscordPage {}
impl EventEmitter<DiscordPageRequest> for DiscordPage {}

#[derive(Clone, Copy)]
enum TextField {
    ApplicationId,
    Details,
    DetailsUrl,
    State,
    StateUrl,
    PartySize,
    PartyMax,
    CustomStart,
    CustomEnd,
    LargeImageKey,
    LargeImageText,
    LargeImageUrl,
    SmallImageKey,
    SmallImageText,
    SmallImageUrl,
    Button1Text,
    Button1Url,
    Button2Text,
    Button2Url,
}

impl TextField {
    const ALL: [TextField; 19] = [
        TextField::ApplicationId,
        TextField::Details,
        TextField::DetailsUrl,
        TextField::State,
        TextField::StateUrl,
        TextField::PartySize,
        TextField::PartyMax,
        TextField::CustomStart,
        TextField::CustomEnd,
        TextField::LargeImageKey,
        TextField::LargeImageText,
        TextField::LargeImageUrl,
        TextField::SmallImageKey,
        TextField::SmallImageText,
        TextField::SmallImageUrl,
        TextField::Button1Text,
        TextField::Button1Url,
        TextField::Button2Text,
        TextField::Button2Url,
    ];

    fn initial_text(self, settings: &DiscordSettings) -> String {
        match self {
            TextField::ApplicationId => settings.application_id.clone(),
            TextField::Details => settings.details.clone(),
            TextField::DetailsUrl => settings.details_url.clone(),
            TextField::State => settings.state.clone(),
            TextField::StateUrl => settings.state_url.clone(),
            TextField::PartySize => settings.party_size.to_string(),
            TextField::PartyMax => settings.party_max.to_string(),
            TextField::CustomStart => settings
                .custom_start_ms
                .map(format_local_datetime)
                .unwrap_or_default(),
            TextField::CustomEnd => settings
                .custom_end_ms
                .map(format_local_datetime)
                .unwrap_or_default(),
            TextField::LargeImageKey => settings.large_image.key.clone(),
            TextField::LargeImageText => settings.large_image.text.clone(),
            TextField::LargeImageUrl => settings.large_image.url.clone(),
            TextField::SmallImageKey => settings.small_image.key.clone(),
            TextField::SmallImageText => settings.small_image.text.clone(),
            TextField::SmallImageUrl => settings.small_image.url.clone(),
            TextField::Button1Text => settings.buttons[0].text.clone(),
            TextField::Button1Url => settings.buttons[0].url.clone(),
            TextField::Button2Text => settings.buttons[1].text.clone(),
            TextField::Button2Url => settings.buttons[1].url.clone(),
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            TextField::DetailsUrl
            | TextField::StateUrl
            | TextField::LargeImageUrl
            | TextField::SmallImageUrl => URL_PLACEHOLDER,
            TextField::Button1Url | TextField::Button2Url => BUTTON_URL_PLACEHOLDER,
            TextField::CustomStart | TextField::CustomEnd => DATETIME_PLACEHOLDER,
            TextField::LargeImageKey | TextField::SmallImageKey => IMAGE_KEY_PLACEHOLDER,
            TextField::LargeImageText | TextField::SmallImageText => HOVER_TEXT_PLACEHOLDER,
            TextField::Button1Text | TextField::Button2Text => BUTTON_TEXT_PLACEHOLDER,
            _ => "",
        }
    }

    fn is_number(self) -> bool {
        matches!(self, TextField::PartySize | TextField::PartyMax)
    }

    /// An unparsable party count or date stores as unset, the same as empty.
    fn store(self, text: String, settings: &mut DiscordSettings) {
        match self {
            TextField::ApplicationId => settings.application_id = text.trim().to_string(),
            TextField::Details => settings.details = text,
            TextField::DetailsUrl => settings.details_url = text,
            TextField::State => settings.state = text,
            TextField::StateUrl => settings.state_url = text,
            TextField::PartySize => settings.party_size = text.trim().parse().unwrap_or(0),
            TextField::PartyMax => settings.party_max = text.trim().parse().unwrap_or(0),
            TextField::CustomStart => settings.custom_start_ms = parse_local_datetime(&text),
            TextField::CustomEnd => settings.custom_end_ms = parse_local_datetime(&text),
            TextField::LargeImageKey => settings.large_image.key = text.trim().to_string(),
            TextField::LargeImageText => settings.large_image.text = text,
            TextField::LargeImageUrl => settings.large_image.url = text,
            TextField::SmallImageKey => settings.small_image.key = text.trim().to_string(),
            TextField::SmallImageText => settings.small_image.text = text,
            TextField::SmallImageUrl => settings.small_image.url = text,
            TextField::Button1Text => settings.buttons[0].text = text,
            TextField::Button1Url => settings.buttons[0].url = text,
            TextField::Button2Text => settings.buttons[1].text = text,
            TextField::Button2Url => settings.buttons[1].url = text,
        }
    }
}

pub struct DiscordPage {
    state: Entity<AppState>,
    inputs: [Entity<InputState>; TextField::ALL.len()],
    activity_type_select: Entity<LabelSelect>,
    status_display_select: Entity<LabelSelect>,
    /// Re-renders the Preview counter and the queued countdown; set only while
    /// this page is shown in a visible window.
    counter_ticker: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl DiscordPage {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = state.read(cx).settings.discord.clone();
        let inputs = TextField::ALL.map(|field| text_input(field, &settings, window, cx));
        let activity_type_select = label_select(
            ACTIVITY_TYPES.map(|(_, label)| label),
            ACTIVITY_TYPES
                .iter()
                .position(|(kind, _)| *kind == settings.activity_type),
            window,
            cx,
        );
        let status_display_select = label_select(
            STATUS_DISPLAYS.map(|(_, label)| label),
            STATUS_DISPLAYS
                .iter()
                .position(|(shown, _)| *shown == settings.status_display),
            window,
            cx,
        );

        let mut subscriptions: Vec<Subscription> = TextField::ALL
            .into_iter()
            .zip(inputs.iter())
            .map(|(field, input)| {
                cx.subscribe(input, move |page, input, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        let text = input.read(cx).value().to_string();
                        page.edit_discord_settings(cx, |settings| field.store(text, settings));
                    }
                })
            })
            .collect();
        subscriptions.push(cx.subscribe(
            &activity_type_select,
            |page, _, event: &SelectEvent<Vec<SharedString>>, cx| {
                if let Some(kind) = confirmed_choice(event, &ACTIVITY_TYPES) {
                    page.edit_discord_settings(cx, |settings| settings.activity_type = kind);
                }
            },
        ));
        subscriptions.push(cx.subscribe(
            &status_display_select,
            |page, _, event: &SelectEvent<Vec<SharedString>>, cx| {
                if let Some(shown) = confirmed_choice(event, &STATUS_DISPLAYS) {
                    page.edit_discord_settings(cx, |settings| settings.status_display = shown);
                }
            },
        ));
        subscriptions.push(cx.observe(&state, |page, _, cx| {
            page.sync_counter_ticker(cx);
            cx.notify();
        }));

        let mut page = Self {
            state,
            inputs,
            activity_type_select,
            status_display_select,
            counter_ticker: None,
            _subscriptions: subscriptions,
        };
        page.sync_counter_ticker(cx);
        page
    }

    /// Dropping the task stops it, so another page or a window hidden in the
    /// tray never pays for the ticks.
    fn sync_counter_ticker(&mut self, cx: &mut Context<Self>) {
        if !self.state.read(cx).preview_ticker_wanted() {
            self.counter_ticker = None;
        } else if self.counter_ticker.is_none() {
            self.counter_ticker = Some(cx.spawn(async move |page, cx| loop {
                cx.background_executor().timer(COUNTER_REFRESH).await;
                if page.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }));
        }
    }

    /// The Large/Small image row and the Button 1/2 row.
    fn media_cards(&self, cx: &Context<Self>) -> [Div; 2] {
        let image_inputs = |[key, text, url]: [TextField; 3]| ImageInputs {
            key: self.input(key),
            text: self.input(text),
            url: self.input(url),
        };
        let button = |title, text, url| button_card(title, self.input(text), self.input(url), cx);
        [
            card_pair(
                image_card("Large image", image_inputs(LARGE_IMAGE_FIELDS), cx),
                image_card("Small image", image_inputs(SMALL_IMAGE_FIELDS), cx),
            ),
            card_pair(
                button("Button 1", TextField::Button1Text, TextField::Button1Url),
                button("Button 2", TextField::Button2Text, TextField::Button2Url),
            ),
        ]
    }

    fn input(&self, field: TextField) -> &Entity<InputState> {
        &self.inputs[field as usize]
    }

    fn input_text(&self, field: TextField, cx: &Context<Self>) -> String {
        self.input(field).read(cx).value().to_string()
    }

    fn edit_discord_settings(
        &mut self,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut DiscordSettings),
    ) {
        self.state.update(cx, |state, cx| {
            edit(&mut state.settings.discord);
            cx.notify();
        });
        cx.emit(DiscordSettingsChanged);
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let discord_settings = &self.state.read(cx).settings.discord;
        let update_on_save_change = discord_settings.update_on_save_change;
        let connect_while_game_runs = discord_settings.connect_while_game_runs;
        let page = cx.entity().downgrade();
        let game_page = page.clone();
        h_flex()
            .items_start()
            .justify_between()
            .gap(px(16.))
            .child(page_header("Discord", PAGE_DESCRIPTION, cx))
            .child(
                v_flex()
                    .flex_shrink_0()
                    .items_end()
                    .gap(px(8.))
                    .child(
                        Switch::new("connect-while-game-runs")
                            .small()
                            .checked(connect_while_game_runs)
                            .label(CONNECT_WHILE_GAME_RUNS)
                            .on_click(move |checked, _, cx| {
                                let checked = *checked;
                                let _ = game_page.update(cx, |page, cx| {
                                    page.edit_discord_settings(cx, |settings| {
                                        settings.connect_while_game_runs = checked
                                    })
                                });
                            }),
                    )
                    .child(
                        Switch::new("update-on-save-change")
                            .small()
                            .checked(update_on_save_change)
                            .label(UPDATE_ON_SAVE_CHANGE)
                            .on_click(move |checked, _, cx| {
                                let checked = *checked;
                                let _ = page.update(cx, |page, cx| {
                                    page.edit_discord_settings(cx, |settings| {
                                        settings.update_on_save_change = checked
                                    })
                                });
                            }),
                    ),
            )
    }

    fn application_card(&self, connected: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = AppColors::global(cx);
        let theme = cx.theme();
        let application_id = self.input_text(TextField::ApplicationId, cx);
        let id_invalid =
            !application_id.trim().is_empty() && !is_valid_application_id(application_id.trim());
        let id_input = Input::new(self.input(TextField::ApplicationId))
            .small()
            .font_family(theme.mono_font_family.clone())
            .when(connected, |input| {
                input.suffix(
                    Icon::new(IconName::Check)
                        .size(px(14.))
                        .text_color(colors.success),
                )
            })
            .when(id_invalid, |input| {
                input.border_color(colors.destructive_text)
            });
        card(cx)
            .child(card_title("Application", cx))
            .child(
                h_flex()
                    .items_end()
                    .gap(px(8.))
                    .child(labelled("Application ID", id_input, cx).flex_1().min_w_0())
                    .child(
                        labelled("Type", Select::new(&self.activity_type_select).small(), cx)
                            .w(px(SELECT_WIDTH)),
                    )
                    .child(
                        labelled(
                            "Status shows",
                            Select::new(&self.status_display_select).small(),
                            cx,
                        )
                        .w(px(SELECT_WIDTH)),
                    ),
            )
            .child(if id_invalid {
                hint(APPLICATION_ID_HINT, colors.destructive_text)
            } else {
                hint(APPLICATION_HELP, theme.muted_foreground)
            })
    }

    fn text_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = AppColors::global(cx);
        let theme = cx.theme();
        let presence = &self.state.read(cx).presence;
        let warnings: Vec<AnyElement> = presence
            .warnings
            .iter()
            .map(|warning| hint(warning.clone(), colors.warning))
            .collect();
        let lengths = lengths_line(presence.lengths);
        let mono = theme.mono_font_family.clone();
        card(cx)
            .child(
                h_flex()
                    .justify_between()
                    .child(card_title("Text", cx))
                    .child(
                        Button::new("open-placeholder-list")
                            .small()
                            .ghost()
                            .label("Placeholder list")
                            .tooltip("Opens the Stdout page, which lists every placeholder")
                            .on_click(cx.listener(|page, _, _, cx| {
                                page.request(DiscordPageRequest::OpenPlaceholderList, cx)
                            })),
                    ),
            )
            .children(warnings)
            .child(self.text_row("Details", TextField::Details, TextField::DetailsUrl, cx))
            .child(self.text_row("State", TextField::State, TextField::StateUrl, cx))
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(field_label("Party", cx))
                    .child(
                        div()
                            .w(px(PARTY_INPUT_WIDTH))
                            .child(NumberInput::new(self.input(TextField::PartySize)).small()),
                    )
                    .child(div().text_size(px(12.)).child("of"))
                    .child(
                        div()
                            .w(px(PARTY_INPUT_WIDTH))
                            .child(NumberInput::new(self.input(TextField::PartyMax)).small()),
                    )
                    .child(hint(PARTY_HELP, cx.theme().muted_foreground)),
            )
            .child(
                div()
                    .font_family(mono)
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child(lengths),
            )
    }

    fn text_row(
        &self,
        label: &'static str,
        text: TextField,
        url: TextField,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mono = cx.theme().mono_font_family.clone();
        h_flex()
            .gap(px(8.))
            .child(field_label(label, cx))
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(self.input(text))
                        .small()
                        .font_family(mono.clone()),
                ),
            )
            .child(
                div()
                    .w(px(URL_INPUT_WIDTH))
                    .flex_shrink_0()
                    .child(Input::new(self.input(url)).small().font_family(mono)),
            )
    }

    fn timestamp_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let destructive = AppColors::global(cx).destructive_text;
        let mode = self.state.read(cx).settings.discord.timestamp;
        let options = timestamp_options();
        let selected = options.iter().position(|(option, _)| *option == mode);
        let custom = mode == crate::discord::settings::TimestampMode::Custom;
        let start_invalid =
            custom && parse_local_datetime(&self.input_text(TextField::CustomStart, cx)).is_none();
        let end_text = self.input_text(TextField::CustomEnd, cx);
        let end_invalid =
            custom && !end_text.trim().is_empty() && parse_local_datetime(&end_text).is_none();
        let page = cx.entity().downgrade();
        card(cx)
            .child(card_title("Timestamp", cx))
            .child(
                RadioGroup::horizontal("timestamp-mode")
                    .selected_index(selected)
                    .children(options.map(|(_, label)| label))
                    .on_click(move |index, _, cx| {
                        let Some((chosen, _)) = timestamp_options().get(*index).copied() else {
                            return;
                        };
                        let _ = page.update(cx, |page, cx| {
                            page.edit_discord_settings(cx, |settings| settings.timestamp = chosen)
                        });
                    }),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(field_label("Start", cx))
                    .child(self.datetime_input(TextField::CustomStart, custom, start_invalid, cx))
                    .child(field_label("End", cx))
                    .child(self.datetime_input(TextField::CustomEnd, custom, end_invalid, cx)),
            )
            .when(start_invalid, |card| {
                card.child(hint(CUSTOM_START_HINT, destructive))
            })
    }

    fn datetime_input(
        &self,
        field: TextField,
        enabled: bool,
        invalid: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let destructive = AppColors::global(cx).destructive_text;
        div().flex_1().min_w_0().child(
            Input::new(self.input(field))
                .small()
                .font_family(cx.theme().mono_font_family.clone())
                .disabled(!enabled)
                .when(invalid, |input| input.border_color(destructive)),
        )
    }

    fn request(&mut self, request: DiscordPageRequest, cx: &mut Context<Self>) {
        cx.emit(request);
    }
}

impl Render for DiscordPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        // The workspace keeps `connected_at` exactly while a session is open.
        let connected = state.connected_at.is_some();
        let availability = ActionAvailability::new(
            &state.discord,
            connected,
            state.discord_connection_wanted,
            is_valid_application_id(&state.settings.discord.application_id),
        );
        let discord = state.discord.clone();
        let connection_wanted = state.discord_connection_wanted;
        let waiting_for_game = state.settings.discord.connect_while_game_runs
            && !state.game_running
            && is_valid_application_id(state.settings.discord.application_id.trim());
        let preview = preview_lines(
            &state.presence,
            &state.settings.discord,
            unix_ms(SystemTime::now()),
        );
        let has_activity = state.presence.activity.is_some();
        let updated_at = state.presence_updated_at;
        let queued_until = state.presence_queued_until;
        let page = cx.entity().downgrade();
        let on_request = move |request: DiscordPageRequest, cx: &mut gpui_kit::gpui::App| {
            let _ = page.update(cx, |page, cx| page.request(request, cx));
        };
        centered_page(
            "discord-page",
            PAGE_MAX_WIDTH,
            v_flex()
                .gap(px(20.))
                .child(self.header(cx))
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
                                .child(self.application_card(connected, cx))
                                .child(self.text_card(cx))
                                .child(self.timestamp_card(cx))
                                .children(self.media_cards(cx)),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w(px(SIDE_COLUMN_WIDTH.0))
                                .max_w(px(SIDE_COLUMN_WIDTH.1))
                                .gap(px(COLUMN_GAP))
                                .child(account_card(
                                    &discord,
                                    waiting_for_game,
                                    connection_wanted,
                                    cx,
                                ))
                                .child(preview_card(&preview, has_activity, cx)),
                        ),
                )
                .child(footer_bar(
                    availability,
                    updated_at,
                    queued_until,
                    on_request,
                    cx,
                )),
        )
    }
}

fn text_input(
    field: TextField,
    settings: &DiscordSettings,
    window: &mut Window,
    cx: &mut Context<DiscordPage>,
) -> Entity<InputState> {
    let text = field.initial_text(settings);
    cx.new(|cx| {
        let input = InputState::new(window, cx)
            .placeholder(field.placeholder())
            .default_value(text);
        if field.is_number() {
            input
                .validate(|text, _| text.chars().all(|character| character.is_ascii_digit()))
                .min(0.)
                .max(f64::from(u32::MAX))
        } else {
            input
        }
    })
}

fn label_select<const N: usize>(
    labels: [&'static str; N],
    selected: Option<usize>,
    window: &mut Window,
    cx: &mut Context<DiscordPage>,
) -> Entity<LabelSelect> {
    let items: Vec<SharedString> = labels.into_iter().map(SharedString::from).collect();
    cx.new(|cx| SelectState::new(items, selected.map(IndexPath::new), window, cx))
}

fn confirmed_choice<T: Copy>(
    event: &SelectEvent<Vec<SharedString>>,
    choices: &[(T, &'static str)],
) -> Option<T> {
    let SelectEvent::Confirm(Some(label)) = event else {
        return None;
    };
    choices
        .iter()
        .find(|(_, choice)| *choice == label.as_ref())
        .map(|(value, _)| *value)
}

fn field_label(label: &'static str, cx: &Context<DiscordPage>) -> impl IntoElement {
    div()
        .w(px(FIELD_LABEL_WIDTH))
        .flex_shrink_0()
        .text_size(px(12.))
        .text_color(cx.theme().muted_foreground)
        .child(label)
}

fn labelled(
    label: &'static str,
    control: impl IntoElement,
    cx: &Context<DiscordPage>,
) -> gpui_kit::gpui::Div {
    v_flex()
        .gap(px(4.))
        .child(
            div()
                .text_size(px(12.))
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(control)
}

fn hint(text: impl Into<SharedString>, color: gpui_kit::gpui::Hsla) -> AnyElement {
    div()
        .text_size(px(12.))
        .text_color(color)
        .child(text.into())
        .into_any_element()
}
