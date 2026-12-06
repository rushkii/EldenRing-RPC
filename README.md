# EldenRing-RPC

A Windows desktop app and command-line watcher for Elden Ring saves, written in Rust. It reads character data from `ER0000.sl2`, prints save changes as text or JSON, and provides configurable Discord Rich Presence through the GUI.

**The original save is never modified.** The app reads a snapshot, closes the file, and parses a temporary copy. It does not hook Elden Ring or read the game's memory.

## Features

- Automatically find saves under `%APPDATA%\EldenRing\` and select the most recently active Steam profile.
- Watch save changes and detect the active character, with character stats, runes, playtime, and raw map IDs.
- Output customizable text, newline-delimited JSON, or pretty-printed JSON.
- Use a native GUI with a save/profile picker, output preview, font settings, and close-to-tray support.
- Configure Discord Rich Presence with character placeholders, timestamps, images, and up to two buttons.
- Connect and disconnect Discord automatically as Elden Ring starts and quits, or control the connection manually.

## Requirements

- Windows and a PC Elden Ring `.sl2` save.
- A [Rust toolchain](https://rustup.rs/) with Cargo. The crate declares Rust **1.91** as its minimum version.
- For Rich Presence: the Discord desktop client and your own Discord Application ID.

## Quick start

Run these commands from the repository root in PowerShell.

### Desktop app

```powershell
cargo run --features gui --bin eldenring-rpc-gui
```

The app detects your save automatically. Use the save file bar to choose another profile or provide a manual path. The **Stdout** page controls text/JSON output and previews the active character's values; **Settings** controls fonts and close-to-tray behavior.

Closing the window hides it to the system tray by default. Use the tray menu's **Quit** action to exit, or disable close-to-tray in Settings.

### Command line

```powershell
# Auto-detect the most recently active profile at startup
cargo run

# Watch a specific save instead
cargo run -- "D:\path\to\ER0000.sl2"

# Show all CLI arguments without opening a save
cargo run -- --help
```

The CLI binary is named `elden-watch`. Plain `cargo build` and `cargo run` do not enable the GUI. Stop the watcher with `Ctrl+C`.

When several profiles contain saves, the CLI chooses one at startup and reports that choice on stderr. The GUI can follow the most recently active profile as it changes, or pin another profile.

## Output

```powershell
# Default text output
cargo run

# Custom text template
cargo run -- --format "{name} Lv {level} | {map} | {playtime}"

# One JSON object per save change (NDJSON)
cargo run -- --output json

# Multi-line JSON for inspection
cargo run -- --output pretty-json
```

Example default text output with illustrative character data:

```text
[slot 1] Tarnished | Lv 126 | Runes 76851 | m60_49_53_00 | 63h 48m
```

Templates include `{name}`, `{slot}`, `{level}`, `{runes}`, `{map}`, `{playtime}`, and attribute placeholders such as `{vigor}` and `{strength}`. Unknown placeholders remain literal. `--format` applies only to text mode.

Stdout carries data only; diagnostics go to stderr. Both the CLI and GUI emit save-change data to stdout. Use `json` for line-oriented consumers; `pretty-json` spans multiple lines. The `--help` command is the exception that prints usage to stdout.

See the [full placeholder list and JSON format](docs/workflow.md#9-output-exists).

## Discord Rich Presence

Rich Presence is configured in the GUI, not through CLI flags.

1. Start the Discord desktop client.
2. Create an application in the [Discord Developer Portal](https://discord.com/developers/applications) and copy its Application ID.
3. Launch the GUI, open **Discord**, and enter that ID in the **Application** card. No Discord login token is needed.
4. Set **Details** and **State**, for example `{name} · Lv {level}` and `Runes {runes} · {playtime}`. Configure timestamps, image keys, and buttons as desired; image keys refer to your application's Rich Presence assets.
5. Start Elden Ring. **Connect while Elden Ring runs** and **Update on save change** are enabled by default. Use **Connect** for a manual connection and **Update presence** to send the current configuration immediately.

The connection uses Discord's local IPC pipe. Presence values refresh from save changes, not continuous game-memory reads. The default timestamp reflects the active character's saved playtime. See the [Discord page documentation](docs/pages/discord-page.md) for field behavior and connection states.

## Save safety and local files

- The original save is opened read-only, read into memory, and closed within one scope.
- Snapshot bytes are written to `%TEMP%\eldenring-rpc\ER0000.sl2`; parsing operates on that copy, never by editing the source.
- GUI preferences are stored separately in `%APPDATA%\eldenring-rpc\settings.json`.
- Checksums and parser invariants detect corrupt or inconsistent data. A failed slot does not prevent other slots from being parsed.
- Game-running detection checks the process list only. There are no game hooks or game-memory reads.

Save files and temporary copies contain private data. Do not commit saves, fixtures, or Steam IDs. See the [project safety and privacy rules](docs/rules.md).

## Development

```powershell
# Build the CLI or the GUI
cargo build
cargo build --features gui --bin eldenring-rpc-gui

# Run tests, including GUI-feature tests
cargo test
cargo test --features gui

# Format and lint
cargo fmt
cargo clippy
cargo clippy --features gui
```

Tests that require a private save fixture skip when it is absent. Do not commit real save fixtures.

The shared library lives in `src/lib.rs`; `src/main.rs` wires the CLI, `src/bin/gui.rs` starts the GUI, and `src/gui/` contains its UI. Save watching and snapshot processing live in the top-level modules, binary parsing in `src/save/`, output formatting in `src/output/`, and Discord IPC in `src/discord/`.

Equipment/inventory parsing, expanded world/progress parsing, and readable names for raw IDs remain planned. The implemented Rich Presence editor already uses the available character data; see the [roadmap](docs/roadmap.md) for parser phases.

## Documentation

- [Documentation index](docs/README.md)
- [Program workflow and output contract](docs/workflow.md)
- [Save format specification](docs/save-format-spec.md)
- [GUI overview](docs/gui/README.md)
- [Roadmap and status](docs/roadmap.md)
