# Roadmap and Status

Last updated: 2026-12-05

## Done

- [x] Read-only real-time watcher (`notify`, folder watch, debounce, safe snapshot, retry, torn-read detection, skip when hash is unchanged).
- [x] Save path as constants (`SAVE_PATH_TEMPLATE` + `PROFILE_ID`), optional path argument.
- [x] Basic format verified against the real save: unencrypted BND4, slot offsets, MD5, ProfileSummary, gaitem table, PlayerGameData (attributes, level, runes, name).

## In progress: save parser

Design: [superpowers/specs/2026-12-05-save-parser-design.md](superpowers/specs/2026-12-05-save-parser-design.md). Status: **awaiting approval**.

### Phase 1: header, summary, stats
- [ ] Copy to `%TEMP%\eldenring-rpc\`
- [ ] `save/` module + bounded reader
- [ ] BND4 + MD5 verification
- [ ] ProfileSummary
- [ ] Slot header + gaitem walk + PlayerGameData
- [ ] Invariant checks
- [ ] Active slot detection
- [ ] Output modes: `--output text` (template via `--format`) and `--output json` (NDJSON)

### Phase 2: equipment and inventory
- [ ] Gaitem table contents
- [ ] Equipment, spells, quick items, gestures, projectiles
- [ ] Held inventory + storage box

### Phase 3: world and progress
- [ ] Regions, horse, bloodstain, NG+, deaths, last grace
- [ ] Coordinates, weather, world time, DLC flags, Steam ID
- [ ] Event flags (raw bitfield)
- [ ] ⚠️ Confirm the format of `menu_profile_save_load` and `tutorial_data`

## Next (separate projects)

- Discord Rich Presence from parser data.
- ID → name tables (items, places, bosses) from game data.
- Profile (Steam ID) selection without a hardcoded constant.
