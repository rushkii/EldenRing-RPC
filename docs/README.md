# EldenRing-RPC: Documentation

A Rust program that watches the Elden Ring save (`ER0000.sl2`) in real time, parses its contents **without ever writing to the original file**, and will later show the player's status through Discord Rich Presence.

## Documents

| Document | Contents |
|---|---|
| [roadmap.md](roadmap.md) | Project status: what is done, in progress, and next |
| [workflow.md](workflow.md) | Program flow from file event to output, plus key constants |
| [rules.md](rules.md) | Mandatory rules: save safety, robustness, code conventions, testing, privacy |
| [save-format-spec.md](save-format-spec.md) | Binary layout of `.sl2` with the verification status of each field |
| [elden-ring-map-ids.md](elden-ring-map-ids.md) | Map ID (`mAA_BB_CC_DD`) → place name table |
| [superpowers/specs/](superpowers/specs/) | Feature design documents |
| [gui/](gui/README.md) | Desktop GUI (GPUI) design: framework, architecture, design tokens |
| [ui/](ui/layout.md) | GUI layout regions: [layout](ui/layout.md), [save file bar](ui/save-path-bar.md), [sidebar](ui/sidebar.md) |
| [pages/](pages/stdout-page.md) | GUI pages: [Stdout](pages/stdout-page.md), [Discord](pages/discord-page.md) |

## Running

```powershell
cargo run
```

Without arguments, the program finds `%APPDATA%\EldenRing\<steam id>\ER0000.sl2` on its own (the most recently active one if several Steam profiles have a save: the newest modification time of the profile folder or any file in it). For another file:

```powershell
cargo run -- "D:\path\to\ER0000.sl2"
```

Output goes to stdout, one line per save change; logs go to stderr. Text mode (default):

```powershell
cargo run
cargo run -- --format "{name} Lv {level} @ {map}"
cargo run -- --format "{name} in {region} - {area}"
```

```
[slot 1] Kiizuha | Lv 126 | Runes 76851 | m60_49_53_00 | 63h 48m
```

JSON mode (NDJSON, one object per change):

```powershell
cargo run -- --output json "D:\path\to\ER0000.sl2"
```

Pretty-printed, multi-line JSON for humans (use a streaming JSON parser for consumers; prefer `json` for machines):

```powershell
cargo run -- --output pretty-json "D:\path\to\ER0000.sl2"
```

Flags, placeholders, and the JSON shape: [workflow.md](workflow.md#9-output-exists); `cargo run -- --help` prints usage. Bad arguments exit with code 2.

### GUI

```powershell
cargo run --features gui --bin eldenring-rpc-gui
```

The GUI is behind the `gui` feature, so plain `cargo build` / `cargo run` still build only the CLI. It finds the save the same way, prints the same entries to stdout (pipe it like the CLI), and stores its settings in `%APPDATA%\eldenring-rpc\settings.json`. Design and status: [gui/README.md](gui/README.md).

## Core principle

**The original save is only ever read.** See [rules.md](rules.md#1-save-file-safety-mandatory-no-exceptions).
