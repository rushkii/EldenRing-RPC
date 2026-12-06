use std::{
    io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use futures::StreamExt as _;
use gpui_kit::{
    component::{h_flex, v_flex, ActiveTheme},
    gpui::{
        actions, App, AppContext as _, ClickEvent, Context, Entity, FocusHandle, Focusable,
        InteractiveElement, IntoElement, KeyBinding, ParentElement, PathPromptOptions, Render,
        Styled, Subscription, Task, Window,
    },
};

use crate::{
    app::{error_entry, format_entry, report_unreadable_slots},
    discord::{
        activity::build_activity,
        client::{ClientCommand, ClientEvent, DiscordClient, NamedPipes},
        detect::running_discord_pipe,
    },
    gui::{
        app_state::{AppState, Page},
        discord_status::OpenSession,
        game_process::{game_connect_action, game_is_running, GameConnectAction},
        pages::{
            discord::{DiscordPage, DiscordPageRequest, DiscordSettingsChanged},
            discord_model::connectable_application_id,
            settings::{FontSettingsChanged, SettingsPage, WindowSettingsChanged},
            stdout::{StdoutPage, StdoutSettingsChanged},
        },
        presence_clock::presence_clock,
        save_bar::{SaveBar, SaveBarEvent},
        save_feed::{SaveEvent, SaveFeed},
        save_presence::PresenceCheck,
        save_source::{
            moved_to_another_profile, profile_choice, resolve_save_source, ProfileChoice,
            SaveSource,
        },
        settings::{save_settings, GuiSettings},
        sidebar::sidebar,
        status_bar::status_bar,
        stdout_sink::StdoutSink,
        theme::apply_fonts,
        tray::{start_tray, Tray, TrayEvent},
        window_controls::window_controls_row,
        window_visibility::{hide_window, show_window},
    },
    output::OutputMode,
    save_locator::{detect_saves_in, masked_path, LocateError},
    temp_copy::check_watchable,
};

actions!(
    eldenring_rpc,
    [
        ShowStdout,
        ShowDiscord,
        ShowSettings,
        BrowseSave,
        DetectSave,
        ConnectDiscord,
        DisconnectDiscord,
        UpdatePresence
    ]
);

const KEY_CONTEXT: &str = "Workspace";
/// The watcher only reacts to writes, so a deleted save is noticed by polling
/// its metadata.
const SAVE_PRESENCE_CHECK_INTERVAL: Duration = Duration::from_secs(2);
const BROWSE_PROMPT: &str = "Choose ER0000.sl2";
const SETTINGS_SAVE_DEBOUNCE: Duration = Duration::from_millis(500);
const DISCORD_CHECK_INTERVAL: Duration = Duration::from_secs(10);
const GAME_CHECK_INTERVAL: Duration = Duration::from_secs(5);

pub fn bind_workspace_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-1", ShowStdout, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-2", ShowDiscord, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-,", ShowSettings, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-o", BrowseSave, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-r", DetectSave, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-enter", UpdatePresence, Some(KEY_CONTEXT)),
    ]);
}

/// Where the GUI reads and writes outside the save: all resolved once at start.
pub struct WorkspacePaths {
    pub settings_path: Option<PathBuf>,
    pub save_root: Option<PathBuf>,
    pub temp_root: PathBuf,
}

