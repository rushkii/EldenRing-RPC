# Elden Ring Save Format Specification (PC `.sl2`)

Format reference used by the parser. All values are **little-endian**.

Status legend:
- ✅ **verified**: checked directly against the user's real save (2026-12-05, slot versions 251 and 262).
- 📄 **from reference**: taken from third-party documentation, not yet checked against a real save. Must be verified before relying on it.

Verified 2026-12-05, slot versions 251/262. A field is ✅ only when a fixture test in `src/save/` asserts it; fields the parser reads but no test asserts (for example HP/FP/stamina, buildup, runes memory, body type, archetype, starting gift) stay 📄.

Primary source: <https://elden-ring-save-manager.readthedocs.io/en/main/technical/save-file-structure/>

---

## 1. File overview

| Item | Value | Status |
|---|---|---|
| File size | 28,967,888 bytes (`0x1BA03D0`), always fixed | ✅ |
| Container | BND4, **not encrypted** | ✅ |
| Entry count | 12 (`USER_DATA000`–`USER_DATA011`) | ✅ |

### BND4 header (`0x40` bytes)

| Offset | Type | Content | Status |
|---|---|---|---|
| `0x00` | char[4] | `BND4` | ✅ |
| `0x0C` | u32 | entry count = 12 | ✅ |
| `0x10` | u64 | header size = `0x40` | ✅ |
| `0x18` | char[8] | version `00000001` | ✅ |
| `0x20` | u64 | entry header size = `0x20` | ✅ |
| `0x28` | u64 | data start = `0x300` | ✅ |
| `0x30` | u8 | 1 = UTF-16 entry names | 📄 |

The entry table starts at `0x40`, 12 × `0x20` bytes: `flags u32 (0x50)`, `i32 -1`, `u64 entry size`, `u32 data offset`, `u32 name offset`, `u64 0`. Entry names (UTF-16) start at `0x1C0`. 📄

### Entry locations

| Entry | MD5 at | Data at | Data size | Status |
|---|---|---|---|---|
| Character slot k (0–9) | `0x300 + k*0x280010` | `0x310 + k*0x280010` | `0x280000` | ✅ |
| USER_DATA_10 (profile) | `0x19003A0` | `0x19003B0` | `0x60000` | ✅ |
| USER_DATA_11 (regulation) | `0x19603B0` | `0x19603C0` | `0x240010` | 📄 |

**Checksum:** MD5 of the data block immediately after the 16-byte MD5 field. Verified to match for slot 0, slot 1, and USER_DATA_10. ✅

---

## 2. USER_DATA_10: profile data

Offsets are relative to the start of the entry (**including** the 16-byte MD5).

| Offset | Size | Content | Status |
|---|---|---|---|
| `0x00` | 16 | MD5 | ✅ |
| `0x10` | u32 | version | 📄 |
| `0x14` | u64 | Steam ID | 📄 |
| `0x1C` | `0x140` | Settings | 📄 |
| `0x15C` | `0x1808` | MenuSystemSaveLoad | 📄 |
| `0x1964` | `0x1702` | **ProfileSummary** | ✅ |
| `0x3066` | 5 | GameDataMan | 📄 |
| `0x306B` | `0xB2` | PCOptionData (PC only) | 📄 |

### ProfileSummary

- `+0x00`: `u8[10]` `active_profiles` (1 = slot in use). ✅
- `+0x0A + n*0x24C`: profile for slot n (10 × `0x24C`). ✅
  - Note: 10 + 10×`0x24C` = `0x16D2`, while the reference gives a size of `0x1702`. The gap is unexplained and unused.

Per-profile fields (relative to the profile start):

| Offset | Type | Content | Status |
|---|---|---|---|
| `0x00` | UTF-16LE, 16 chars | character name | ✅ |
| `0x20` | 2 bytes | terminator | ✅ |
| `0x22` | u32 | level | ✅ |
| `0x26` | u32 | seconds played | ✅ |
| `0x2A` | u32 | runes memory | 📄 |
| `0x2E` | u32 | map id (names: [elden-ring-map-ids.md](elden-ring-map-ids.md)) | ✅ (plausible values) |
| `0x32` | u32 | place name id | ✅ (plausible values) |
| `0x36` | `0x124` | face data | 📄 |
| `0x15A` | `0xE8` | equipment (58 × u32) | 📄 |
| `0x242` | u8 | body type | 📄 |
| `0x243` | u8 | archetype (class) | 📄 |
| `0x244` | u8 | starting gift | 📄 |

