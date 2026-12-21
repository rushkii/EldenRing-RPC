use super::error::{ParseError, ParseErrorKind};
use super::player::{parse_player_stats, PlayerStats};
use super::reader::SaveReader;
use super::types::MapId;
use crate::place_names::{place_name, PlaceName};
use serde::Serialize;

pub const GAITEM_COUNT_LEGACY: usize = 5118;
pub const GAITEM_COUNT: usize = 5120;
pub const VERIFIED_SLOT_VERSIONS: [u32; 2] = [251, 262];

const LEGACY_GAITEM_MAX_VERSION: u32 = 81;
const GAITEM_TABLE_OFFSET: usize = 0x20;
const MAP_ID_OFFSET: usize = 0x04;
const PLAY_TIME_OFFSET: usize = 0x08;
const GAITEM_HANDLE_SIZE: usize = 4;
const GAITEM_WEAPON_SIZE: usize = 21;
const GAITEM_ARMOR_SIZE: usize = 16;
const GAITEM_DEFAULT_SIZE: usize = 8;
const GAITEM_WEAPON_NIBBLE: u32 = 0x8;
const GAITEM_ARMOR_NIBBLE: u32 = 0x9;
/// Total of the eight attributes minus this equals the character level.
const LEVEL_ATTRIBUTE_BASE: u32 = 79;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CharacterSlot {
    pub slot_index: usize,
    pub version: u32,
    pub map_id: MapId,
    #[serde(flatten)]
    pub place: PlaceName,
    pub play_time_ms: u64,
    pub stats: PlayerStats,
}

/// `base_offset` is the absolute file offset of `slot_bytes`, so errors carry absolute offsets.
pub fn parse_slot(
    slot_bytes: &[u8],
    slot_index: usize,
    base_offset: usize,
) -> Result<Option<CharacterSlot>, ParseError> {
    let mut header = SaveReader::new(slot_bytes, "slot_header", base_offset);
    let version = header.u32()?;
    if version == 0 {
        return Ok(None);
    }
    let map_id = read_map_id(&mut header)?;
    header.seek(PLAY_TIME_OFFSET);
    let play_time_ms = header.u64()?;

    let player_data_offset = skip_gaitem_table(slot_bytes, version, base_offset)?;

    let mut player_reader = SaveReader::new(slot_bytes, "player_game_data", base_offset);
    player_reader.seek(player_data_offset);
    let player_data_position = player_reader.position();
    let stats = parse_player_stats(&mut player_reader)?;

    let expected_level = stats.attributes.total().checked_sub(LEVEL_ATTRIBUTE_BASE);
    if expected_level != Some(stats.level) {
        return Err(ParseError {
            block: "player_game_data",
            offset: player_data_position,
            kind: ParseErrorKind::LayoutMismatch(format!(
                "level {} does not match attribute total {}",
                stats.level,
                stats.attributes.total()
            )),
        });
    }

    Ok(Some(CharacterSlot {
        slot_index,
        version,
        map_id,
        place: place_name(map_id),
        play_time_ms,
        stats,
    }))
}

fn read_map_id(header: &mut SaveReader) -> Result<MapId, ParseError> {
    header.seek(MAP_ID_OFFSET);
    let raw = header.bytes(4)?;
    Ok(MapId([raw[0], raw[1], raw[2], raw[3]]))
}