pub struct Workspace {
    state: Entity<AppState>,
    paths: WorkspacePaths,
    save_bar: Entity<SaveBar>,
    stdout_page: Entity<StdoutPage>,
    discord_page: Entity<DiscordPage>,
    settings_page: Entity<SettingsPage>,
    pending_settings_save: Option<Task<()>>,
    presence: PresenceCheck,
    feed: Option<SaveFeed>,
    feed_task: Option<Task<()>>,
    stdout_sink: StdoutSink,
    discord_client: DiscordClient,
    /// Whether the last activity handed to the client was a presence rather
    /// than a clear, so a missing character clears Discord only once.
    last_sent_activity_was_some: bool,
    /// Gates sending instead of the status, which turns Error on a rejected
    /// send while the session stays open.
    discord_session: Option<OpenSession>,
    focus_handle: FocusHandle,
    _presence_task: Task<()>,
    _discord_task: Task<()>,
    _discord_events_task: Task<()>,
    /// `None` until the first check after start.
    game_running: Option<bool>,
    /// The value last acted on, so a toggle on the Discord page is noticed.
    connect_while_game_runs: bool,
    _game_task: Task<()>,
    /// `None` when the icon could not be created; closing then quits, so the
    /// app never hides with no way back.
    tray: Option<Tray>,
    _tray_events_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl Workspace {
    pub fn new(
        settings: GuiSettings,
        paths: WorkspacePaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let save_source = resolve_with(&settings, paths.save_root.as_deref());
        let state = cx.new(|_| AppState::new(save_source, settings));
        let save_bar = cx.new(|cx| SaveBar::new(state.clone(), window, cx));
        let stdout_page = cx.new(|cx| StdoutPage::new(state.clone(), window, cx));
        let discord_page = cx.new(|cx| DiscordPage::new(state.clone(), window, cx));
        let settings_page = cx.new(|cx| SettingsPage::new(state.clone(), window, cx));
        let subscriptions = vec![
            // Closing the window releases the workspace; quitting may not, so both flush.
            cx.on_release(|workspace, cx| workspace.flush_pending_settings_save(cx)),
            cx.on_app_quit(|workspace, cx| {
                workspace.flush_pending_settings_save(cx);
                workspace.tray = None;
                futures::future::ready(())
            }),
            cx.subscribe_in(&save_bar, window, Self::on_save_bar_event),
            cx.subscribe(
                &stdout_page,
                |workspace, _, _: &StdoutSettingsChanged, cx| workspace.schedule_settings_save(cx),
            ),
            cx.subscribe(
                &discord_page,
                |workspace, _, _: &DiscordSettingsChanged, cx| {
                    workspace.on_discord_settings_changed(cx)
                },
            ),
            cx.subscribe(
                &discord_page,
                |workspace, _, request: &DiscordPageRequest, cx| {
                    workspace.handle_discord_page_request(request, cx)
                },
            ),
            cx.subscribe(
                &settings_page,
                |workspace, _, _: &WindowSettingsChanged, cx| workspace.schedule_settings_save(cx),
            ),
            cx.subscribe(
                &settings_page,
                |workspace, _, _: &FontSettingsChanged, cx| {
                    let fonts = workspace.state.read(cx).settings.fonts.clone();
                    apply_fonts(&fonts, cx);
                    workspace.schedule_settings_save(cx)
                },
            ),
        ];
        let presence_task = cx.spawn(async move |workspace, cx| loop {
            cx.background_executor()
                .timer(SAVE_PRESENCE_CHECK_INTERVAL)
                .await;
            let Ok(checked_path) = workspace.update(cx, |workspace, cx| {
                workspace
                    .state
                    .read(cx)
                    .save_source
                    .watched_path()
                    .map(Path::to_path_buf)
            }) else {
                break;
            };
            // A save on a slow network share must not stall the UI thread.
            let file_exists = match checked_path.clone() {
                Some(path) => {
                    cx.background_executor()
                        .spawn(async move { path.is_file() })
                        .await
                }
                None => false,
            };
            let Ok((settings, save_root)) = workspace.update(cx, |workspace, cx| {
                workspace.check_save_presence(checked_path.as_deref(), file_exists, cx);
                (
                    workspace.state.read(cx).settings.clone(),
                    workspace.paths.save_root.clone(),
                )
            }) else {
                break;
            };
            // Detection reads folder metadata, which must not stall the UI thread either.
            let fresh_source = cx
                .background_executor()
                .spawn(async move { resolve_with(&settings, save_root.as_deref()) })
                .await;
            if workspace
                .update(cx, |workspace, cx| {
                    workspace.follow_active_profile(fresh_source, cx)
                })
                .is_err()
            {
                break;
            }
        });
        let discord_task = cx.spawn(async move |workspace, cx| loop {
            let pipe = cx
                .background_executor()
                .spawn(async { running_discord_pipe() })
                .await;
            if workspace
                .update(cx, |workspace, cx| workspace.set_discord_status(pipe, cx))
                .is_err()
            {
                break;
            }
            cx.background_executor().timer(DISCORD_CHECK_INTERVAL).await;
        });
        let game_task = cx.spawn(async move |workspace, cx| loop {
            let running = cx
                .background_executor()
                .spawn(async { game_is_running() })
                .await;
            if workspace
                .update(cx, |workspace, cx| workspace.on_game_check(running, cx))
                .is_err()
            {
                break;
            }
            cx.background_executor().timer(GAME_CHECK_INTERVAL).await;
        });
        let (discord_client, discord_events) = DiscordClient::start(NamedPipes);
        let discord_events_task = cx.spawn(async move |workspace, cx| {
            let mut discord_events = discord_events;
            loop {
                // recv blocks, so it runs off the UI thread; the receiver is
                // handed back with each event.
                let (returned_events, event) = cx
                    .background_executor()
                    .spawn(async move {
                        let event = discord_events.recv();
                        (discord_events, event)
                    })
                    .await;
                discord_events = returned_events;
                let Ok(event) = event else {
                    break;
                };
                if workspace
                    .update(cx, |workspace, cx| workspace.handle_client_event(event, cx))
                    .is_err()
                {
                    break;
                }
            }
        });
        let (tray, tray_events_task) = match start_tray() {
            Some((tray, events)) => (
                Some(tray),
                Some(spawn_tray_events(events, state.clone(), window, cx)),
            ),
            None => (None, None),
        };
        let workspace_handle = cx.weak_entity();
        let visibility_state = state.clone();
        window.on_window_should_close(cx, move |window, cx| {
            let close_to_tray = workspace_handle.upgrade().is_some_and(|workspace| {
                let workspace = workspace.read(cx);
                workspace.tray.is_some() && workspace.state.read(cx).settings.window.close_to_tray
            });
            if close_to_tray {
                hide_window(window);
                set_window_visible(&visibility_state, false, cx);
            }
            !close_to_tray
        });
        let settings_connect_while_game_runs =
            state.read(cx).settings.discord.connect_while_game_runs;
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let mut workspace = Self {
            state,
            paths,
            save_bar,
            stdout_page,
            discord_page,
            settings_page,
            pending_settings_save: None,
            presence: PresenceCheck::new(),
            feed: None,
            feed_task: None,
            stdout_sink: StdoutSink::new(),
            discord_client,
            last_sent_activity_was_some: false,
            discord_session: None,
            focus_handle,
            _presence_task: presence_task,
            _discord_task: discord_task,
            _discord_events_task: discord_events_task,
            game_running: None,
            connect_while_game_runs: settings_connect_while_game_runs,
            _game_task: game_task,
            tray,
            _tray_events_task: tray_events_task,
            _subscriptions: subscriptions,
        };
        workspace.restart_feed(cx);
        if !settings_connect_while_game_runs {
            workspace.connect_discord_if_configured(cx);
        }
        workspace
    }

    fn on_save_bar_event(
        &mut self,
        _: &Entity<SaveBar>,
        event: &SaveBarEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SaveBarEvent::Browse => self.browse(&BrowseSave, window, cx),
            SaveBarEvent::DetectAgain => self.detect_again(&DetectSave, window, cx),
            SaveBarEvent::ChooseFile(path) => self.choose_manual_path(path.clone(), cx),
            SaveBarEvent::SelectProfile(index) => self.select_profile(*index, cx),
        }
    }

