# Discord Page

Status: **implemented and live-checked** (2026-12-07, against the Discord desktop client: connect, disconnect, Discord restart, a rejected Application ID showing 4000, queued updates, and the real game starting and quitting). Parts A and B: header switch, Application, Text, Timestamp, Large/Small image, Button 1/2, Account and Preview cards, and the action footer (`src/gui/pages/discord.rs` wires the inputs; `discord_cards.rs` and `discord_preview.rs` render; `discord_model.rs` holds the tested logic, including `preview_lines`). The avatar image is not fetched yet; the Account card shows the initial letter.

Detection: every 10 s (off the UI thread) `discord::detect::running_discord_pipe` lists the named-pipe namespace and looks for `discord-ipc-0` … `-9`. Listing never connects to the pipe, so Discord sees nothing. Found → "Running"; not found → "Offline". "Connected" needs the handshake with an Application ID. A live connection wins over the listing (`DiscordStatus::with_detection`): the listing can miss a Discord that is running, while the client notices Discord closing the pipe on its own (below).

Connecting with the game: with **Connect while Elden Ring runs** on (default), the connection follows the game. Every 5 s (off the UI thread) `gui::game_process::game_is_running` takes a process-list snapshot (`CreateToolhelp32Snapshot`) and looks for `eldenring.exe`. That is all it does: no hook, no handle to the game process, no memory reads, so the game and its anti-cheat see nothing. When the game starts, the app connects (if an Application ID is set); when it quits, the app clears the presence and disconnects. Only changes act (`game_connect_action`), so a manual Connect or Disconnect holds until the game starts or quits. The game not running at start means no connection; turning the switch off goes back to staying connected whenever an Application ID is set, and turning it on while the game is not running disconnects.

Retrying: while a connection is wanted, the client tries `discord-ipc-0` … `-9` itself every 10 s; it never waits for the pipe listing, so a Discord the listing misses is still reached. An idle session notices Discord quitting through a zero-byte `PeekNamedPipe` on each client loop (at most every 10 s), which sends nothing to Discord; it then reports Disconnected and retries.

