# Roadmap and Status

Last updated: 2026-12-05

## Done

- [x] Read-only real-time watcher (`notify`, folder watch, debounce, safe snapshot, retry, torn-read detection, skip when hash is unchanged).
- [x] Save path as constants (`SAVE_PATH_TEMPLATE` + `PROFILE_ID`), optional path argument.
- [x] Basic format verified against the real save: unencrypted BND4, slot offsets, MD5, ProfileSummary, gaitem table, PlayerGameData (attributes, level, runes, name).

## Save parser

Design: [superpowers/specs/2026-12-05-save-parser-design.md](superpowers/specs/2026-12-05-save-parser-design.md). Status: **Phase 1 done** (branch `feat/save-parser-phase-1`), Phases 2 and 3 not started.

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

Design: [gui/README.md](gui/README.md). Status: **design done** (2026-12-05), implementation not started.

- [x] Screen design: layout, save file bar states, Stdout page, Discord page
- [ ] Split shared code into `src/lib.rs`; GUI binary behind a `gui` feature
- [ ] Save path auto-detection (replaces `PROFILE_ID` for the GUI)
- [ ] Settings file (needs a `rules.md` update for the new write location)
- [ ] Stdout page
- [ ] Discord IPC client + Discord page

## Next (separate projects)

- Discord Rich Presence from parser data (planned as part of the GUI, see above).
- ID → name tables (items, places, bosses) from game data.
- Profile (Steam ID) selection without a hardcoded constant.