/// Returns the slot-relative offset where PlayerGameData starts.
fn skip_gaitem_table(
    slot_bytes: &[u8],
    version: u32,
    base_offset: usize,
) -> Result<usize, ParseError> {
    let entry_count = if version <= LEGACY_GAITEM_MAX_VERSION {
        GAITEM_COUNT_LEGACY
    } else {
        GAITEM_COUNT
    };
    let mut reader = SaveReader::new(slot_bytes, "gaitem_map", base_offset);
    reader.seek(GAITEM_TABLE_OFFSET);
    for _ in 0..entry_count {
        let handle = reader.u32()?;
        let entry_size = match handle >> 28 {
            GAITEM_WEAPON_NIBBLE => GAITEM_WEAPON_SIZE,
            GAITEM_ARMOR_NIBBLE => GAITEM_ARMOR_SIZE,
            _ => GAITEM_DEFAULT_SIZE,
        };
        reader.skip(entry_size - GAITEM_HANDLE_SIZE)?;
    }
    Ok(reader.position() - base_offset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::{bnd4, test_fixture};

    const SLOT_SIZE: usize = 0x280000;
    const PLAYER_ATTRIBUTES_OFFSET: usize = 0x34;
    const PLAYER_LEVEL_OFFSET: usize = 0x60;

    fn write_u32(slot: &mut [u8], offset: usize, value: u32) {
        slot[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn synthetic_slot(level: u32) -> (Vec<u8>, usize) {
        let mut slot = vec![0u8; SLOT_SIZE];
        write_u32(&mut slot, 0, 262);
        write_u32(&mut slot, GAITEM_TABLE_OFFSET, 0x8000_0001);
        write_u32(&mut slot, GAITEM_TABLE_OFFSET + 21, 0x9000_0002);
        let player_start =
            GAITEM_TABLE_OFFSET + 21 + 16 + (GAITEM_COUNT_LEGACY * GAITEM_DEFAULT_SIZE);
        for attribute_index in 0..8 {
            write_u32(
                &mut slot,
                player_start + PLAYER_ATTRIBUTES_OFFSET + attribute_index * 4,
                11,
            );
        }
        write_u32(&mut slot, player_start + PLAYER_LEVEL_OFFSET, level);
        (slot, player_start)
    }

    #[test]
    fn empty_slot_is_none() {
        let slot = vec![0u8; SLOT_SIZE];
        assert_eq!(parse_slot(&slot, 0, 0x300).unwrap(), None);
    }

    #[test]
    fn empty_input_is_error() {
        assert!(parse_slot(&[], 0, 0x300).is_err());
    }

    #[test]
    fn gaitem_walk_respects_entry_sizes() {
        let (slot, _) = synthetic_slot(9);
        let parsed = parse_slot(&slot, 3, 0x300).unwrap().unwrap();
        assert_eq!(parsed.slot_index, 3);
        assert_eq!(parsed.version, 262);
        assert_eq!(parsed.stats.level, 9);
        assert_eq!(parsed.stats.attributes.total(), 88);
    }

    #[test]
    fn invariant_mismatch_is_layout_error() {
        let (slot, player_start) = synthetic_slot(99);
        let error = parse_slot(&slot, 0, 0x300).unwrap_err();
        assert_eq!(error.block, "player_game_data");
        assert_eq!(error.offset, 0x300 + player_start);
        assert!(matches!(error.kind, ParseErrorKind::LayoutMismatch(_)));
    }

    #[test]
    fn attribute_total_below_base_is_layout_error() {
        let (mut slot, player_start) = synthetic_slot(0);
        write_u32(&mut slot, player_start + PLAYER_ATTRIBUTES_OFFSET, 0);
        let error = parse_slot(&slot, 0, 0).unwrap_err();
        assert!(matches!(error.kind, ParseErrorKind::LayoutMismatch(_)));
    }

    #[test]
    fn fixture_slots() {
        let Some(fixture) = test_fixture::load_fixture() else {
            return;
        };
        let slot_zero = parse_slot(bnd4::slot_data(&fixture, 0), 0, bnd4::slot_data_offset(0))
            .unwrap()
            .unwrap();
        assert_eq!(slot_zero.version, 251);
        assert_eq!(slot_zero.map_id.to_string(), "m60_51_39_00");
        assert_eq!(slot_zero.stats.name, "Kiizuha");
        assert_eq!(slot_zero.stats.level, 32);
        assert_eq!(slot_zero.stats.runes, 77116);
        let attributes = &slot_zero.stats.attributes;
        assert_eq!(
            [
                attributes.vigor,
                attributes.mind,
                attributes.endurance,
                attributes.strength,
                attributes.dexterity,
                attributes.intelligence,
                attributes.faith,
                attributes.arcane
            ],
            [23, 14, 10, 18, 13, 10, 14, 9]
        );

        let slot_one = parse_slot(bnd4::slot_data(&fixture, 1), 1, bnd4::slot_data_offset(1))
            .unwrap()
            .unwrap();
        assert_eq!(slot_one.version, 262);
        assert_eq!(slot_one.map_id.to_string(), "m60_49_53_00");
        assert_eq!(slot_one.stats.level, 126);
        assert_eq!(slot_one.stats.runes, 76851);
        assert_eq!(slot_one.play_time_ms / 60_000, 63 * 60 + 48);
        let attributes = &slot_one.stats.attributes;
        assert_eq!(
            [
                attributes.vigor,
                attributes.mind,
                attributes.endurance,
                attributes.strength,
                attributes.dexterity,
                attributes.intelligence,
                attributes.faith,
                attributes.arcane
            ],
            [50, 23, 25, 30, 33, 9, 25, 10]
        );
    }
}
