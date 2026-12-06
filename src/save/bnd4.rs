use md5::{Digest, Md5};

use super::error::{ParseError, ParseErrorKind};
use super::reader::SaveReader;

pub const SAVE_FILE_SIZE: usize = 0x1BA03D0;
pub const SLOT_COUNT: usize = 10;
pub const SLOT_DATA_SIZE: usize = 0x280000;
pub const SLOT_STRIDE: usize = 0x280010;
pub const FIRST_SLOT_CHECKSUM_OFFSET: usize = 0x300;
pub const USER_DATA_10_CHECKSUM_OFFSET: usize = 0x19003A0;
pub const USER_DATA_10_SIZE: usize = 0x60000;

const BND4_MAGIC: &[u8; 4] = b"BND4";
const ENTRY_COUNT_OFFSET: usize = 0x0C;
const EXPECTED_ENTRY_COUNT: u32 = 12;
pub const CHECKSUM_SIZE: usize = 0x10;
const BLOCK: &str = "BND4";

pub fn validate_container(save_bytes: &[u8]) -> Result<(), ParseError> {
    if save_bytes.len() != SAVE_FILE_SIZE {
        return Err(ParseError {
            block: BLOCK,
            offset: 0,
            kind: ParseErrorKind::WrongFileSize {
                actual: save_bytes.len(),
            },
        });
    }
    let mut reader = SaveReader::new(save_bytes, BLOCK, 0);
    if reader.bytes(BND4_MAGIC.len())? != BND4_MAGIC {
        return Err(ParseError {
            block: BLOCK,
            offset: 0,
            kind: ParseErrorKind::BadMagic,
        });
    }
    reader.seek(ENTRY_COUNT_OFFSET);
    let entry_count = reader.u32()?;
    if entry_count != EXPECTED_ENTRY_COUNT {
        return Err(ParseError {
            block: BLOCK,
            offset: ENTRY_COUNT_OFFSET,
            kind: ParseErrorKind::LayoutMismatch(format!(
                "expected {EXPECTED_ENTRY_COUNT} entries, found {entry_count}"
            )),
        });
    }
    Ok(())
}

pub fn slot_data_offset(slot_index: usize) -> usize {
    FIRST_SLOT_CHECKSUM_OFFSET
        .saturating_add(CHECKSUM_SIZE)
        .saturating_add(slot_index.saturating_mul(SLOT_STRIDE))
}

/// Empty when `slot_index >= SLOT_COUNT` or the buffer is too short.
pub fn slot_data(save_bytes: &[u8], slot_index: usize) -> &[u8] {
    if slot_index >= SLOT_COUNT {
        return &[];
    }
    let start = slot_data_offset(slot_index);
    save_bytes.get(start..start + SLOT_DATA_SIZE).unwrap_or(&[])
}

/// Starts at the entry's MD5, so the slice is `CHECKSUM_SIZE + USER_DATA_10_SIZE` long.
/// Empty when the buffer is too short.
pub fn user_data_10(save_bytes: &[u8]) -> &[u8] {
    save_bytes
        .get(
            USER_DATA_10_CHECKSUM_OFFSET
                ..USER_DATA_10_CHECKSUM_OFFSET + CHECKSUM_SIZE + USER_DATA_10_SIZE,
        )
        .unwrap_or(&[])
}

/// The MD5 sits at `checksum_offset` and covers the `data_len` bytes right after it.
pub fn checksum_matches(save_bytes: &[u8], checksum_offset: usize, data_len: usize) -> bool {
    let data_start = checksum_offset.saturating_add(CHECKSUM_SIZE);
    let Some(data_end) = data_start.checked_add(data_len) else {
        return false;
    };
    let (Some(stored), Some(covered)) = (
        save_bytes.get(checksum_offset..data_start),
        save_bytes.get(data_start..data_end),
    ) else {
        return false;
    };
    Md5::digest(covered).as_slice() == stored
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::test_fixture::load_fixture;

    #[test]
    fn rejects_wrong_size() {
        let error = validate_container(&[0; 100]).unwrap_err();
        assert_eq!(error.kind, ParseErrorKind::WrongFileSize { actual: 100 });
    }

    #[test]
    fn rejects_bad_magic() {
        let error = validate_container(&vec![0; SAVE_FILE_SIZE]).unwrap_err();
        assert_eq!(error.kind, ParseErrorKind::BadMagic);
    }

    #[test]
    fn rejects_wrong_entry_count() {
        let mut save_bytes = vec![0; SAVE_FILE_SIZE];
        save_bytes[..4].copy_from_slice(BND4_MAGIC);
        let error = validate_container(&save_bytes).unwrap_err();
        assert!(matches!(error.kind, ParseErrorKind::LayoutMismatch(_)));
    }

    #[test]
    fn checksum_detects_change() {
        let checksum_offset = 8;
        let mut save_bytes = vec![0u8; checksum_offset + CHECKSUM_SIZE + 32];
        for (index, byte) in save_bytes[checksum_offset + CHECKSUM_SIZE..]
            .iter_mut()
            .enumerate()
        {
            *byte = index as u8;
        }
        let digest = Md5::digest(&save_bytes[checksum_offset + CHECKSUM_SIZE..]);
        save_bytes[checksum_offset..checksum_offset + CHECKSUM_SIZE].copy_from_slice(&digest);
        assert!(checksum_matches(&save_bytes, checksum_offset, 32));

        save_bytes[checksum_offset + CHECKSUM_SIZE + 5] ^= 1;
        assert!(!checksum_matches(&save_bytes, checksum_offset, 32));
    }

    #[test]
    fn checksum_out_of_range_is_false() {
        assert!(!checksum_matches(&[0; 20], 8, 32));
        assert!(!checksum_matches(&[0; 20], usize::MAX, 32));
    }

    #[test]
    fn slot_offsets_match_spec() {
        assert_eq!(slot_data_offset(0), 0x310);
        assert_eq!(slot_data_offset(9), 0x310 + 9 * 0x280010);
    }

    #[test]
    fn slot_data_and_user_data_10_never_panic_on_bad_input() {
        assert!(slot_data(&[0; 100], 0).is_empty());
        assert!(slot_data(&vec![0; SAVE_FILE_SIZE], SLOT_COUNT).is_empty());
        assert!(slot_data(&[0; 100], usize::MAX).is_empty());
        assert!(user_data_10(&[0; 100]).is_empty());
    }

    #[test]
    fn fixture_container_and_checksums_are_valid() {
        let Some(save_bytes) = load_fixture() else {
            return;
        };
        validate_container(&save_bytes).unwrap();
        for slot_index in [0, 1] {
            let checksum_offset = FIRST_SLOT_CHECKSUM_OFFSET + slot_index * SLOT_STRIDE;
            assert!(checksum_matches(
                &save_bytes,
                checksum_offset,
                SLOT_DATA_SIZE
            ));
            assert_eq!(slot_data(&save_bytes, slot_index).len(), SLOT_DATA_SIZE);
        }
        assert!(checksum_matches(
            &save_bytes,
            USER_DATA_10_CHECKSUM_OFFSET,
            USER_DATA_10_SIZE
        ));
        assert_eq!(
            user_data_10(&save_bytes).len(),
            CHECKSUM_SIZE + USER_DATA_10_SIZE
        );
    }
}
