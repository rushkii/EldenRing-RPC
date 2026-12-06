# CLAUDE.md

Guidance for Claude when working in this repo. Full details live in `docs/`; this file only holds what you must know before touching the code.

## Project

Rust (crate `elden-watch`, edition 2021, dependencies: `notify 6`, `md-5`, `serde`, `serde_json`; GUI feature adds `gpui-kit =0.12.0`, `futures`, `chrono`, `raw-window-handle`, and on Windows `windows 0.62` for the tray). The program watches Elden Ring's `ER0000.sl2` in real time, parses its contents, prints one line per change to stdout (text, JSON, or pretty-printed JSON), and will be used for Discord Rich Presence.

- Code: `src/lib.rs` (library crate `elden_watch`, shared by CLI and GUI), `src/main.rs` (CLI wiring only), `src/cli.rs` (args), `src/config.rs` (file names + timing constants), `src/save_locator.rs` (finds the save under `%APPDATA%\EldenRing\<steam id>\`), `src/snapshot.rs` (safe read-only file read), `src/watcher.rs` (folder watch, debounce, change detection), `src/temp_copy.rs` (temp copy), `src/pipeline.rs` (shared temp copy + parse step), `src/app.rs` (CLI per-change handler), `src/discord/` (Discord IPC client: `detect`, `ipc`, `settings`, `activity`, `rate_limit`, `session`, `client`), `src/active_slot.rs` (current slot), `src/output/{text,json}.rs` (formatters), `src/test_scratch.rs` (test-only scratch dirs), `src/save/` (parser: `bnd4`, `summary`, `slot`, `player`, `types`, `reader`, `error`). Module table: `docs/workflow.md`.
- Status and phases: `docs/roadmap.md`.
- Program flow: `docs/workflow.md`.
- Parser design: `docs/superpowers/specs/2026-12-05-save-parser-design.md`.
- GUI (GPUI, behind the `gui` feature; Parts 1 and 2, including Discord Rich Presence, implemented): code in `src/gui/` + `src/bin/gui.rs`, bundled fonts in `assets/fonts/`; design in `docs/gui/`, `docs/ui/`, `docs/pages/`.

## Rules that must never be broken

1. **Never write to the original save** (`%APPDATA%\EldenRing\...`). Only read-only `File::open`, `fs::metadata`, and `fs::read_dir` (to find the profile folder and to list a profile folder's entries, metadata only). No `fs::copy`, rename, delete, or truncate on that file.
2. The original file is opened → read fully into memory → closed within one scope. Never store the handle.
3. Parse from the copy in `%TEMP%\eldenring-rpc\` or from a buffer. The parser takes `&[u8]`, not a path.
4. Manual experiments (Python, `xxd`) on the save are also **read-only** (`open(..., 'rb')`).
5. The parser must not panic. An unrecognized layout must become an error, not wrong data.
6. Never commit save files, fixtures, or Steam IDs.

7. **stdout carries data only** (text or JSON; `pretty-json` is multi-line). All logs, warnings, and errors go to stderr. No ANSI codes. Only exception: `--help` prints usage to stdout.

Full rules: `docs/rules.md`.

## Save format

See `docs/save-format-spec.md`. The things most often forgotten:
- Little-endian BND4, not encrypted. Slot k: data at `0x310 + k*0x280010`, size `0x280000`, with its 16-byte MD5 right before it.
- After the `0x20`-byte slot header comes a variable-size gaitem table, so every block after it **must be read sequentially**. Never hardcode absolute offsets for blocks after the gaitem table.
- Fields marked 📄 are unverified. Verify them against the real save first, then change their status to ✅ in the spec.
- Sanity invariant: `level == sum of the 8 attributes − 79`.

## Commands

```powershell
cargo build
cargo run                      # auto-detects %APPDATA%\EldenRing\<steam id>\ER0000.sl2
cargo run -- "<path .sl2>"     # another file
cargo run -- --output json     # NDJSON, one object per change
cargo run -- --output pretty-json   # same JSON, multi-line, for humans
cargo run -- --format "{name} Lv {level}"   # custom text template
cargo run -- --help            # usage on stdout, exit 0
cargo run --features gui --bin eldenring-rpc-gui   # the GUI
cargo test
cargo fmt; cargo clippy
```

## User environment

- Windows. The save is auto-detected per Steam profile folder; folders with only `.co2` files are ignored. Never write a real Steam ID into the repo (code, docs, tests, or commit messages); tests use fake IDs.
- `.sl2` only. `.co2` (Seamless Co-op) and PlayStation saves are out of scope.

## Working style

- **Code splitting:** one module per responsibility; `main.rs` only wires modules together.
- **Clear names, few comments:** descriptive variable/function names instead of comments. Comment only to explain a non-obvious *why*.
- All documentation, file names, and code comments are in English. Reply to the user in the language they write in (currently Indonesian).
- Any behavior change: update `docs/workflow.md` and/or `docs/roadmap.md` in the same change.