---

## 3. Character slot

Offsets are relative to the **start of slot data** (after the MD5). Only the header has fixed positions. Everything after it must be read **sequentially**.

### Slot header

| Offset | Type | Content | Status |
|---|---|---|---|
| `0x00` | u32 | slot version (0 = empty) | ✅ |
| `0x04` | 4 bytes `[DD,CC,BB,AA]` | MapId → `mAA_BB_CC_DD` (names: [elden-ring-map-ids.md](elden-ring-map-ids.md)) | ✅ |
| `0x08` | u64 | play time (ms) | ✅ |
| `0x10` | 16 | unknown | 📄 |
| `0x20` | variable | **gaitem table** | ✅ |

### Gaitem table

- Entry count: 5118 if version ≤ 81, otherwise 5120. ✅
- Entry size is determined by the handle's top nibble (`handle >> 28`): ✅

| Nibble | Kind | Entry size |
|---|---|---|
| `0x0` | empty | 8 |
| `0x8` | weapon | 21 |
| `0x9` | armor | 16 |
| `0xC` | Ash of War | 8 |
| other | (treated as 8) | 8 |

### Blocks after the gaitem table (in order)

Sizes in bytes. "var" means the length must be read from the data.

| # | Block | Size | Status |
|---|---|---|---|
| 1 | player_game_data | `0x1B0` | ✅ |
| 2 | sp_effects | `0xD0` | 📄 |
| 3 | equipped_items_equip_index | `0x58` | 📄 |
| 4 | active_weapon_slots_and_arm_style | `0x1C` | 📄 |
| 5 | equipped_items_item_id | `0x58` | 📄 |
| 6 | equipped_items_gaitem_handle | `0x58` | 📄 |
| 7 | inventory_held | `0x9010` | 📄 |
| 8 | equipped_spells | `0x74` | 📄 |
| 9 | equipped_items | `0x8C` | 📄 |
| 10 | equipped_gestures | `0x18` | 📄 |
| 11 | acquired_projectiles | var: `u32 count` + count × (id, auto_replenish) | 📄 |
| 12 | equipped_armaments_and_items | `0x9C` | 📄 |
| 13 | equipped_physics | `0xC` | 📄 |
| 14 | face_data | `0x12F` | 📄 |
| 15 | inventory_storage_box | `0x6010` | 📄 |
| 16 | gestures | `0x100` | 📄 |
| 17 | unlocked_regions | var: `u32 count` + count × u32 | 📄 |
| 18 | horse | `0x28` | 📄 |
| 19 | has_bloodstain | 1 | 📄 |
| 20 | blood_stain | `0x44` | 📄 |
| 21 | clear_count (NG+) | 4 | 📄 |
| 22 | unk_gamedataman_0x88 | 4 | 📄 |
| 23 | menu_profile_save_load | var (**format uncertain**) | 📄 ⚠️ |
| 24 | trophy_equip_data | `0x34` | 📄 |
| 25 | gaitem_game_data | `0x1B588` (version ≤ 200: 7000 × 16 bytes) | 📄 |
| 26 | tutorial_data | var (**format uncertain**) | 📄 ⚠️ |
| 27 | request_full_recovery, 0x8d, 0x8e | 3 × u8 | 📄 |
| 28 | total_deaths_count | u32 | 📄 |
| 29 | post_map_load_chr_type | i32 | 📄 |
| 30 | in_online_session_flag | u8 | 📄 |
| 31 | character_type_online | u32 | 📄 |
| 32 | last_rested_grace | u32 | 📄 |
| 33 | not_alone_flag | u8 | 📄 |
| 34 | in_game_countdown_timer | u32 | 📄 |
| 35 | random_appear_lot_slot | u32 | 📄 |
| 36 | event_flags | `0x1BF99F` + 1-byte terminator | 📄 |
| 37 | field_area, world_area, world_geom_man, world_geom_man2, rend_man | each `i32 size` + data | 📄 |
| 38 | player_coordinates | `0x3D` | 📄 |
| 39 | game_man_0x5be, 0x5bf | 2 × u8 | 📄 |
| 40 | spawn_point_entity_id | u32 | 📄 |
| 41 | game_man_0xb64 | u32 | 📄 |
| 42 | temp_spawn_point_entity_id | u32 (version ≥ 66 only) | 📄 |
| 43 | game_man_0xcb3 | u8 (version ≥ 67 only) | 📄 |
| 44 | net_man | `0x20004` | 📄 |
| 45 | world_area_weather | `0xC` | 📄 |
| 46 | world_area_time | `0xC` | 📄 |
| 47 | base_version | `0x10` | 📄 |
| 48 | steam_id | u64 | 📄 |
| 49 | ps5_activity | 32 | 📄 |
| 50 | dlc | `0x32` | 📄 |
| 51 | player_data_hash | `0x80` | 📄 |
| 52 | rest (padding up to `0x280000`) | var | 📄 |

