# GUI Architecture

How the GUI wires the existing pipeline to the screen. Everything here is **planned**.

## Data flow

```
 watcher thread (notify, existing)            Discord IPC thread (new)
   debounce → read_stable → temp copy           named pipe \\.\pipe\discord-ipc-N
   → SaveFile::parse → ActiveSlotTracker         handshake → READY (user) → SET_ACTIVITY
            │  SaveEvent                                  ▲      │ DiscordEvent
            ▼                                             │      ▼
   ┌────────────────────────── async channels ───────────────────────────┐
   │                                                                     │
   ▼                                                                     │
 UI task (cx.spawn) ──► Entity<AppState>.update(..) ──► cx.notify() ──► repaint
                                │                                        │
                                ├─► stdout sink (same formatter as CLI)  │
                                └─► presence builder ── PresenceCommand ─┘
```

1. The watcher runs on its own thread exactly as today and sends a `SaveEvent` (parsed save + active slot, or an error) over a channel instead of printing.
2. A UI task started with `cx.spawn` awaits the channel and updates `AppState`.
3. On each update, two consumers run: the **stdout sink** (prints the line in the selected mode, so the GUI can still be piped like the CLI) and the **presence builder** (resolves Discord fields and queues a `SET_ACTIVITY`).
4. The Discord thread owns the pipe, handles reconnects and rate limits, and reports `ClientEvent`s (`Connecting`, `Connected` with the user, `Updated`, `Queued`, `Disconnected`, `Error` with code and message).

Nothing in the GUI reads the save file directly. A new save path chosen in the UI restarts the watcher with that path.

## State

```rust
struct AppState {
    save_source: SaveSource,          // Detected | SeveralProfiles | NotFound | Manual | Unreadable
    last_change: Option<SystemTime>,
    save: Option<ProcessedSave>,      // last good parse + active slot
    stale: bool,
    last_error: Option<String>,
    settings: GuiSettings,            // stdout, fonts, discord, window, manual path, selected profile
    page: Page,                       // Stdout | Discord | Settings
    discord: DiscordStatus,           // Offline | Running { pipe } | Connecting { pipe } | Connected { user, pipe } | Error { code, message }
    presence: BuiltActivity,          // last activity built from the active slot, sent or not
    presence_updated_at: Option<SystemTime>,
    presence_queued_for: Option<Duration>,
    connected_at: Option<SystemTime>,
    discord_connection_wanted: bool,  // set by Connect, cleared by Disconnect
    game_running: bool,               // from the 5 s process-list check
    app_started_at: SystemTime,
}
```

Settings (`StdoutSettings`, `FontSettings`, `DiscordSettings`, `WindowSettings`, manual save path, selected profile) persist; runtime fields do not.

## Modules

