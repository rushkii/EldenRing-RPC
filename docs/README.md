# EldenRing-RPC: Documentation

A Rust program that watches the Elden Ring save (`ER0000.sl2`) in real time, parses its contents **without ever writing to the original file**, and will later show the player's status through Discord Rich Presence.

## Documents

| Document | Contents |
|---|---|
| [roadmap.md](roadmap.md) | Project status: what is done, in progress, and next |
| [workflow.md](workflow.md) | Program flow from file event to output, plus key constants |
| [rules.md](rules.md) | Mandatory rules: save safety, robustness, code conventions, testing, privacy |
| [save-format-spec.md](save-format-spec.md) | Binary layout of `.sl2` with the verification status of each field |
| [superpowers/specs/](superpowers/specs/) | Feature design documents |

## Running

```powershell
cargo run
```

Without arguments, the program uses the save from `SAVE_PATH_TEMPLATE` + `PROFILE_ID` in `src/config.rs`. For another file:

```powershell
cargo run -- "D:\path\to\ER0000.sl2"
```

## Core principle

**The original save is only ever read.** See [rules.md](rules.md#1-save-file-safety-mandatory-no-exceptions).