    fn show_stdout(&mut self, _: &ShowStdout, _: &mut Window, cx: &mut Context<Self>) {
        self.show_page(Page::Stdout, cx);
    }

    fn set_discord_status(&mut self, pipe: Option<u8>, cx: &mut Context<Self>) {
        let previous = self.state.read(cx).discord.clone();
        let discord = previous.clone().with_detection(pipe);
        if previous == discord {
            return;
        }
        self.state.update(cx, |state, cx| {
            state.discord = discord;
            cx.notify();
        });
    }

    fn connect_discord(&mut self, _: &ConnectDiscord, _: &mut Window, cx: &mut Context<Self>) {
        self.connect_discord_if_configured(cx);
    }

    /// Without a valid Application ID there is nothing to connect to; the
    /// Discord page explains that, so this stays silent.
    fn connect_discord_if_configured(&mut self, cx: &mut Context<Self>) {
        let settings = &self.state.read(cx).settings.discord;
        let Some(application_id) =
            connectable_application_id(&settings.application_id).map(str::to_string)
        else {
            return;
        };
        self.set_discord_connection_wanted(true, cx);
        self.discord_client
            .send(ClientCommand::Connect { application_id });
    }

    fn disconnect_discord(
        &mut self,
        _: &DisconnectDiscord,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.end_discord_connection(cx);
    }

