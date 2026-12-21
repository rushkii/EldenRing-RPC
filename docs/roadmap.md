# Roadmap and Status

Last updated: 2026-12-21

## Done

- [x] Read-only real-time watcher (`notify`, folder watch, debounce, safe snapshot, retry, torn-read detection, skip when hash is unchanged).
- [x] Save path auto-detection (the most recently active Steam profile folder holding an `ER0000.sl2`), optional path argument.
- [x] Basic format verified against the real save: unencrypted BND4, slot offsets, MD5, ProfileSummary, gaitem table, PlayerGameData (attributes, level, runes, name).

## Save parser

Design: [superpowers/specs/2026-12-05-save-parser-design.md](superpowers/specs/2026-12-05-save-parser-design.md). Status: **Phase 1 done** (merged into `main`), Phases 2 and 3 not started.

### Phase 1: header, summary, stats
- [x] Copy to `%TEMP%\eldenring-rpc\`
- [x] `save/` module + bounded reader
- [x] BND4 + MD5 verification
- [x] ProfileSummary
- [x] Slot header + gaitem walk + PlayerGameData
- [x] Invariant checks
- [x] Active slot detection
- [x] Output modes: `--output text` (template via `--format`) and `--output json` (NDJSON)

### Phase 2: equipment and inventory
- [ ] Gaitem table contents
- [ ] Equipment, spells, quick items, gestures, projectiles
- [ ] Held inventory + storage box

### Phase 3: world and progress
- [ ] Regions, horse, bloodstain, NG+, deaths, last grace
- [ ] Coordinates, weather, world time, DLC flags, Steam ID
- [ ] Event flags (raw bitfield)
- [ ] ⚠️ Confirm the format of `menu_profile_save_load` and `tutorial_data`

## GUI (GPUI)

Design: [gui/README.md](gui/README.md). Status: **done** (Part 1: shell, save file bar, Stdout and Settings pages; Part 2: Discord Rich Presence).

- [x] Screen design: layout, save file bar states, Stdout page, Discord page
- [x] Split shared code into `src/lib.rs`; GUI binary behind a `gui` feature
- [x] Window shell (sidebar, custom window controls, status bar)
- [x] Save file bar on top of `save_locator` (profile picker, manual path, states)
- [x] Settings file (`%APPDATA%\eldenring-rpc\settings.json`, see `rules.md` §1.5)
- [x] Stdout page
- [x] Bundled fonts (Inter, JetBrains Mono) + Settings page to choose installed fonts
- [x] Discord client detection (named pipe listing; badge Running / Offline)
- [x] Follow the active Steam profile (newest time of the profile folder or any file in it), live in the GUI; Profile 1 follows, others pin
- [x] Connect while Elden Ring runs (process-list check every 5 s, no hook or memory reads); the client retries without waiting for the pipe listing and notices Discord quitting through the pipe itself
- [x] Close to system tray (Settings checkbox, on by default; tray icon with Open / Quit)
- [x] Discord IPC client + Discord page (IPC client, connection states, rate limit, and the full page: Application, Text, Timestamp, Large/Small image, Buttons, Account, Preview, actions); live-checked against the Discord client
- [x] Place names from the map list ([elden-ring-map-ids.md](elden-ring-map-ids.md)): `{region}`, `{area}`, `{place}` placeholders and JSON fields
- [ ] Discord avatar image (needs an HTTP client; the Account card shows the initial letter)

## Next (separate projects)

- ID → name tables (items, bosses) from game data. Map IDs already have names from [elden-ring-map-ids.md](elden-ring-map-ids.md).
