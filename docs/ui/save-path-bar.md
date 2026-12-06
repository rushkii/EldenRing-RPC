# Save File Bar

The bar at the top of every page. It finds `ER0000.sl2` on its own, and lets the user pick a file only when that fails.

## Controls

| Control | Behavior |
|---|---|
| Label "SAVE FILE" | Labels the path field. |
| Path field | Read-only, mono, shows the full path with the Steam ID folder masked (`76561198•••••••••`). Becomes an editable input in the Not found state. A dot and a badge at the right show the state. |
| Profile select | Shown only when more than one profile folder holds an `ER0000.sl2`. Options are labelled "Profile 1 (last played)", "Profile 2", … never the raw Steam ID. |
| Browse… | Opens the system file picker filtered to `*.sl2`. The picker only returns a path; the file is then read through the normal read-only snapshot. |
| Detect again (icon button) | Re-runs detection and drops a manual path. |

The Steam ID is masked everywhere in the UI and never written to logs or stdout ([rules.md §7](../rules.md)).

## Detection

Runs on start, on "Detect again", when the current file disappears, and every 2 s while in **Not found** (so a save the game creates later is picked up without a click). The watcher only sees writes, so presence is polled every 2 s (`gui::save_presence::PresenceCheck`); the file must be missing on **two checks in a row** before detection re-runs, because the game may replace the save by delete + rename.

1. Expand `%APPDATA%\EldenRing\`. Missing folder → **Not found**.
2. List its child folders whose name is a 17-digit Steam ID.
3. Keep those that contain `ER0000.sl2`. Folders with only `.co2` files are ignored (Seamless Co-op is out of scope).
4. None → **Not found**. One → **Detected**. Several → **Several profiles**, preselecting the one with the newest `ER0000.sl2` modification time.
5. A path the user chose before (stored in settings) wins over detection while the file still exists → **Manual**.

Detection uses only directory listing and `fs::metadata`; it never opens the save. Steps 1–4 are `save_locator::detect_saves()`, shared with the CLI: it returns every profile newest first (`DetectedSaves`), or a `LocateError` (`AppDataNotSet`, `CannotListSaveRoot`, `NoSaveFound`, all of which map to **Not found**). The CLI takes `newest()` with a warning on stderr; the GUI shows `profiles()` in the picker and adds the manual path (step 5). There is no second detection implementation.

## States

| # | State | Dot / badge | Path field | Extra |
|---|---|---|---|---|
| 1 | Detected | `success` / "Auto-detected" | read-only path | none |
| 2 | Several profiles | `warning` / "2 profiles" | read-only path | profile select focused (`ring` halo) |
| 3 | Not found | (none) | editable, `aria-invalid` (`destructive` border and halo), placeholder "Paste the path to ER0000.sl2" | Browse… becomes the `primary` button; message: "No ER0000.sl2 under %APPDATA%\EldenRing. Choose the file, or start the game once so it creates one." |
| 4 | Manual | outline badge "Manual" | read-only path | "Use auto-detect" text button |
| 5 | Unreadable | `destructive` badge "Not a save" | read-only path | parser message under the bar, e.g. "BND4 at offset 0x0: bad magic. Only PC .sl2 saves are supported." Only a **parse** failure on the first read enters this state (`PipelineErrorKind::Parse`); a temp-copy I/O failure only shows in the status bar. The next successful read restores the previous state (Detected, Several profiles, or Manual). |

A file that is momentarily locked by the game is not an error: the bar keeps its state and the status bar shows "Reading… (retry n/8)".

The States board on the design canvas shows all five.

## Changing the path

Choosing a file (Browse, paste + Enter, profile select) does:
1. Run the same startup guard as the CLI: refuse if `%TEMP%\eldenring-rpc\` would be inside the chosen file's folder.
2. Stop the watcher, start a new one on the new folder.
3. Save the choice in settings (Manual), or clear it (Detect again).
