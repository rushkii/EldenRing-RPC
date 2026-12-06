# GUI: Overview

Status: **Parts 1 and 2 implemented** (shell, save file bar, Stdout page, Settings page, Discord Rich Presence page with its IPC client, close to tray; `cargo run --features gui --bin eldenring-rpc-gui`). The CLI (`elden-watch`) builds without any GUI code.

The GUI is a native desktop window for EldenRing-RPC. It reuses the existing watcher and parser, shows the active character, lets the user shape the stdout line, and drives Discord Rich Presence from the save.

Design canvas (interactive mockups of every screen): <https://claude.ai/artifact/PgkpXmAnq5zRHsZZ97EFW1>

## Documents

| Document | Contents |
|---|---|
| [ui-framework.md](ui-framework.md) | Why GPUI, how it is used, companion crates |
| [architecture.md](architecture.md) | Threads, state, data flow from watcher to UI, settings storage |
| [design-tokens.md](design-tokens.md) | Colors, type, spacing, radii, and how they map to GPUI |
| [../ui/layout.md](../ui/layout.md) | Window anatomy: title bar, save file bar, sidebar, content, status bar |
| [../ui/save-path-bar.md](../ui/save-path-bar.md) | Save file auto-detection and its five states |
| [../ui/sidebar.md](../ui/sidebar.md) | Page navigation and the active character card |
| [../pages/stdout-page.md](../pages/stdout-page.md) | Template editor, placeholder reference, live preview |
| [../pages/discord-page.md](../pages/discord-page.md) | Account detection and Rich Presence editor |
| [../pages/settings-page.md](../pages/settings-page.md) | App preferences: interface and monospace fonts |

## Screens

| Screen | Purpose |
|---|---|
| Stdout | Pick the output mode (Text / JSON / Pretty JSON), edit the text template, browse placeholders, see the resolved line and the matching CLI command. |
| Discord | See the Discord account detected over local IPC, edit the presence (fields modelled on CustomRP), preview it, connect / disconnect / update. |
| Settings | Choose the interface and monospace fonts (bundled Inter / JetBrains Mono, or any installed font). |
| States board | Every state of the save file bar and the Discord account card, for implementation reference. |

## Principles

1. **The save safety rules do not change.** The GUI never opens the save for anything but a read-only snapshot, exactly as the CLI does ([rules.md](../rules.md#1-save-file-safety-mandatory-no-exceptions)). A file picker only returns a path; it never opens the file for writing.
2. **One source of truth for placeholders.** The Stdout and Discord pages use the same `{key}` placeholders as `--format`; the GUI reads the list from the text formatter, it never keeps its own copy.
3. **Everything auto-detects, everything can be overridden.** Save path, Steam profile, and Discord account are detected on start; the user only acts when detection fails.
4. **shadcn-svelte look.** Same theme as the kiizuha.dev web projects: `mira` style, `zinc` base, blue primary, Lucide icons, Inter, dark mode. Text contrast at least 4.5:1. See [design-tokens.md](design-tokens.md).

## Scope

In scope: Windows (the only platform the save path detection targets), `.sl2` saves, one window, two pages.

Out of scope: `.co2` (Seamless Co-op) and console saves, save editing of any kind, autostart (possible later). The tray icon exists only to keep the app running while its window is hidden ([settings-page.md](../pages/settings-page.md#tray-icon)), localization.
