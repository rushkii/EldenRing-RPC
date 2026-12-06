# Settings Page

App-wide preferences that are not tied to one output. Opened from the **Settings** item at the bottom of the sidebar or with `Ctrl+,`. Everything here is stored in `%APPDATA%\eldenring-rpc\settings.json` (debounced 500 ms, like the Stdout page).

## Layout

```
Settings
Stored in %APPDATA%\eldenring-rpc\settings.json.

┌ Fonts ───────────────────────────── [Reset to bundled fonts] ┐
│ Interface                                   [Inter        ▾] │
│ Used for all interface text.                                 │
│ ──────────────────────────────────────────────────────────── │
│ Monospace                                   [JetBrains Mono▾] │
│ Used for paths, templates, and JSON. …                       │
└──────────────────────────────────────────────────────────────┘
```

One column, max width 720 px.

## Fonts card

- Two searchable selects (260 px). Choices: the bundled family first (**Inter** for Interface, **JetBrains Mono** for Monospace), then every installed font family, sorted by name (`gui::fonts::font_choices`). Families starting with `.` are platform-internal and hidden.
- A choice applies to the whole window at once (`theme::apply_fonts`) and is saved as `fonts.ui_font_family` / `fonts.mono_font_family`.
- Any family can be picked for Monospace; the help text says a monospaced font keeps columns aligned.
- **Reset to bundled fonts** restores both bundled families.
- A saved family that is no longer installed falls back to the bundled one at startup (`gui::fonts::resolve_font_family`); the saved value is left as is until the user picks another.
- Settings files written before this page existed have no `fonts` key and get the bundled fonts.