| Module | Responsibility |
|---|---|
| `src/bin/gui.rs` | Starts GPUI, opens the window, wires modules |
| `src/gui/app_state.rs` | `AppState` and its update functions |
| `src/gui/save_source.rs` | `SaveSource` states on top of the shared `save_locator::detect_saves` (manual path, profile choice); no detection code of its own ([save-path-bar.md](../ui/save-path-bar.md)) |
| `src/gui/settings.rs` | Load/save settings JSON |
| `src/gui/fonts.rs` | Bundled fonts (`register_bundled_fonts`), font choices and the fallback for an uninstalled family |
| `src/gui/pages/settings.rs` | Settings page (window behavior, fonts) |
| `src/gui/tray/` | Notification-area icon on its own thread with a hidden owner window and message loop; sends `TrayEvent::ShowWindow` / `Quit` over a channel. Win32 calls through the `windows` crate (`win32.rs`); the click and menu mapping is GPUI-free and tested (`mod.rs`) |
| `src/gui/window_visibility.rs` | Hides the main window to the tray and shows it again through its native handle (GPUI has no per-window hide on Windows) |
| `src/gui/widgets/card.rs` | Card, card title, and page header shared by the pages |
| `src/gui/workspace.rs` | Root view: layout regions, key bindings, save feed lifecycle, settings persistence (flushed on close), 2 s save-presence check (the `is_file` runs on the background executor); owns the `DiscordClient` (connects when Elden Ring starts and disconnects when it quits, or, with `connect_while_game_runs` off, whenever an Application ID is set; a 5 s game check runs on the background executor) and rebuilds the presence on every save change. Owns the tray: the window's should-close hook hides the window instead of closing when `window.close_to_tray` is on and the tray exists; tray events are read like client events. Client events are read by a blocking `recv` on the background executor and applied to `AppState` on the UI thread |
| `src/gui/presence_clock.rs` | `PresenceClock` for the activity builder: Unix ms (saturating) and today's local midnight via `chrono::Local` |
| `src/discord/detect.rs` | Is the Discord client running: lists `//./pipe/` for `discord-ipc-0…9` without connecting |
| `src/gui/game_process.rs` | Whether `eldenring.exe` runs, from a process-list snapshot only (no hook, no memory reads), and `game_connect_action`: what a game start or quit does to the connection |
| `src/gui/discord_status.rs` | `DiscordStatus` (Offline / Running) shown by the sidebar badge, status bar, and Discord page; polled every 10 s by the workspace |
| `src/gui/widgets/page.rs` | `centered_page`: the scrollable page area with a centered content column |
| `src/gui/save_presence.rs` | When to re-resolve the save: two missed checks in a row, or every tick while Not found |
| `src/gui/save_bar.rs`, `sidebar.rs`, `status_bar.rs`, `window_controls.rs` | Layout regions ([layout.md](../ui/layout.md)); window controls replace the native title bar |
| `src/gui/widgets/` | Small shared widgets (badges) |
| `src/gui/save_feed.rs` | Background thread running `watcher::watch_file_until` + `pipeline::SaveProcessor`, sending `SaveEvent`s over a channel. Dropping it asks the thread to stop without joining it (the UI thread never blocks); a process-wide lock keeps an old and a new feed from writing the temp copy at the same time |
| `src/gui/stdout_sink.rs` | Writes one entry per change to stdout; a closed pipe stops writes, not the GUI |
| `src/gui/cli_line.rs` | The equivalent `elden-watch` command line shown on the Stdout page |
| `src/gui/pages/stdout.rs`, `pages/discord.rs` | The two pages. `DiscordPage` edits `settings.discord` and emits `DiscordSettingsChanged` (workspace rebuilds the preview and saves) and `DiscordPageRequest` (Connect, Disconnect, Update presence, open the placeholder list) |
| `src/gui/pages/discord_cards.rs` | Discord page Account card and action footer |
| `src/gui/pages/discord_preview.rs` | Discord page Large/Small image, Button 1/2 and Preview cards. The page re-renders the Preview counter and the queued countdown every second through a task it holds only while the Discord page is shown and the window is not hidden in the tray |
| `src/gui/pages/discord_model.rs` | GPUI-free Discord page logic: Application ID check, account texts, lengths line, timestamp labels, custom date parsing, footer text, button availability, preview lines and counter |
| `src/gui/pages/stdout_model.rs` | GPUI-free Stdout page logic: tab index, placeholder counts, unknown alert, filter |
| `src/gui/widgets/placeholder_chip.rs` | `{key}` + value chip |
| `src/gui/theme.rs` | Tokens from [design-tokens.md](design-tokens.md) |
| `src/discord/ipc.rs` | Pipe framing (opcode + length + JSON, 64 KiB cap), handshake, READY parsing into `DiscordUser`, close codes |
| `src/discord/settings.rs` | `DiscordSettings` (every field on the Discord page) and its enums |
| `src/discord/activity.rs` | Builds the activity payload from settings + active slot (`build_activity`), with warnings and resolved lengths; `set_activity_command` |
| `src/discord/rate_limit.rs` | `UpdateWindow`: at most 5 updates per 20 s |
| `src/discord/session.rs` | One handshaken connection, strictly request/response (a synchronous pipe handle cannot be read and written from two threads) |
| `src/discord/client.rs` | The client thread: one session at a time, reconnects every 10 s while wanted, paces sends through the update window, notices Discord closing an idle pipe (zero-byte `PeekNamedPipe`) |

The Discord modules do not depend on GPUI, so a future headless RPC mode can reuse them.

## Settings storage

File: `%APPDATA%\eldenring-rpc\settings.json` (folder name `config::APP_DATA_DIR_NAME`), written atomically (write `settings.json.tmp`, then rename) by the GUI only. Edits are debounced 500 ms; an edit still waiting is written when the window closes or the app quits. Loading is per field: an invalid field (hand-edited) falls back to its own default with a stderr warning, the other fields are kept; a file that is not JSON at all gives all defaults and is left untouched. A loaded text template is flattened to one line, as typing it would be.

This is a **new write location**. Before implementation, add it to [rules.md](../rules.md) §1.5 "Allowed write locations", and add a startup guard like the temp folder one: refuse to write settings if the settings folder resolves inside `%APPDATA%\EldenRing\`.

## Threads and failure

| Failure | Behavior |
|---|---|
| Watcher error (file missing, locked) | Save file bar shows the state; watcher retries as today. |
| Parse error | Last good `save` stays on screen; status bar shows "Parse error: …"; JSON stdout mode emits the `error` event as the CLI does; text mode warns about corrupt or unparsed slots on stderr, as the CLI does. |
| Temp copy write fails | Status bar shows the I/O message as is (no "Parse error" label); the save source is not marked unreadable. |
| Paths in messages | Every path shown in the status bar or on stderr has its Steam ID folder masked (`save_locator::masked_path`); watcher errors from `notify` have their path list removed. |
| Discord not running | `Offline`; while a connection is wanted the client retries every 10 s, without waiting for the pipe listing. |
| Discord quits while the session is idle | The client's zero-byte `PeekNamedPipe` fails; Disconnected, then the retry above. |
| Discord closes the pipe | Map the close code (4000 invalid client ID, 4002 rate limited, …) to a message on the account card. |
| Discord hangs (process alive, pipe silent) | Known gap: the client thread's pipe reads block with no timeout, so Connect and Disconnect wait until Discord answers or closes the pipe; the page keeps showing Connecting or the last state meanwhile. A timeout (overlapped I/O or a watchdog that drops the handle) is deferred. |
| stdout closed (`BrokenPipe`) | Unlike the CLI, the GUI keeps running and stops writing to stdout; one line to stderr. |

All save watching, parsing, temp copies, pipe I/O, game checks, Discord detection and the 2 s presence and profile checks run off the UI thread. Known exceptions that still run on the UI thread: settings writes (small JSON files), and save detection on Detect again, Browse and profile select (directory listing and metadata only).
