use super::bnd4::{self, SLOT_COUNT};
use super::error::ParseError;
use super::reader::SaveReader;
use super::types::MapId;
use serde::Serialize;

pub const PROFILE_SUMMARY_OFFSET: usize = 0x1964;
pub const PROFILE_ENTRIES_OFFSET: usize = 0x0A;
pub const PROFILE_ENTRY_SIZE: usize = 0x24C;

const NAME_OFFSET: usize = 0x00;
const NAME_CHAR_COUNT: usize = 16;
pub(crate) const LEVEL_OFFSET: usize = 0x22;
const SECONDS_PLAYED_OFFSET: usize = 0x26;
const RUNES_MEMORY_OFFSET: usize = 0x2A;
const MAP_ID_OFFSET: usize = 0x2E;
const PLACE_NAME_ID_OFFSET: usize = 0x32;
const BODY_TYPE_OFFSET: usize = 0x242;
const ARCHETYPE_OFFSET: usize = 0x243;
const STARTING_GIFT_OFFSET: usize = 0x244;

const BLOCK_NAME: &str = "ProfileSummary";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProfileEntry {
    pub slot_index: usize,
    pub name: String,
    pub level: u32,
    pub seconds_played: u32,
    pub runes_memory: u32,
    pub map_id: MapId,
    pub place_name_id: u32,
    pub body_type: u8,
    pub archetype: u8,
    pub starting_gift: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProfileSummary {
    pub active_slots: [bool; SLOT_COUNT],
    pub entries: Vec<ProfileEntry>,
}

/// `user_data_10` must start at the entry's MD5, as returned by `bnd4::user_data_10`.
pub fn parse_profile_summary(user_data_10: &[u8]) -> Result<ProfileSummary, ParseError> {
    let mut reader = SaveReader::new(user_data_10, BLOCK_NAME, bnd4::USER_DATA_10_CHECKSUM_OFFSET);
    reader.seek(PROFILE_SUMMARY_OFFSET);

    let mut active_slots = [false; SLOT_COUNT];
    for flag in active_slots.iter_mut() {
        *flag = reader.u8()? != 0;
    }

    let mut entries = Vec::new();
    for (slot_index, _) in active_slots
        .iter()
        .enumerate()
        .filter(|(_, &active)| active)
    {
        let entry_start =
            PROFILE_SUMMARY_OFFSET + PROFILE_ENTRIES_OFFSET + slot_index * PROFILE_ENTRY_SIZE;
        entries.push(parse_entry(&mut reader, slot_index, entry_start)?);
    }

    Ok(ProfileSummary {
        active_slots,
        entries,
    })
}

fn parse_entry(
    reader: &mut SaveReader,
    slot_index: usize,
    entry_start: usize,
) -> Result<ProfileEntry, ParseError> {
    reader.seek(entry_start + NAME_OFFSET);
    let name = reader.utf16_name(NAME_CHAR_COUNT)?;
    reader.seek(entry_start + LEVEL_OFFSET);
    let level = reader.u32()?;
    reader.seek(entry_start + SECONDS_PLAYED_OFFSET);
    let seconds_played = reader.u32()?;
    reader.seek(entry_start + RUNES_MEMORY_OFFSET);
    let runes_memory = reader.u32()?;
    reader.seek(entry_start + MAP_ID_OFFSET);
    let map_id = MapId(reader.u32()?.to_le_bytes());
    reader.seek(entry_start + PLACE_NAME_ID_OFFSET);
    let place_name_id = reader.u32()?;
    reader.seek(entry_start + BODY_TYPE_OFFSET);
    let body_type = reader.u8()?;
    reader.seek(entry_start + ARCHETYPE_OFFSET);
    let archetype = reader.u8()?;
    reader.seek(entry_start + STARTING_GIFT_OFFSET);
    let starting_gift = reader.u8()?;

    Ok(ProfileEntry {
        slot_index,
        name,
        level,
        seconds_played,
        runes_memory,
        map_id,
        place_name_id,
        body_type,
        archetype,
        starting_gift,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::test_fixture::load_fixture;

    fn write_name(buffer: &mut [u8], start: usize, name: &str) {
        for (index, unit) in name.encode_utf16().enumerate() {
            let at = start + index * 2;
            buffer[at..at + 2].copy_from_slice(&unit.to_le_bytes());
        }
    }

    #[test]
    fn parses_synthetic_summary() {
        let mut user_data = vec![0u8; bnd4::USER_DATA_10_SIZE + 0x10];
        user_data[PROFILE_SUMMARY_OFFSET + 1] = 1;
        let entry_start = PROFILE_SUMMARY_OFFSET + PROFILE_ENTRIES_OFFSET + PROFILE_ENTRY_SIZE;
        write_name(&mut user_data, entry_start + NAME_OFFSET, "Tester");
        user_data[entry_start + LEVEL_OFFSET..entry_start + LEVEL_OFFSET + 4]
            .copy_from_slice(&50u32.to_le_bytes());

        let summary = parse_profile_summary(&user_data).unwrap();
        assert_eq!(summary.entries.len(), 1);
        assert_eq!(summary.entries[0].slot_index, 1);
        assert_eq!(summary.entries[0].name, "Tester");
        assert_eq!(summary.entries[0].level, 50);
    }

    #[test]
    fn empty_input_is_error() {
        assert!(parse_profile_summary(&[]).is_err());
    }

    #[test]
    fn fixture_summary() {
        let Some(save_bytes) = load_fixture() else {
            return;
        };
        let summary = parse_profile_summary(bnd4::user_data_10(&save_bytes)).unwrap();
        let mut expected_active = [false; SLOT_COUNT];
        expected_active[0] = true;
        expected_active[1] = true;
        assert_eq!(summary.active_slots, expected_active);
        assert_eq!(summary.entries.len(), 2);
        assert_eq!(summary.entries[0].name, "Kiizuha");
        assert_eq!(summary.entries[0].level, 32);
        assert_eq!(summary.entries[1].name, "Kiizuha");
        assert_eq!(summary.entries[1].level, 126);
    }
}
