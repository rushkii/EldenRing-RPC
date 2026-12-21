# Program Workflow

What happens while `elden-watch` runs. Parts that **exist** and parts that are **planned** are marked. Everything in the diagram exists as of Phase 1.

## Overview

```
            ┌──────────────────────────────────────────────┐
            │ %APPDATA%\EldenRing\<steam id>\ER0000.sl2   │  ← READ ONLY
            └──────────────────────┬───────────────────────┘
                                   │ Create/Modify event (notify, folder watch)
                                   ▼
                        ┌─────────────────────┐
                        │ debounce 300 ms     │   exists
                        └──────────┬──────────┘
                                   ▼
                        ┌─────────────────────┐
                        │ read_stable         │   exists
                        │  open → read → close│
                        │  torn-read check    │
                        │  retry + backoff    │
                        └──────────┬──────────┘
                                   ▼
                        ┌─────────────────────┐
                        │ same content hash?  │── yes ──► stop
                        └──────────┬──────────┘   exists
                                   │ no
                                   ▼
                        ┌──────────────────────────────────────┐
                        │ write buffer to                      │   exists
                        │ %TEMP%\eldenring-rpc\ER0000.sl2      │
                        └──────────┬───────────────────────────┘
                                   ▼
                        ┌─────────────────────┐
                        │ SaveFile::parse     │   exists
                        │ (from temp copy)    │
                        └──────────┬──────────┘
                                   ▼
                        ┌─────────────────────┐
                        │ pick active slot    │   exists
                        └──────────┬──────────┘
                                   ▼
                        ┌─────────────────────┐
                        │ stdout: text line   │   exists
                        │ or JSON line        │   consumers: GUI, RPC
                        │ (logs → stderr)     │
                        └─────────────────────┘
```

## Step by step

### 1. Resolve the save path (exists)

