use std::fmt;

use serde::{Serialize, Serializer};

/// Stored as `[DD, CC, BB, AA]`, displayed as `mAA_BB_CC_DD`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MapId(pub [u8; 4]);

impl Serialize for MapId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl fmt::Display for MapId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [area_dd, area_cc, area_bb, area_aa] = self.0;
        write!(
            formatter,
            "m{area_aa}_{area_bb:02}_{area_cc:02}_{area_dd:02}"
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Gauge {
    pub current: u32,
    pub max: u32,
    pub base_max: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Attributes {
    pub vigor: u32,
    pub mind: u32,
    pub endurance: u32,
    pub strength: u32,
    pub dexterity: u32,
    pub intelligence: u32,
    pub faith: u32,
    pub arcane: u32,
}

impl Attributes {
    pub fn total(&self) -> u32 {
        [
            self.vigor,
            self.mind,
            self.endurance,
            self.strength,
            self.dexterity,
            self.intelligence,
            self.faith,
            self.arcane,
        ]
        .into_iter()
        .fold(0, u32::saturating_add)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatusBuildup {
    pub poison: u32,
    pub rot: u32,
    pub bleed: u32,
    pub death: u32,
    pub frost: u32,
    pub sleep: u32,
    pub madness: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_id_display() {
        assert_eq!(MapId([0x00, 0x27, 0x33, 0x3C]).to_string(), "m60_51_39_00");
    }
}