### PlayerGameData (`0x1B0`)

| Offset | Type | Content | Status |
|---|---|---|---|
| `0x08`/`0x0C`/`0x10` | u32 | HP / max / base max | 📄 |
| `0x14`/`0x18`/`0x1C` | u32 | FP / max / base max | 📄 |
| `0x24`/`0x28`/`0x2C` | u32 | stamina / max / base max | 📄 |
| `0x34`–`0x50` | 8 × u32 | Vigor, Mind, Endurance, Strength, Dexterity, Intelligence, Faith, Arcane | ✅ |
| `0x60` | u32 | level | ✅ |
| `0x64` | u32 | runes held | ✅ |
| `0x68` | u32 | runes memory | 📄 |
| `0x70`–`0x88` | 7 × u32 | poison, rot, bleed, death, frost, sleep, madness buildup | 📄 |
| `0x90` | u32 | chr_type | 📄 |
| `0x94` | UTF-16LE, 16 chars | name | ✅ |
| `0xB6` | u8 | body type (0 = B, 1 = A) | 📄 |
| `0xB7` | u8 | archetype (class) | 📄 |
| `0xBA` | u8 | voice type | 📄 |
| `0xBB` | u8 | starting gift | 📄 |
| `0xBD` | u8 | memory stone count | 📄 |
| `0xBE` | u8 | extra talisman slots | 📄 |
| `0xBF` | u8 | summon spirit level | 📄 |
| `0xC0` / `0xC4` | u32 | total summons / successful co-ops | 📄 |
| `0xE8` / `0xF0` | u32 | successful invasions / invaders killed | 📄 |
| `0xF4` | u8 | Scadutree Blessing (0–20) | 📄 |
| `0xF5` | u8 | Revered Spirit Ash Blessing (0–10) | 📄 |
| `0xF7` | u8 | Great Rune active | 📄 |
| `0xF9` / `0xFA` | u8 | max crimson / cerulean flask count | 📄 |

**Verified invariant:** `level == Vigor + Mind + Endurance + Strength + Dexterity + Intelligence + Faith + Arcane − 79`. ✅ The parser uses this invariant to detect a shifted layout.

### Other sub-structures (📄)

- **Inventory item** (12 bytes): `gaitem_handle u32`, `quantity u32`, `acquisition_index u32`.
- **inventory_held:** `common_item_count u32`, common items (`0xA80` entries), `key_item_count u32`, key items (`0x180` entries), `equip_index_counter`, `acquisition_index_counter`. The storage box has the same layout with `0x780` / `0x80` entries.
- **Equipment** (3 parallel `0x58` tables): `0x00` left hand 1, `0x04` right hand 1, …, `0x30` head, `0x34` chest, `0x38` arms, `0x3C` legs, `0x44`–`0x50` talismans 1–4.
- **player_coordinates** (`0x3D`): `f32[3]` position, MapId, `f32[4]` angle, u8, `f32[3]` + `f32[4]` multiplayer position/angle.
- **event_flags:** flag N → block `N / 1000`, index `N % 1000`; byte = `bst[block] * 125 + index / 8`; bit = `7 − index % 8`. The `bst` table (`eventflag_bst.txt`) is not provided by the reference.
- **dlc** (`0x32`): `0x01` = has entered Shadow of the Erdtree.

---

## 4. What is **not** in the save

- Item, place, and boss names: the save only stores **IDs**. Showing names requires tables from game data (params/FMG). Map IDs already have a name table: [elden-ring-map-ids.md](elden-ring-map-ids.md).
- Real-time state between two saves: the file is only written when the game saves or autosaves.