- No argument: `save_locator::detect_saves()` lists `%APPDATA%\EldenRing\`, keeps the 17-digit Steam ID folders that contain `ER0000.sl2` (folders with only `.co2` are skipped), and returns every such profile, most recently active first (`DetectedSaves`, never empty). A profile's activity time is the newest modification time of its folder or any file in it (`ER0000.sl2`, `.bak`, `steam_autocloud.vdf`, `.co2`, …), so the account being played comes first even when its `.sl2` is not the newest file. The CLI uses `most_active()` once at start; with more than one profile it prints a warning on stderr. Failures are a typed `LocateError` (`AppDataNotSet`, `CannotListSaveRoot`, `NoSaveFound`), printed as `error: ...` on stderr with exit code **1**; the message asks for a path argument. Detection only lists folders and reads metadata; it never opens a save. The GUI reuses the same function for its profile picker.
- With an argument: the given path is used as-is (for testing).
- Before watching, the program refuses to start (stderr `error: ...`, exit code **2**) if the temp copy folder (`%TEMP%\eldenring-rpc\`) would lie inside the save file's folder, so the copy can never land next to the original. Paths are compared after canonicalization (`temp_copy::is_inside`); a path that does not exist yet is resolved through its deepest existing ancestor, or compared as given.

### 2. Watch the folder, not the file (exists)

The watcher is attached to the save **folder**. The game may write a temp file and rename it over the original, and a watch on the file itself would be lost after that rename. Only `Create`/`Modify` events for the same file name are processed. `Access` events are ignored so our own reads don't retrigger the watcher.

### 3. Debounce (exists)

The game writes the file in several steps while saving. The program waits until no event has arrived for `DEBOUNCE` (300 ms) before reading.

### 4. Safe snapshot (exists)

`snapshot::read_stable` → `read_once`:
1. Take a fingerprint (size, mtime) before reading.
2. Open the file **read-only**, read it fully into memory, and close the handle at the end of the block.
3. Take the fingerprint again. If it changed, or the bytes read ≠ size, the read is "torn" and is retried.
4. Errors (sharing violation, file briefly missing) are retried up to `MAX_RETRIES` times with a delay of `RETRY_DELAY × attempt`.

### 5. Skip if unchanged (exists)

The buffer hash is compared with the last hash. If they match, nothing else happens.

### 6. Temporary copy (exists)

`temp_copy::write_temp_copy` writes the snapshot buffer to `%TEMP%\eldenring-rpc\ER0000.sl2`, a single file that is always overwritten. The copy is made from the buffer, **not** with `fs::copy`, so the original file is never opened a second time. The copy is read back and parsed. If the copy cannot be written or read, the error goes to stderr and the change is skipped; in both JSON modes an `error` event with the same message is also written to stdout.

### 7. Parsing (exists)

`SaveFile::parse(&[u8])` works only on bytes and never touches the filesystem. Order:
1. BND4 header check (file size, magic, entry count) and MD5 of USER_DATA_10. A failure here is a whole-file error.
2. ProfileSummary (active slot flags + per-slot name, level, play time).
3. Each active slot, independently: MD5 check (mismatch = `corrupt`), header, gaitem table walk, PlayerGameData (see [save-format-spec.md](save-format-spec.md)).
4. Invariants: `level == sum of attributes − 79`, and slot name/level match ProfileSummary. A violation = `failed`.

Each slot ends in one of four states: `parsed`, `empty`, `corrupt`, `failed`. An error in one slot does not fail the other slots. A parse error does not stop the watcher. Slot versions other than 251/262 are still attempted, with a warning on stderr.

### 8. Currently played slot (exists)

`ActiveSlotTracker` hashes each slot's bytes and compares them with the previous snapshot. Selection order:
1. The lowest parsed slot whose data changed is the one being played.
2. Otherwise (no slot changed, e.g. the game rewrote only USER_DATA_10 after a settings change), the previously detected slot, as long as it is still `parsed`.
3. Otherwise (first read, or the previous slot is no longer `parsed`), the parsed slot with the highest play time.
4. No parsed slot = no active slot.

The result is remembered as the previously detected slot for the next change.

### 9. Output (exists)

`SaveChangeHandler` (`app.rs`) emits exactly one object (one line in `text` and `json`, several lines in `pretty-json`) to stdout per change. stdout is a data transport for other applications; logs and warnings always go to stderr, and no ANSI codes are emitted.

CLI:

```
elden-watch [--output text|json|pretty-json] [--format "<template>"] [<save path>]
elden-watch --help
```

| Argument | Meaning |
|---|---|
| `--output text` | Default. One formatted line per change. |
| `--output json` | One JSON object per change (NDJSON). |
| `--output pretty-json` | Same payload as `json`, pretty-printed (2-space indent) over multiple lines, for humans and debugging. |
| `--format "<template>"` | Template for text mode (ignored in both JSON modes). |
| `<save path>` | Optional positional path to an `.sl2`; default is the path from `config.rs`. |
| `-h`, `--help` | Prints usage to stdout and exits with code 0. |

Invalid arguments (unknown flag, unknown output mode, missing flag value, extra positional) print `error: ...` to stderr and exit with code **2**.

If stdout is closed (the consumer exited, `BrokenPipe`), the program prints one line to stderr and exits with code **0**. Other stdout write errors are reported on stderr and the watcher keeps running.

#### Text mode

Default template: `[slot {slot}] {name} | Lv {level} | Runes {runes} | {map} | {playtime}`, for example:

```
[slot 1] Kiizuha | Lv 126 | Runes 76851 | m60_49_53_00 | 63h 48m
```

- `{key}` is replaced with the active slot's value. Unknown keys and malformed braces are printed as-is.
- Control characters inside values (e.g. a newline in a name) are replaced with `?`, so each change stays one line.
- No active character: the line `no active character`.
- Corrupt or failed slots produce a `warning:` line on stderr.

Placeholder keys:

| Group | Keys |
|---|---|
| Identity | `slot`, `name`, `level`, `version` |
| Progress | `runes`, `runes_memory`, `map` (e.g. `m60_49_53_00`), `region` (e.g. `Caelid`), `area` (e.g. `West Radahn Arena`), `place` (e.g. `Caelid - West Radahn Arena`), `playtime` (`{h}h {m}m`) |
| Attributes | `vigor`, `mind`, `endurance`, `strength`, `dexterity`, `intelligence`, `faith`, `arcane` |
| Gauges | `hp`, `hp_max`, `hp_base_max`, `fp`, `fp_max`, `fp_base_max`, `stamina`, `stamina_max`, `stamina_base_max` |
| Status buildup | `buildup_poison`, `buildup_rot`, `buildup_bleed`, `buildup_death`, `buildup_frost`, `buildup_sleep`, `buildup_madness` |
| Character | `chr_type`, `body_type`, `archetype`, `voice_type`, `starting_gift` |
| Misc | `memory_stones`, `extra_talisman_slots`, `summon_spirit_level`, `total_summons`, `coop_successes`, `invasion_successes`, `invaders_killed`, `scadutree_blessing`, `revered_spirit_ash_blessing`, `great_rune_active`, `max_crimson_flasks`, `max_cerulean_flasks` |

`region`, `area` and `place` come from [elden-ring-map-ids.md](elden-ring-map-ids.md) (`src/place_names.rs`): `region` is the text before the first ` - `, `area` the text after it up to the first `;` (both are the text before the first `;` when it has no ` - `), `place` the full name. With no name, an unnamed open-world tile borrows the name of the larger tile that contains it; otherwise `Realm of Shadow` for any `m61` (DLC map) ID or `The Lands Between` for the rest.

#### JSON mode

One line per change, no embedded newlines. Shape (abbreviated, real values from the test fixture):

```json
{"schema_version":1,"event":"save_changed","active_slot":1,"save":{"summary":{"active_slots":[true,true,false,false,false,false,false,false,false,false],"entries":[{"slot_index":0,"name":"Kiizuha","level":32,...},{"slot_index":1,"name":"Kiizuha","level":126,...}]},"slots":[{"state":"parsed","slot_index":0,...},{"state":"parsed","slot_index":1,"version":262,"map_id":"m60_49_53_00","place":"Mountaintops of the Giants - West Zamor Ruins, Grand Lift of Rold","region":"Mountaintops of the Giants","area":"West Zamor Ruins, Grand Lift of Rold","play_time_ms":...,"stats":{"name":"Kiizuha","level":126,"runes":76851,"attributes":{"vigor":50,...},...}},{"state":"empty"},...]}}
```

- `schema_version`: bumped on incompatible shape changes (currently 1).
- `event`: `save_changed` or `error`.
- `active_slot`: slot index, or `null` when no slot is parsed.
- `save.summary`: `active_slots` (10 booleans) and `entries` (one per active slot).
- `save.slots`: always 10 entries; each has `state`:
  - `parsed`: slot fields (`slot_index`, `version`, `map_id`, `place`, `region`, `area`, `play_time_ms`, `stats`).
  - `empty`: nothing else.
  - `corrupt`: MD5 mismatch, nothing else.
  - `failed`: `block`, `offset`, `message`.
- Error event, emitted only in JSON modes when the whole file cannot be parsed (wrong size, bad magic, USER_DATA_10 checksum): `{"schema_version":1,"event":"error","message":"BND4 at offset 0x0: bad magic"}`, or when the temp copy cannot be written or read (`"message":"could not write temp copy: ..."`).

#### Pretty JSON mode

`--output pretty-json` emits the same schema (`schema_version` 1) as `json`, formatted with serde_json's 2-space indent over multiple lines. Each object is followed by one newline and flushed. Because objects span lines, stream consumers must use a streaming JSON parser, not line splitting. Use `json` for machine consumers and `pretty-json` for humans and debugging. Errors behave as in `json` mode (error event on stdout, message on stderr).

## Modules

| Module | Responsibility |
|---|---|
| `src/lib.rs` | Library crate `elden_watch`: declares the shared modules below, used by the CLI binary and the GUI |
| `src/main.rs` | CLI binary: parses CLI args, resolves the save path, wires library modules together |
| `src/cli.rs` | `parse_args`: `--output`, `--format`, `--help`/`-h`, positional save path; `USAGE` text |
| `src/config.rs` | Save folder and file names, timing constants, temp dir name |
| `src/save_locator.rs` | `detect_saves`: every Steam ID folder under `%APPDATA%\EldenRing\` holding an `ER0000.sl2`, most recently active first (folder or any file in it); typed `LocateError`; `masked_path` shows a Steam ID folder as its first 8 digits + `•` (used in the watcher log and the GUI). Shared by CLI and GUI |
| `src/snapshot.rs` | `read_stable` (read-only, torn-read check, retry) and `content_hash` |
| `src/watcher.rs` | Folder watch, event filtering, debounce, skip-if-unchanged; `watch_file_until` stops within `STOP_POLL_INTERVAL` when asked (GUI path switch) |
| `src/temp_copy.rs` | Writes the snapshot buffer to `%TEMP%\eldenring-rpc\ER0000.sl2`; `check_watchable` / `is_inside` guard against a copy folder inside the save folder (shared by CLI and GUI) |
| `src/pipeline.rs` | `SaveProcessor::process`: temp copy, re-read, parse, active slot → `ProcessedSave` or `PipelineError` (kind `TempCopy` or `Parse`); shared by CLI and GUI |
| `src/app.rs` | `format_entry` / `error_entry` / `emit_line`; `SaveChangeHandler`: temp copy, parse, active slot, format, emit one stdout entry per change (one line in `text`/`json`, one multi-line object in `pretty-json`); returns `HandleOutcome::StdoutClosed` on `BrokenPipe` |
| `src/place_names.rs` | `place_name(MapId) -> PlaceName { place, region, area }` from `docs/elden-ring-map-ids.md` (compiled in, parsed once); larger-tile and `Realm of Shadow` / `The Lands Between` fallbacks |
| `src/active_slot.rs` | `ActiveSlotTracker`: changed slot, else last detected slot, else most play time |
| `src/output/mod.rs` | Declares the output formatters and `OutputMode` (`text`, `json`, `pretty-json`) |
| `src/output/text.rs` | Default template, `PLACEHOLDER_GROUPS` catalogue, `template_segments` (literal / resolved / unknown), `render_template`, `text_line` |
| `src/output/json.rs` | `save_changed` and `error` events (`JsonStyle::Compact` NDJSON or `Pretty`), `JSON_SCHEMA_VERSION` |
| `src/save/mod.rs` | `SaveFile::parse`, `SlotState`, per-slot checksum and summary cross-check |
| `src/save/bnd4.rs` | Container validation, slot/USER_DATA_10 offsets, MD5 checks |
| `src/save/summary.rs` | ProfileSummary parser |
| `src/save/slot.rs` | Slot header, gaitem table walk, level invariant |
| `src/save/player.rs` | PlayerGameData parser (`PlayerStats`) |
| `src/save/types.rs` | `MapId`, `Gauge`, `Attributes`, `StatusBuildup` |
| `src/save/reader.rs` | Bounded little-endian `SaveReader` (never panics) |
| `src/save/error.rs` | `ParseError` (block, offset, kind) |
| `src/test_scratch.rs` | Tests only: `ScratchDir`, a per-test folder under `%TEMP%\eldenring-rpc\tests\`, removed on drop |

## Key constants (`src/config.rs`)

| Constant | Value | Purpose |
|---|---|---|
| `SAVE_FOLDER_NAME` | `EldenRing` | folder under `%APPDATA%` holding one folder per Steam profile |
| `SAVE_FILE_NAME` | `ER0000.sl2` | save file name inside a profile folder |
| `DEBOUNCE` | 300 ms | quiet time before reading |
| `MAX_RETRIES` | 8 | read attempts per change |
| `RETRY_DELAY` | 100 ms | base retry delay (grows linearly) |
| `STOP_POLL_INTERVAL` | 200 ms | how often a stoppable watch checks its stop flag |
| `TEMP_COPY_DIR_NAME` | `eldenring-rpc` | folder under `%TEMP%` for the copy |