    fn end_discord_connection(&mut self, cx: &mut Context<Self>) {
        self.state
            .update(cx, |state, _| state.clear_presence_queue());
        self.set_discord_connection_wanted(false, cx);
        self.discord_session = None;
        self.last_sent_activity_was_some = false;
        self.discord_client.send(ClientCommand::Disconnect);
    }

    fn set_discord_connection_wanted(&mut self, wanted: bool, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            state.discord_connection_wanted = wanted;
            cx.notify();
        });
    }

    fn update_presence(&mut self, _: &UpdatePresence, _: &mut Window, cx: &mut Context<Self>) {
        self.rebuild_presence(true, cx);
    }

    fn handle_discord_page_request(
        &mut self,
        request: &DiscordPageRequest,
        cx: &mut Context<Self>,
    ) {
        match request {
            DiscordPageRequest::Connect => self.connect_discord_if_configured(cx),
            DiscordPageRequest::Disconnect => self.end_discord_connection(cx),
            DiscordPageRequest::UpdatePresence => self.rebuild_presence(true, cx),
            DiscordPageRequest::OpenPlaceholderList => self.show_page(Page::Stdout, cx),
        }
    }

    /// Called by the Discord page after an edit: the preview follows at once,
    /// Discord only on the next send. Editing the Application ID does not
    /// reconnect; only Connect does.
    pub fn on_discord_settings_changed(&mut self, cx: &mut Context<Self>) {
        self.apply_connect_while_game_runs_toggle(cx);
        self.rebuild_presence(false, cx);
        self.schedule_settings_save(cx);
    }

    fn on_game_check(&mut self, running: bool, cx: &mut Context<Self>) {
        let session_live =
            self.state.read(cx).discord_connection_wanted && self.discord_session.is_some();
        let action = game_connect_action(
            self.game_running,
            running,
            self.connect_while_game_runs,
            session_live,
        );
        self.game_running = Some(running);
        self.state.update(cx, |state, cx| {
            if state.game_running != running {
                state.game_running = running;
                cx.notify();
            }
        });
        match action {
            GameConnectAction::Connect => {
                eprintln!("discord: Elden Ring started; connecting");
                // The client retries every 10 s while wanted, even when the
                // pipe listing has not seen Discord yet.
                self.connect_discord_if_configured(cx);
            }
            GameConnectAction::Disconnect => {
                eprintln!("discord: Elden Ring quit; disconnecting");
                self.end_discord_connection(cx);
            }
            GameConnectAction::Nothing => {}
        }
    }

    /// Turning the setting on follows the game from now on; turning it off
    /// goes back to staying connected whenever an Application ID is set.
    fn apply_connect_while_game_runs_toggle(&mut self, cx: &mut Context<Self>) {
        let enabled = self.state.read(cx).settings.discord.connect_while_game_runs;
        if enabled == self.connect_while_game_runs {
            return;
        }
        self.connect_while_game_runs = enabled;
        let wanted = self.state.read(cx).discord_connection_wanted;
        match (enabled, self.game_running == Some(true)) {
            (true, true) | (false, _) if !wanted => self.connect_discord_if_configured(cx),
            (true, false) if wanted => self.end_discord_connection(cx),
            _ => {}
        }
    }

    /// No active slot builds no activity, so sending it clears the presence.
    fn rebuild_presence(&mut self, send: bool, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let clock = presence_clock(SystemTime::now(), state.app_started_at, state.connected_at);
        let presence = build_activity(&state.settings.discord, state.active_slot(), &clock);
        let activity = presence.activity.clone();
        self.state.update(cx, |state, cx| {
            state.set_presence(presence);
            cx.notify();
        });
        if should_send_presence(PresenceSend {
            requested: send,
            activity_is_none: activity.is_none(),
            last_sent_was_some: self.last_sent_activity_was_some,
            session_open: self.discord_session.is_some(),
        }) {
            self.last_sent_activity_was_some = activity.is_some();
            self.discord_client
                .send(ClientCommand::SetActivity(activity));
        }
        cx.notify();
    }

    fn handle_client_event(&mut self, event: ClientEvent, cx: &mut Context<Self>) {
        let just_connected = matches!(event, ClientEvent::Connected { .. });
        match &event {
            ClientEvent::Connected { user, pipe, .. } => {
                self.last_sent_activity_was_some = false;
                self.discord_session = Some(OpenSession {
                    user: user.clone(),
                    pipe: *pipe,
                });
            }
            // A new attempt replaces (closes) any earlier session.
            ClientEvent::Connecting { .. } | ClientEvent::Disconnected => {
                self.discord_session = None;
                self.last_sent_activity_was_some = false;
            }
            ClientEvent::Updated { .. }
            | ClientEvent::Queued { .. }
            | ClientEvent::Error { .. } => {}
        }
        let session = self.discord_session.clone();
        self.state.update(cx, |state, cx| {
            state.apply_client_event(&event, session.as_ref(), SystemTime::now());
            cx.notify();
        });
        if just_connected {
            // The first presence goes out without waiting for a save change.
            self.rebuild_presence(true, cx);
        }
        cx.notify();
    }

    fn show_discord(&mut self, _: &ShowDiscord, _: &mut Window, cx: &mut Context<Self>) {
        self.show_page(Page::Discord, cx);
    }

    /// A click handler that switches to `page`, for the sidebar and status bar.
    fn page_opener(
        &self,
        page: Page,
        cx: &Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + Clone + 'static {
        let workspace = cx.entity().downgrade();
        move |_, _, cx| {
            let _ = workspace.update(cx, |workspace, cx| workspace.show_page(page, cx));
        }
    }

    fn show_settings(&mut self, _: &ShowSettings, _: &mut Window, cx: &mut Context<Self>) {
        self.show_page(Page::Settings, cx);
    }

    fn show_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            state.page = page;
            cx.notify();
        });
        cx.notify();
    }

    fn browse(&mut self, _: &BrowseSave, _: &mut Window, cx: &mut Context<Self>) {
        let chosen_paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(BROWSE_PROMPT.into()),
        });
        cx.spawn(async move |workspace, cx| {
            let Ok(Ok(Some(paths))) = chosen_paths.await else {
                return;
            };
            if let Some(path) = paths.into_iter().next() {
                let _ =
                    workspace.update(cx, |workspace, cx| workspace.choose_manual_path(path, cx));
            }
        })
        .detach();
    }

    fn detect_again(&mut self, _: &DetectSave, _: &mut Window, cx: &mut Context<Self>) {
        self.edit_settings(cx, |settings| {
            settings.manual_save_path = None;
            settings.selected_profile = None;
        });
        self.resolve_and_restart(true, cx);
    }

    fn choose_manual_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.edit_settings(cx, |settings| settings.manual_save_path = Some(path));
        self.resolve_and_restart(false, cx);
    }

    fn select_profile(&mut self, index: usize, cx: &mut Context<Self>) {
        let choice = match &self.state.read(cx).save_source {
            SaveSource::SeveralProfiles { profiles, .. } => profile_choice(profiles, index),
            _ => None,
        };
        let Some(choice) = choice else {
            return;
        };
        self.edit_settings(cx, |settings| {
            settings.selected_profile = match choice {
                ProfileChoice::FollowActive => None,
                ProfileChoice::Pin(profile_path) => Some(profile_path),
            }
        });
        self.resolve_and_restart(false, cx);
    }

    fn edit_settings(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut GuiSettings)) {
        let settings = self.state.update(cx, |state, _| {
            edit(&mut state.settings);
            state.settings.clone()
        });
        self.persist_settings(&settings);
    }

    /// Replacing the task drops (cancels) the previous one, so only the last
    /// edit within the debounce window is written.
    fn schedule_settings_save(&mut self, cx: &mut Context<Self>) {
        self.pending_settings_save = Some(cx.spawn(async move |workspace, cx| {
            cx.background_executor().timer(SETTINGS_SAVE_DEBOUNCE).await;
            let _ = workspace.update(cx, |workspace, cx| {
                let settings = workspace.state.read(cx).settings.clone();
                workspace.persist_settings(&settings);
                workspace.pending_settings_save = None;
            });
        }));
    }

    /// Writes an edit still waiting out the debounce, so it is not lost on close.
    fn flush_pending_settings_save(&mut self, cx: &App) {
        if self.pending_settings_save.take().is_some() {
            let settings = self.state.read(cx).settings.clone();
            self.persist_settings(&settings);
        }
    }

    pub fn persist_settings(&self, settings: &GuiSettings) {
        let (Some(settings_path), Some(save_root)) =
            (&self.paths.settings_path, &self.paths.save_root)
        else {
            return;
        };
        if let Err(error) = save_settings(settings_path, save_root, settings) {
            eprintln!("warning: {error}");
        }
    }

    /// `force_restart` re-reads the same file, as "Detect again" promises.
    fn resolve_and_restart(&mut self, force_restart: bool, cx: &mut Context<Self>) {
        let settings = self.state.read(cx).settings.clone();
        let save_source = resolve_with(&settings, self.paths.save_root.as_deref());
        self.apply_save_source(save_source, force_restart, cx);
    }

    /// Switches to the profile the player is on now; a pinned profile or a
    /// manual save stays.
    fn follow_active_profile(&mut self, fresh_source: SaveSource, cx: &mut Context<Self>) {
        if !moved_to_another_profile(&self.state.read(cx).save_source, &fresh_source) {
            return;
        }
        if let Some(path) = fresh_source.watched_path() {
            eprintln!("switching to the active profile {}", masked_path(path));
        }
        self.apply_save_source(fresh_source, false, cx);
    }

    fn apply_save_source(
        &mut self,
        save_source: SaveSource,
        force_restart: bool,
        cx: &mut Context<Self>,
    ) {
        let file_changed = self.state.update(cx, |state, cx| {
            let file_changed = state.switch_source(save_source);
            cx.notify();
            file_changed
        });
        if file_changed || force_restart || self.feed.is_none() {
            self.restart_feed(cx);
        }
        if file_changed {
            let send = self.state.read(cx).settings.discord.update_on_save_change;
            self.rebuild_presence(send, cx);
        }
        cx.notify();
    }

    /// `file_exists` was measured for `checked_path`; a source switched in the
    /// meantime is left for the next tick.
    fn check_save_presence(
        &mut self,
        checked_path: Option<&Path>,
        file_exists: bool,
        cx: &mut Context<Self>,
    ) {
        let save_source = self.state.read(cx).save_source.clone();
        if save_source.watched_path() != checked_path {
            return;
        }
        if self.presence.should_resolve(&save_source, |_| file_exists) {
            self.resolve_and_restart(false, cx);
        }
    }

    fn restart_feed(&mut self, cx: &mut Context<Self>) {
        self.feed_task = None;
        self.feed = None;
        let Some(save_path) = self
            .state
            .read(cx)
            .save_source
            .watched_path()
            .map(Path::to_path_buf)
        else {
            return;
        };
        if let Err(message) = check_watchable(&save_path, &self.paths.temp_root) {
            eprintln!("error: {message}");
            self.state.update(cx, |state, cx| {
                state.last_error = Some(message);
                cx.notify();
            });
            return;
        }
        let (feed, mut events) = SaveFeed::start(save_path, self.paths.temp_root.clone());
        self.feed = Some(feed);
        self.feed_task = Some(cx.spawn(async move |workspace, cx| {
            while let Some(event) = events.next().await {
                if workspace
                    .update(cx, |workspace, cx| workspace.handle_save_event(event, cx))
                    .is_err()
                {
                    break;
                }
            }
        }));
    }

    fn handle_save_event(&mut self, event: SaveEvent, cx: &mut Context<Self>) {
        let stdout_settings = self.state.read(cx).settings.stdout.clone();
        let entry = match &event {
            SaveEvent::Changed { processed, .. } => {
                if stdout_settings.output_mode == OutputMode::Text {
                    report_unreadable_slots(&processed.save);
                }
                Some(format_entry(
                    processed,
                    stdout_settings.output_mode,
                    &stdout_settings.text_template,
                ))
            }
            SaveEvent::Failed { error, .. } => error_entry(error, stdout_settings.output_mode),
        };
        if let Some(entry) = entry {
            self.stdout_sink
                .write_entry(&entry, &mut io::stdout().lock());
        }
        self.state.update(cx, |state, cx| {
            state.apply(event);
            cx.notify();
        });
        let send = self.state.read(cx).settings.discord.update_on_save_change;
        self.rebuild_presence(send, cx);
        cx.notify();
    }
}

