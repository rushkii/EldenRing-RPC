use super::player::PlayerStats;
use super::slot::CharacterSlot;
use super::types::{Attributes, Gauge, MapId, StatusBuildup};
use crate::place_names::place_name;

const SYNTHETIC_SLOT_VERSION: u32 = 262;
const LEVEL_ATTRIBUTE_BASE: u32 = 79;
const ATTRIBUTE_COUNT: u32 = 8;

/// A slot with plain literal values, so tests do not depend on a real save.
pub(crate) fn synthetic_slot(name: &str, level: u32, play_time_ms: u64) -> CharacterSlot {
    let other_attribute_total = ATTRIBUTE_COUNT - 1;
    let gauge = || Gauge {
        current: 0,
        max: 0,
        base_max: 0,
    };
    CharacterSlot {
        slot_index: 0,
        version: SYNTHETIC_SLOT_VERSION,
        map_id: MapId([0; 4]),
        place: place_name(MapId([0; 4])),
        play_time_ms,
        stats: PlayerStats {
            name: name.to_string(),
            level,
            runes: 1234,
            runes_memory: 0,
            hp: gauge(),
            fp: gauge(),
            stamina: gauge(),
            attributes: Attributes {
                vigor: level + LEVEL_ATTRIBUTE_BASE - other_attribute_total,
                mind: 1,
                endurance: 1,
                strength: 1,
                dexterity: 1,
                intelligence: 1,
                faith: 1,
                arcane: 1,
            },
            buildup: StatusBuildup {
                poison: 0,
                rot: 0,
                bleed: 0,
                death: 0,
                frost: 0,
                sleep: 0,
                madness: 0,
            },
            chr_type: 0,
            body_type: 0,
            archetype: 0,
            voice_type: 0,
            starting_gift: 0,
            memory_stones: 0,
            extra_talisman_slots: 0,
            summon_spirit_level: 0,
            total_summons: 0,
            coop_successes: 0,
            invasion_successes: 0,
            invaders_killed: 0,
            scadutree_blessing: 0,
            revered_spirit_ash_blessing: 0,
            great_rune_active: false,
            max_crimson_flasks: 0,
            max_cerulean_flasks: 0,
        },
    }
}
