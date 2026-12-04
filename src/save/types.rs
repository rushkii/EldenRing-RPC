use std::fmt;

/// Stored as `[DD, CC, BB, AA]`, displayed as `mAA_BB_CC_DD`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapId(pub [u8; 4]);

impl fmt::Display for MapId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [area_dd, area_cc, area_bb, area_aa] = self.0;
        write!(
            formatter,
            "m{area_aa}_{area_bb:02}_{area_cc:02}_{area_dd:02}"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_id_display() {
        assert_eq!(MapId([0x00, 0x27, 0x33, 0x3C]).to_string(), "m60_51_39_00");
    }
}