/// What decides whether a rebuilt presence goes to Discord.
#[derive(Clone, Copy)]
struct PresenceSend {
    requested: bool,
    activity_is_none: bool,
    last_sent_was_some: bool,
    session_open: bool,
}

/// A presence left over from a character that is gone would be wrong, so the
/// clear goes out even when save changes are not sent; but only once, since
/// every send counts against Discord's 5 per 20 s.
fn should_send_presence(send: PresenceSend) -> bool {
    let clears_a_shown_presence = send.activity_is_none && send.last_sent_was_some;
    send.session_open && (send.requested || clears_a_shown_presence)
}

fn resolve_with(settings: &GuiSettings, save_root: Option<&Path>) -> SaveSource {
    let detection = match save_root {
        Some(save_root) => detect_saves_in(save_root),
        None => Err(LocateError::AppDataNotSet),
    };
    resolve_save_source(
        settings.manual_save_path.as_deref(),
        settings.selected_profile.as_deref(),
        detection,
    )
}

impl Focusable for Workspace {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let save_bar_focus = self.save_bar.focus_handle(cx);
        let open_stdout = self.page_opener(Page::Stdout, cx);
        let open_discord = self.page_opener(Page::Discord, cx);
        let open_settings = self.page_opener(Page::Settings, cx);
        let open_discord_from_status = self.page_opener(Page::Discord, cx);
        let sidebar = sidebar(state, open_stdout, open_discord, open_settings, cx);
        let status_bar = status_bar(
            state,
            move |_, window, cx| save_bar_focus.focus(window, cx),
            open_discord_from_status,
            cx,
        );
        let theme = cx.theme();
        h_flex()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::show_stdout))
            .on_action(cx.listener(Self::show_discord))
            .on_action(cx.listener(Self::show_settings))
            .on_action(cx.listener(Self::browse))
            .on_action(cx.listener(Self::detect_again))
            .on_action(cx.listener(Self::connect_discord))
            .on_action(cx.listener(Self::disconnect_discord))
            .on_action(cx.listener(Self::update_presence))
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .font_family(theme.font_family.clone())
            .child(sidebar)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(window_controls_row(window, cx))
                    .child(self.save_bar.clone())
                    .child(match state.page {
                        Page::Stdout => self.stdout_page.clone().into_any_element(),
                        Page::Discord => self.discord_page.clone().into_any_element(),
                        Page::Settings => self.settings_page.clone().into_any_element(),
                    })
                    .child(status_bar),
            )
    }
}