Discord Rich Presence driven by the save. The field set follows CustomRP (<https://www.customrp.xyz/>); the difference is that every text field accepts the Stdout `{placeholders}` and is re-resolved on each save change.

## Layout

```
Discord                                      [✓] Connect while Elden Ring runs
                                                     [✓] Update on save change
Rich Presence fed by the save. …

┌ Application ────────────────────────────────┐   ┌ Account ─────────── Connected ┐
│ Application ID [1316…        ✓] Type [Playing▾] Status shows [Name▾] │   │ (T) Tarnished                 │
│ Use your own app from the Discord Developer Portal. … │   │     @tarnished                │
└─────────────────────────────────────────────┘   │ Detected from the running …   │
┌ Text ───────────────────── Placeholder list ┐   └───────────────────────────────┘
│ Details [{name} · Lv {level}   ] [URL      ] │   ┌ Preview ──────────────────────┐
│ State   [Runes {runes} · …     ] [URL      ] │   │ PLAYING                       │
│ Party   [0] of [0]  0 of 0 hides the party  │   │ [img] ELDEN RING              │
│ Resolved lengths: details 19/128 · …        │   │       Tarnished · Lv 126      │
└─────────────────────────────────────────────┘   │       Runes 76851 · 63h 48m   │
┌ Timestamp ──────────────────────────────────┐   │       63:48:00 elapsed        │
│ ○ Since last connection   ○ Since last presence update │ │ [ Get EldenRing RPC ]  │
│ ○ Since EldenRing RPC started  ○ Your local time │   └───────────────────────────────┘
│ ● Character playtime (save) ○ Custom timestamp ○ None │
│ Start [2026-12-05 21:00] End [2026-12-05 21:30] │
└─────────────────────────────────────────────┘
┌ Large image ───────────┐ ┌ Small image ───────────┐
│ Key / Text / URL       │ │ Key / Text / URL       │
└────────────────────────┘ └────────────────────────┘
┌ Button 1 ──────────────┐ ┌ Button 2 ──────────────┐
│ Text / URL             │ │ Text / URL             │
└────────────────────────┘ └────────────────────────┘
[Connect] [Disconnect]                Updated 14:02:31  [Update presence]
```

## Account (auto-detection)

No login and no token. The app connects to the Discord desktop client over its local IPC named pipe (`\\.\pipe\discord-ipc-0` … `-9`, first that answers), sends the handshake with the Application ID, and reads the `READY` dispatch, which carries the signed-in user: `id`, `username`, `global_name`, `avatar`. That is the same mechanism CustomRP uses to show the account name.

The card shows an avatar circle with the name's initial letter (fetching the real avatar from `cdn.discordapp.com` is deferred: it needs an HTTP client), display name (`global_name`, else `username`), and `@username`, plus a status chip.

| Status | Chip | Card text |
|---|---|---|
| Offline | "Offline" (neutral) | While a connection is wanted (the client retries): "Discord isn't running. Start the Discord desktop app. We retry every 10 s." Otherwise: "Discord isn't running. Start the Discord desktop app." |
| Running | "Running" (`success`) | "Discord is running. Enter your Application ID and press Connect." While an Application ID is set, the connection follows the game and the game is not running: "Discord is running. EldenRing RPC connects when Elden Ring starts." |
| Connecting | "Connecting" (`warning`) | "Handshake on discord-ipc-N" with a spinner instead of the avatar |
| Connected | "Connected" (`success`) | name, @username, "Detected from the running Discord client over its local IPC pipe." |
| Error | "Error" (`destructive`, card border `destructive` at 40%) | Mapped close code, e.g. 4000 "Application ID rejected. Check the ID in the Discord Developer Portal, then press Connect." |

The user id is kept only in memory (for the avatar URL once avatars are fetched); it is never shown, printed or logged, and `DiscordUser`'s `Debug` output hides it.

## Fields

All fields persist in settings. "{ph}" means the field accepts placeholders.

| Section | Field | Payload key | Notes |
|---|---|---|---|
| Application | Application ID | handshake `client_id` | 17–20 digits (otherwise a destructive border, the hint "An Application ID is 17 to 20 digits." and Connect stays disabled); ✓ when Discord accepted it. The user's own app; image keys come from its Rich Presence assets. |
| | Type | `activity.type` | Playing (0), Listening (2), Watching (3), Competing (5). |
| | Status shows | `activity.status_display_type` | Name (0), State (1), Details (2): what appears in the member list. |
| Text | Details {ph} | `details` | Resolved length 2–128. |
| | Details URL | `details_url` | Optional. |
| | State {ph} | `state` | Resolved length 2–128. |
| | State URL | `state_url` | Optional. |
| | Party _n_ of _m_ | `party.size` | `0 of 0` omits `party`. |
| Timestamp | one of seven (below) | `timestamps.start` / `.end` | |
| Large image | Key | `assets.large_image` | Asset key or `https://` URL. |
| | Text {ph} | `assets.large_text` | Hover text. |
| | URL | `assets.large_url` | Optional. |
| Small image | Key / Text {ph} / URL | `assets.small_*` | Same as large. |
| Buttons | Button 1, Button 2: Text / URL | `buttons[]` | Label ≤ 32 chars, URL `https://`; empty text omits the button; max two. |

Lengths and limits follow Discord's documented activity limits (read 2026-12-06): at most two buttons, label 1–32 characters, URL 1–512 characters; timestamps in milliseconds. The 2–128 character range for Details and State and the 5 updates per 20 s are not in the current docs and are kept from earlier clients; the live check found Discord accepting every presence the page builds within them.

Resolution rules for `{ph}` fields are the Stdout ones: unknown keys stay literal, control characters become `?`. A resolved Details or State shorter than 2 characters is not sent: the field is omitted and a `warning` line appears in the Text card description. The card's footer shows the resolved lengths live.

## Timestamp options

| Option | `start` | `end` |
|---|---|---|
| Since last connection | time of the last successful handshake; restarts on every reconnect, including the automatic ones after Discord restarts or the game starts | none |
| Since last presence update | time of each `SET_ACTIVITY` | none |
| Since EldenRing RPC started | app start time | none |
| Your local time | today 00:00 local, so the counter shows the local clock | none |
| Character playtime (save) | now − `play_time_ms` of the active slot, recomputed on each save change, so Discord's counter reads the in-game playtime | none |
| Custom timestamp | Start picker | End picker (optional; shows "left") |
| None | omitted | omitted |

"Character playtime (save)" is the default and the one option CustomRP does not have. Start/End pickers are enabled only for Custom. They are text inputs in `YYYY-MM-DD HH:MM` local time; with Custom selected, an empty or unparsable Start gets a destructive border and the hint "Custom needs a Start like 2026-12-05 21:00; without it no timestamp is sent." (an unparsable End gets the border only).

## Preview card

Approximates how the presence looks in a Discord profile, using resolved values: activity type label, large image with small image badge, application name, Details, State, elapsed/left counter, buttons. Images show the asset key as a labelled placeholder (the app cannot fetch assets by key). Hover texts are listed under the card. A note explains the rate limit.

Implementation notes:

- The preview reads only the built activity (`AppState.presence`), so it shows exactly what is sent: a dropped Details, an invalid button or a cut label shows the same way here. Without an active character it says so instead of drawing the mock.
- The type label is upper-cased: "PLAYING", "LISTENING TO", "WATCHING", "COMPETING IN".
- "ELDEN RING" stands in for the application name, which the client cannot fetch.
- The large image is a box with its key (or "no image"); the small image is a round badge on its corner with the key's first letter, the full key in its tooltip.
- Counter: `H:MM:SS elapsed` from `timestamps.start` (e.g. `63:48:00 elapsed`); with `timestamps.end`, `MM:SS left`, or `H:MM:SS left` from one hour on. A start in the future or an end in the past shows zero.
- The counter re-renders once a second only while the Discord page is shown: the page holds the ticker task and drops it when another page opens.
- Buttons are drawn as labels only; they do nothing in the preview.
- Hover texts are listed under the mock as "Large image: …" / "Small image: …".

## Actions

| Control | Enabled when | Does |
|---|---|---|
| Connect | not connected or connecting, and a valid Application ID (stays enabled while a retry is pending, to apply an edited ID) | Starts the IPC client with the Application ID. |
| Disconnect | connected, connecting, or a connection wanted (Connect pressed, client retrying in the background) | Clears the activity, closes the pipe, stops retrying. |
| Connect while Elden Ring runs (header switch, default on) | always | `discord.connect_while_game_runs`. On: connect when `eldenring.exe` starts, clear and disconnect when it quits. A session the user already opened with Connect is kept when the game starts, not replaced. Off: connect whenever an Application ID is set. Both auto-connects (at start and on game start) need an Application ID that passes the same check as Connect (17 to 20 digits, surrounding spaces ignored); any other ID does not connect. |
| Update on save change (header switch, default on) | always | When on, every save change rebuilds and sends the presence. When off, only "Update presence" sends; the one exception is the clear sent once when the active character goes away (a shown presence becomes none), so the previous character never stays visible. |
| Update presence (primary, Lucide `send`) | connected | Sends now. Shows "Updated hh:mm:ss" on the left. `Ctrl+Enter`. |

Rate limiting: Discord accepts about 5 activity updates per 20 s. The client keeps the latest pending payload and sends it when the window allows, so bursts of save changes collapse into one update. The footer shows "Queued, sending in 6 s" while waiting; the page stores the send's deadline and counts down every second ("Queued, sending now" once it is due). The queued text clears when the update goes out, on Disconnect, and when the connection is lost or restarts (the client drops a queued send then). A rebuild that sends nothing (a settings edit, or a save change with "Update on save change" off) leaves it in place, since the client's earlier send is still queued. The Preview counter and this countdown re-render only while the Discord page is shown and the window is not hidden in the tray.

## Not on this page (yet)

- Mapping archetypes and gifts to readable names (needs the ID → name tables on the roadmap). Until then the raw values are shown. Map IDs already have names: `{region}`, `{area}` and `{place}` work in every text field (see [workflow.md](../workflow.md)).
- Choosing image keys per region or boss.
