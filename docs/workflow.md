# Program Workflow

What happens while `safe-watch` runs. Parts that **exist** and parts that are **planned** are marked.

## Overview

```
            ┌──────────────────────────────────────────────┐
            │ %APPDATA%\EldenRing\<PROFILE_ID>\ER0000.sl2  │  ← READ ONLY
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
                        │ write buffer to                      │   planned
                        │ %TEMP%\eldenring-rpc\ER0000.sl2      │
                        └──────────┬───────────────────────────┘
                                   ▼
                        ┌─────────────────────┐
                        │ SaveFile::parse     │   planned
                        │ (from temp copy)    │
                        └──────────┬──────────┘
                                   ▼
                        ┌─────────────────────┐
                        │ pick active slot    │   planned
                        └──────────┬──────────┘
                                   ▼
                        ┌─────────────────────┐
                        │ on_change(&SaveFile)│   now: prints size + hash
                        │  → stdout text/json │   consumers: GUI, RPC
                        └─────────────────────┘
```

## Step by step

### 1. Resolve the save path (exists)

- No argument: `SAVE_PATH_TEMPLATE` (`%APPDATA%/EldenRing/{chooseProfileId}/ER0000.sl2`) is expanded by `default_save_path()`. `%APPDATA%` comes from the environment, `{chooseProfileId}` from `PROFILE_ID`.
- With an argument: the given path is used as-is (for testing).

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

### 6. Temporary copy (planned)

The snapshot buffer is written to `%TEMP%\eldenring-rpc\ER0000.sl2`, a single file that is always overwritten. The copy is made from the buffer, **not** with `fs::copy`, so the original file is never opened a second time.

### 7. Parsing (planned)

`SaveFile::parse(&[u8])` works only on bytes and never touches the filesystem. Order:
1. BND4 header + entry table.
2. Verify the MD5 of every active slot and of USER_DATA_10.
3. ProfileSummary.
4. Each active slot: header → walk the gaitem table → sequential blocks (see [save-format-spec.md](save-format-spec.md)).
5. Check invariants (`level == sum of attributes − 79`, slot name/level matches ProfileSummary).

An error in one slot does not fail the other slots. A parse error does not stop the watcher.

### 8. Currently played slot (planned)

Each slot's bytes are compared with the previous snapshot; the slot that changed is treated as the one being played. On the first read, the slot with the highest play time is used.

### 9. Output (planned)

stdout is a data transport for other applications. `--output text` (default) prints one line per change from a template (`--format`, unknown placeholders kept as-is). `--output json` prints one NDJSON object per change with `schema_version`. Logs always go to stderr. See the design doc for the exact shapes.

## Modules

| Module | Responsibility |
|---|---|
| `src/main.rs` | Resolves the save path and wires modules together |
| `src/config.rs` | Save path template, profile ID, timing constants |
| `src/snapshot.rs` | `read_stable` (read-only, torn-read check, retry) and `content_hash` |
| `src/watcher.rs` | Folder watch, event filtering, debounce, skip-if-unchanged |
| `src/save/` | Parser (planned) |

## Key constants (`src/config.rs`)

| Constant | Value | Purpose |
|---|---|---|
| `SAVE_PATH_TEMPLATE` | `%APPDATA%/EldenRing/{chooseProfileId}/ER0000.sl2` | save location template |
| `PROFILE_ID` | `<steam-id>` | Steam ID folder in use |
| `DEBOUNCE` | 300 ms | quiet time before reading |
| `MAX_RETRIES` | 8 | read attempts per change |
| `RETRY_DELAY` | 100 ms | base retry delay (grows linearly) |
