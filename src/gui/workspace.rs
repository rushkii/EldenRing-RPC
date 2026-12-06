use std::{
    io,
    path::{Path, PathBuf},
    time::Duration,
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
    discord::detect::running_discord_pipe,
    gui::{
        app_state::{AppState, Page},
        discord_status::DiscordStatus,
        pages::{
            discord::discord_page,
            settings::{FontSettingsChanged, SettingsPage},
            stdout::{StdoutPage, StdoutSettingsChanged},
        },
        save_bar::{SaveBar, SaveBarEvent},
        save_feed::{SaveEvent, SaveFeed},
        save_presence::PresenceCheck,
        save_source::resolve_save_source,
        settings::{save_settings, GuiSettings},
        sidebar::sidebar,
        status_bar::status_bar,
        stdout_sink::StdoutSink,
        theme::apply_fonts,
        window_controls::window_controls_row,
    },
    output::OutputMode,
    save_locator::{detect_saves_in, LocateError},
    temp_copy::check_watchable,
};

actions!(
    eldenring_rpc,
    [
        ShowStdout,
        ShowDiscord,
        ShowSettings,
        BrowseSave,
        DetectSave
    ]
);

const KEY_CONTEXT: &str = "Workspace";
/// The watcher only reacts to writes, so a deleted save is noticed by polling
/// its metadata.
const SAVE_PRESENCE_CHECK_INTERVAL: Duration = Duration::from_secs(2);
const BROWSE_PROMPT: &str = "Choose ER0000.sl2";
const SETTINGS_SAVE_DEBOUNCE: Duration = Duration::from_millis(500);
const DISCORD_CHECK_INTERVAL: Duration = Duration::from_secs(10);

pub fn bind_workspace_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-1", ShowStdout, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-2", ShowDiscord, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-,", ShowSettings, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-o", BrowseSave, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-r", DetectSave, Some(KEY_CONTEXT)),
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
    settings_page: Entity<SettingsPage>,
    pending_settings_save: Option<Task<()>>,
    presence: PresenceCheck,
    feed: Option<SaveFeed>,
    feed_task: Option<Task<()>>,
    stdout_sink: StdoutSink,
    focus_handle: FocusHandle,
    _presence_task: Task<()>,
    _discord_task: Task<()>,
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
        let settings_page = cx.new(|cx| SettingsPage::new(state.clone(), window, cx));
        let subscriptions = vec![
            // Closing the window releases the workspace; quitting may not, so both flush.
            cx.on_release(|workspace, cx| workspace.flush_pending_settings_save(cx)),
            cx.on_app_quit(|workspace, cx| {
                workspace.flush_pending_settings_save(cx);
                futures::future::ready(())
            }),
            cx.subscribe_in(&save_bar, window, Self::on_save_bar_event),
            cx.subscribe(
                &stdout_page,
                |workspace, _, _: &StdoutSettingsChanged, cx| workspace.schedule_settings_save(cx),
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
            if workspace
                .update(cx, |workspace, cx| {
                    workspace.check_save_presence(checked_path.as_deref(), file_exists, cx)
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
            let discord = DiscordStatus::from_pipe(pipe);
            if workspace
                .update(cx, |workspace, cx| {
                    workspace.set_discord_status(discord, cx)
                })
                .is_err()
            {
                break;
            }
            cx.background_executor().timer(DISCORD_CHECK_INTERVAL).await;
        });
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let mut workspace = Self {
            state,
            paths,
            save_bar,
            stdout_page,
            settings_page,
            pending_settings_save: None,
            presence: PresenceCheck::new(),
            feed: None,
            feed_task: None,
            stdout_sink: StdoutSink::new(),
            focus_handle,
            _presence_task: presence_task,
            _discord_task: discord_task,
            _subscriptions: subscriptions,
        };
        workspace.restart_feed(cx);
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

    fn set_discord_status(&mut self, discord: DiscordStatus, cx: &mut Context<Self>) {
        if self.state.read(cx).discord == discord {
            return;
        }
        self.state.update(cx, |state, cx| {
            state.discord = discord;
            cx.notify();
        });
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
        self.edit_settings(cx, |settings| settings.manual_save_path = None);
        self.resolve_and_restart(true, cx);
    }

    fn choose_manual_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.edit_settings(cx, |settings| settings.manual_save_path = Some(path));
        self.resolve_and_restart(false, cx);
    }

    fn select_profile(&mut self, index: usize, cx: &mut Context<Self>) {
        let profile_path = match &self.state.read(cx).save_source {
            crate::gui::save_source::SaveSource::SeveralProfiles { profiles, .. } => {
                profiles.get(index).cloned()
            }
            _ => None,
        };
        if let Some(profile_path) = profile_path {
            self.edit_settings(cx, |settings| {
                settings.selected_profile = Some(profile_path)
            });
            self.resolve_and_restart(false, cx);
        }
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
        let file_changed = self.state.update(cx, |state, cx| {
            let file_changed = state.switch_source(save_source);
            cx.notify();
            file_changed
        });
        if file_changed || force_restart || self.feed.is_none() {
            self.restart_feed(cx);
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
        cx.notify();
    }
}

fn resolve_with(
    settings: &GuiSettings,
    save_root: Option<&Path>,
) -> crate::gui::save_source::SaveSource {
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
                        Page::Discord => discord_page(state.discord, cx).into_any_element(),
                        Page::Settings => self.settings_page.clone().into_any_element(),
                    })
                    .child(status_bar),
            )
    }
}
