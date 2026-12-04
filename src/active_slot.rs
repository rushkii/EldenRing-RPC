use crate::{
    save::{
        bnd4::{slot_data, SLOT_COUNT},
        SaveFile, SlotState,
    },
    snapshot::content_hash,
};

#[derive(Default)]
pub struct ActiveSlotTracker {
    previous_slot_hashes: Option<Vec<u64>>,
    last_active_slot: Option<usize>,
}

impl ActiveSlotTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Lowest parsed slot whose data changed since the last call; otherwise the
    /// previously detected slot while it is still parsed (the game may rewrite
    /// only USER_DATA_10, e.g. after a settings change); otherwise the parsed
    /// slot with the most play time.
    pub fn update(&mut self, save_bytes: &[u8], save: &SaveFile) -> Option<usize> {
        let current_hashes: Vec<u64> = (0..SLOT_COUNT)
            .map(|slot_index| content_hash(slot_data(save_bytes, slot_index)))
            .collect();
        let previous_hashes = self.previous_slot_hashes.replace(current_hashes.clone());

        let changed_slot = previous_hashes.and_then(|previous| {
            save.slots
                .iter()
                .enumerate()
                .find(|(slot_index, state)| {
                    matches!(state, SlotState::Parsed(_))
                        && previous.get(*slot_index) != current_hashes.get(*slot_index)
                })
                .map(|(slot_index, _)| slot_index)
        });
        let still_parsed_last_slot = self
            .last_active_slot
            .filter(|&slot_index| save.slot(slot_index).is_some());

        let active_slot = changed_slot
            .or(still_parsed_last_slot)
            .or_else(|| most_played_slot(save));
        self.last_active_slot = active_slot;
        active_slot
    }
}

fn most_played_slot(save: &SaveFile) -> Option<usize> {
    save.slots
        .iter()
        .enumerate()
        .filter_map(|(slot_index, state)| match state {
            SlotState::Parsed(slot) => Some((slot_index, slot.play_time_ms)),
            _ => None,
        })
        .max_by_key(|(_, play_time_ms)| *play_time_ms)
        .map(|(slot_index, _)| slot_index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::{bnd4::slot_data_offset, test_fixture::load_fixture};

    #[test]
    fn tracks_changed_slot_then_keeps_it() {
        let Some(original_bytes) = load_fixture() else {
            return;
        };
        let save = SaveFile::parse(&original_bytes).unwrap();
        let mut tracker = ActiveSlotTracker::new();

        assert_eq!(tracker.update(&original_bytes, &save), Some(1));

        let mut modified_bytes = original_bytes.clone();
        modified_bytes[slot_data_offset(0) + 100] ^= 0xFF;
        assert_eq!(tracker.update(&modified_bytes, &save), Some(0));

        assert_eq!(tracker.update(&modified_bytes, &save), Some(0));
    }

    #[test]
    fn last_slot_no_longer_parsed_falls_back_to_most_played() {
        let Some(original_bytes) = load_fixture() else {
            return;
        };
        let save = SaveFile::parse(&original_bytes).unwrap();
        let mut tracker = ActiveSlotTracker::new();
        tracker.update(&original_bytes, &save);

        let mut modified_bytes = original_bytes.clone();
        modified_bytes[slot_data_offset(0) + 100] ^= 0xFF;
        assert_eq!(tracker.update(&modified_bytes, &save), Some(0));

        let mut save_with_corrupt_slot_0 = save.clone();
        save_with_corrupt_slot_0.slots[0] = SlotState::Corrupt;
        assert_eq!(
            tracker.update(&modified_bytes, &save_with_corrupt_slot_0),
            Some(1)
        );
    }

    #[test]
    fn no_parsed_slot_is_none() {
        let Some(original_bytes) = load_fixture() else {
            return;
        };
        let mut save = SaveFile::parse(&original_bytes).unwrap();
        save.slots = vec![SlotState::Empty; SLOT_COUNT];
        assert_eq!(
            ActiveSlotTracker::new().update(&original_bytes, &save),
            None
        );
    }
}
