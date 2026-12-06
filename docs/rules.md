# Project Rules

These rules apply to every code change, including changes made by AI.

## 1. Save file safety (mandatory, no exceptions)

1. **The original save is never written.** Opening any file under `%APPDATA%\EldenRing\` in write, append, truncate, rename, or delete mode is forbidden. The only allowed access is `File::open` (read-only), `fs::metadata`, and `fs::read_dir` (listing profile folders to find the save, and listing a profile folder's entries to see when it was last active; metadata only, no entry is opened).
2. **Keep handles as short-lived as possible.** The original file is opened, read fully into memory, and closed immediately within one scope. Handles must not be stored in a struct or passed across functions.
3. **No `fs::copy` from the original file.** The temp copy is made from the `snapshot::read_stable` buffer.
4. **Parse only from the copy or a buffer.** The parser takes `&[u8]` and knows nothing about paths.
5. **Allowed write locations** are only `%TEMP%\eldenring-rpc\`, the project's build/test folders, and (GUI only) `%APPDATA%\eldenring-rpc\settings.json`. Tests write only under `%TEMP%\eldenring-rpc\tests\` (via `test_scratch::ScratchDir`). The program refuses to start if the temp copy folder would be inside the save folder. Settings are written atomically (`settings.json.tmp`, then rename) by `gui::settings::save_settings`, which refuses to write when the settings folder resolves inside `%APPDATA%\EldenRing\`.
6. **No save-editing features** in this project: no checksum rewriting, no "fix", no "restore".
7. **Manual experiments** on the save (Python scripts, hex dumps) must be read-only: `open(path, 'rb')`, `xxd`, and similar.

## 2. Robustness

1. The parser **must not panic** on any input. All reads go through a bounded reader that returns `Result`.
2. Parse errors are reported (slot, block name, offset), and the watcher keeps running.
3. An error in one slot does not fail the other slots.
4. An unrecognized layout must produce an **error**, not wrong data. Use invariants (`level == sum of attributes − 79`, agreement with ProfileSummary) to detect it.
5. Slot versions outside those already verified (currently 251, 262) are still attempted, with a warning.

## 3. Code conventions

- Rust edition 2021. Run `cargo fmt` and `cargo clippy` before finishing.
- **Code splitting:** one module per responsibility. `main.rs` only wires modules together. When a file grows a second responsibility, split it into its own module.
- **Clear names over comments:** variables, functions, and types must explain themselves (`save_bytes`, `last_content_hash`, `wait_until_quiet`), never single letters or vague names (`buf`, `h`, `tx`, `data`).
- **Comment only when necessary:** explain *why* something non-obvious is done (e.g. why the folder is watched instead of the file). Never comment *what* the code already says. No section-divider or restating doc comments.
- Parse without extra crates: use `u32::from_le_bytes` and friends through the `reader` module. Add a dependency only with a clear reason.
- Current dependencies and why:
  - `notify`: folder watching.
  - `md-5`: slot and profile checksum verification.
  - `serde` + `serde_json`: JSON output (`--output json`, `--output pretty-json`) and the GUI settings file.
  - GUI only, behind the `gui` feature (the CLI build does not compile them):
    - `gpui-kit` (pinned `=0.12.0`): GPUI plus `gpui-component` widgets and icon assets; the pin keeps the pre-1.0 GPUI API from shifting under us.
    - `futures`: the unbounded channel from the watcher thread to the UI, and `StreamExt` to read it.
    - `chrono`: local wall-clock time for "last change HH:MM:SS" in the status bar.
  - Binary parsing uses no crate (no `binrw`/`byteorder`).
- Every offset/size is a named constant or has a comment referencing [save-format-spec.md](save-format-spec.md). No unexplained magic numbers.
- Fields that are not understood yet are kept as raw bytes (`Vec<u8>` / `[u8; N]`), never guessed.
- Code comments, documentation, and file names are in English.

## 4. Output streams

- **stdout carries data only**: text lines or JSON objects (one line each; multi-line with `pretty-json`), one per save change, flushed immediately.
- The one exception: `--help`/`-h` prints usage to stdout (convention) and exits 0 without watching.
- When stdout is closed (`BrokenPipe`), the program logs one line to stderr and exits 0.
- **All logs go to stderr**: "watching...", warnings (corrupt slot, unverified version), errors, retries.
- **No ANSI escape codes** on either stream. Any coloring comes from the host console.

## 5. Format specification

- Every field the parser uses has a status in [save-format-spec.md](save-format-spec.md): ✅ verified or 📄 from reference.
- When a field is verified against a real save, change its status to ✅ and note the slot version.
- When a finding differs from the reference, update the specification in the same change.

## 6. Testing

- Unit tests use small hand-built buffers and do not depend on files on disk.
- Integration tests use a **copy** of the save in `tests/fixtures/` (not committed, listed in `.gitignore`). Tests are skipped when the file is missing.
- There must be a test proving the source file is unchanged (hash + mtime before and after one snapshot → copy → parse cycle).
- Reference values from the user's save (2026-12-05): slot 0 "Kiizuha" level 32, attributes 23/14/10/18/13/10/14/9; slot 1 "Kiizuha" level 126, attributes 50/23/25/30/33/9/25/10.

## 7. Privacy

- Save files, Steam IDs, and fixtures are **not committed**. The save is found by `save_locator` at run time; tests use fake 17-digit IDs.
- Save data is not sent to any external service, except through the Discord RPC feature built for that purpose.
- The Discord user id read from the IPC handshake is never shown, printed, or logged (`DiscordUser`'s `Debug` hides it). The Application ID lives only in the user's settings file; never write a real one into the repo, tests, or commit messages (tests use `100000000000000001`).
- Game detection reads only the process list; the app never opens the game process, hooks it, or reads its memory.

## 8. Scope

- PC `.sl2` saves only. `.co2` (Seamless Co-op) and PlayStation (`memory.dat`) are not supported.
- Mapping IDs to names (items, places, bosses) is a separate project.