/// The Discord page's per-second ticker stops while the window is hidden.
fn set_window_visible(state: &Entity<AppState>, visible: bool, cx: &mut App) {
    state.update(cx, |state, cx| {
        if state.window_visible != visible {
            state.window_visible = visible;
            cx.notify();
        }
    });
}

fn spawn_tray_events(
    events: std::sync::mpsc::Receiver<TrayEvent>,
    state: Entity<AppState>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Task<()> {
    cx.spawn_in(window, async move |_, cx| {
        let mut events = events;
        loop {
            // recv blocks, so it runs off the UI thread like the Discord events.
            let (returned_events, event) = cx
                .background_executor()
                .spawn(async move {
                    let event = events.recv();
                    (events, event)
                })
                .await;
            events = returned_events;
            let Ok(event) = event else {
                break;
            };
            let handled = cx.update(|window, cx| match event {
                TrayEvent::ShowWindow => {
                    show_window(window);
                    set_window_visible(&state, true, cx);
                }
                TrayEvent::Quit => cx.quit(),
            });
            if handled.is_err() {
                break;
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{should_send_presence, PresenceSend};

    fn send(requested: bool, activity_is_none: bool, last_sent_was_some: bool) -> PresenceSend {
        PresenceSend {
            requested,
            activity_is_none,
            last_sent_was_some,
            session_open: true,
        }
    }

    #[test]
    fn sends_a_requested_presence_only_over_an_open_session() {
        assert!(should_send_presence(send(true, false, false)));
        assert!(should_send_presence(send(true, false, true)));
        assert!(!should_send_presence(PresenceSend {
            session_open: false,
            ..send(true, false, false)
        }));
        assert!(!should_send_presence(send(false, false, true)));
    }

    #[test]
    fn the_clear_goes_out_once_when_the_character_goes_away() {
        assert!(should_send_presence(send(false, true, true)));
        assert!(!should_send_presence(send(false, true, false)));
        assert!(!should_send_presence(PresenceSend {
            session_open: false,
            ..send(false, true, true)
        }));
    }

    #[test]
    fn an_explicit_update_still_sends_the_clear() {
        assert!(should_send_presence(send(true, true, false)));
        assert!(should_send_presence(send(true, true, true)));
    }
}
