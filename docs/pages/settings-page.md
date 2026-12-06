# Settings Page

App-wide preferences that are not tied to one output. Opened from the **Settings** item at the bottom of the sidebar or with `Ctrl+,`. Everything here is stored in `%APPDATA%\eldenring-rpc\settings.json` (debounced 500 ms, like the Stdout page).

## Layout

```
Settings
Stored in %APPDATA%\eldenring-rpc\settings.json.

┌ Window ──────────────────────────────────────────────────────┐
│ [x] Close to system tray                                     │
│     The close button keeps EldenRing RPC running in the …    │
└──────────────────────────────────────────────────────────────┘

┌ Fonts ───────────────────────────── [Reset to bundled fonts] ┐
│ Interface                                   [Inter        ▾] │
│ Used for all interface text.                                 │
│ ──────────────────────────────────────────────────────────── │
│ Monospace                                   [JetBrains Mono▾] │
│ Used for paths, templates, and JSON. …                       │
└──────────────────────────────────────────────────────────────┘
```

One column, max width 720 px.

## Window card

- **Close to system tray** checkbox, saved as `window.close_to_tray`, **on** by default (also for settings files written before it existed).
- On: the window close button (and Alt+F4) hides the window instead of quitting. The app keeps watching the save and updating Discord. The notification-area icon brings it back.
- Off: the close button quits, as before.
- If the tray icon could not be created, the close button always quits, so the app never hides with no way back.

## Tray icon

- Shown while the app runs, whatever the checkbox says. Tooltip: "EldenRing RPC". Icon: the generic Windows application icon for now (the app has no icon resource yet).
- Left-click or double-click: shows the window, restores it if minimized, and brings it to the front.
- Right-click menu: **Open EldenRing RPC** (default item), separator, **Quit**. Quit flushes a pending settings save and exits; Discord clears the presence when the pipe closes.
- Added again when Explorer restarts (`TaskbarCreated`); removed when the app exits.
- Launching the app again while it is hidden starts a second copy; there is no single-instance check yet.

## Fonts card

- Two searchable selects (260 px). Choices: the bundled family first (**Inter** for Interface, **JetBrains Mono** for Monospace), then every installed font family, sorted by name (`gui::fonts::font_choices`). Families starting with `.` are platform-internal and hidden.
- A choice applies to the whole window at once (`theme::apply_fonts`) and is saved as `fonts.ui_font_family` / `fonts.mono_font_family`.
- Any family can be picked for Monospace; the help text says a monospaced font keeps columns aligned.
- **Reset to bundled fonts** restores both bundled families.
- A saved family that is no longer installed falls back to the bundled one at startup (`gui::fonts::resolve_font_family`); the saved value is left as is until the user picks another.
- Settings files written before this page existed have no `fonts` key and get the bundled fonts.
