pub mod bnd4;
pub(crate) mod error;
pub mod player;
pub(crate) mod reader;
pub mod slot;
pub mod summary;
#[cfg(test)]
pub(crate) mod test_fixture;
pub mod types;

use bnd4::{
    checksum_matches, slot_data, slot_data_offset, user_data_10, validate_container,
    FIRST_SLOT_CHECKSUM_OFFSET, SLOT_COUNT, SLOT_DATA_SIZE, SLOT_STRIDE,
    USER_DATA_10_CHECKSUM_OFFSET, USER_DATA_10_SIZE,
};
use error::{ParseError, ParseErrorKind};
use serde::Serialize;
use slot::{parse_slot, CharacterSlot, VERIFIED_SLOT_VERSIONS};
use summary::{parse_profile_summary, ProfileEntry, ProfileSummary};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum SlotState {
    Empty,
    Corrupt,
    Parsed(CharacterSlot),
    Failed(ParseError),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SaveFile {
    pub summary: ProfileSummary,
    /// Always `SLOT_COUNT` entries, indexed by slot.
    pub slots: Vec<SlotState>,
}

impl SaveFile {
    pub fn parse(save_bytes: &[u8]) -> Result<SaveFile, ParseError> {
        validate_container(save_bytes)?;
        if !checksum_matches(save_bytes, USER_DATA_10_CHECKSUM_OFFSET, USER_DATA_10_SIZE) {
            return Err(ParseError {
                block: "user_data_10",
                offset: USER_DATA_10_CHECKSUM_OFFSET,
                kind: ParseErrorKind::LayoutMismatch("checksum mismatch".into()),
            });
        }
        let summary = parse_profile_summary(user_data_10(save_bytes))?;
        let slots = (0..SLOT_COUNT)
            .map(|slot_index| parse_slot_state(save_bytes, &summary, slot_index))
            .collect();
        Ok(SaveFile { summary, slots })
    }

    pub fn slot(&self, slot_index: usize) -> Option<&CharacterSlot> {
        match self.slots.get(slot_index)? {
            SlotState::Parsed(character) => Some(character),
            _ => None,
        }
    }
}

fn parse_slot_state(save_bytes: &[u8], summary: &ProfileSummary, slot_index: usize) -> SlotState {
    if !summary.active_slots[slot_index] {
        return SlotState::Empty;
    }
    let checksum_offset = FIRST_SLOT_CHECKSUM_OFFSET + slot_index * SLOT_STRIDE;
    if !checksum_matches(save_bytes, checksum_offset, SLOT_DATA_SIZE) {
        return SlotState::Corrupt;
    }
    let base_offset = slot_data_offset(slot_index);
    let character = match parse_slot(slot_data(save_bytes, slot_index), slot_index, base_offset) {
        Ok(Some(character)) => character,
        Ok(None) => return SlotState::Empty,
        Err(error) => return SlotState::Failed(error),
    };
    if !VERIFIED_SLOT_VERSIONS.contains(&character.version) {
        eprintln!(
            "warning: slot {slot_index} has unverified version {}",
            character.version
        );
    }
    let entry = summary
        .entries
        .iter()
        .find(|entry| entry.slot_index == slot_index);
    match entry {
        Some(entry) if !matches_summary(&character, entry) => SlotState::Failed(ParseError {
            block: "slot_vs_summary",
            offset: base_offset,
            kind: ParseErrorKind::LayoutMismatch(format!(
                "slot has \"{}\" level {}, summary has \"{}\" level {}",
                character.stats.name, character.stats.level, entry.name, entry.level
            )),
        }),
        _ => SlotState::Parsed(character),
    }
}

fn matches_summary(character: &CharacterSlot, entry: &ProfileEntry) -> bool {
    character.stats.name == entry.name && character.stats.level == entry.level
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::test_fixture::load_fixture;
    use bnd4::CHECKSUM_SIZE;
    use md5::{Digest, Md5};

    #[test]
    fn truncated_file_is_error() {
        let Some(mut save_bytes) = load_fixture() else {
            return;
        };
        save_bytes.pop();
        let error = SaveFile::parse(&save_bytes).unwrap_err();
        assert!(matches!(error.kind, ParseErrorKind::WrongFileSize { .. }));
    }

    #[test]
    fn fixture_parses_two_characters() {
        let Some(save_bytes) = load_fixture() else {
            return;
        };
        let save = SaveFile::parse(&save_bytes).unwrap();
        assert_eq!(save.slots.len(), SLOT_COUNT);
        assert!(matches!(save.slots[0], SlotState::Parsed(_)));
        assert!(matches!(save.slots[1], SlotState::Parsed(_)));
        assert!(save.slots[2..]
            .iter()
            .all(|state| *state == SlotState::Empty));
        assert!(save.slot(1).is_some());
        assert!(save.slot(2).is_none());
        assert!(save.slot(SLOT_COUNT).is_none());
    }

    #[test]
    fn corrupt_slot_does_not_fail_others() {
        let Some(mut save_bytes) = load_fixture() else {
            return;
        };
        save_bytes[slot_data_offset(0) + 100] ^= 0xFF;
        let save = SaveFile::parse(&save_bytes).unwrap();
        assert_eq!(save.slots[0], SlotState::Corrupt);
        assert_eq!(save.slot(1).unwrap().stats.level, 126);
    }

    fn rewrite_user_data_10_checksum(save_bytes: &mut [u8]) {
        let data_start = USER_DATA_10_CHECKSUM_OFFSET + CHECKSUM_SIZE;
        let digest = Md5::digest(&save_bytes[data_start..data_start + USER_DATA_10_SIZE]);
        save_bytes[USER_DATA_10_CHECKSUM_OFFSET..data_start].copy_from_slice(&digest);
    }

    #[test]
    fn slot_disagreeing_with_summary_fails_only_that_slot() {
        let Some(mut save_bytes) = load_fixture() else {
            return;
        };
        let slot_1_level_offset = USER_DATA_10_CHECKSUM_OFFSET
            + summary::PROFILE_SUMMARY_OFFSET
            + summary::PROFILE_ENTRIES_OFFSET
            + summary::PROFILE_ENTRY_SIZE
            + summary::LEVEL_OFFSET;
        save_bytes[slot_1_level_offset] ^= 0x01;
        rewrite_user_data_10_checksum(&mut save_bytes);

        let save = SaveFile::parse(&save_bytes).unwrap();
        assert!(matches!(save.slots[0], SlotState::Parsed(_)));
        match &save.slots[1] {
            SlotState::Failed(error) => assert_eq!(error.block, "slot_vs_summary"),
            other => panic!("expected slot 1 to fail, got {other:?}"),
        }
    }

    #[test]
    fn no_active_slots() {
        let Some(mut save_bytes) = load_fixture() else {
            return;
        };
        let active_flags_start = USER_DATA_10_CHECKSUM_OFFSET + summary::PROFILE_SUMMARY_OFFSET;
        save_bytes[active_flags_start..active_flags_start + SLOT_COUNT].fill(0);
        rewrite_user_data_10_checksum(&mut save_bytes);

        let save = SaveFile::parse(&save_bytes).unwrap();
        assert_eq!(save.slots.len(), SLOT_COUNT);
        assert!(save.slots.iter().all(|state| *state == SlotState::Empty));
    }
}
