//! Map ID → place name, from the user's list in `docs/elden-ring-map-ids.md`.

use std::{collections::HashMap, sync::OnceLock};

use serde::Serialize;

use crate::save::types::MapId;

const MAP_LIST: &str = include_str!("../docs/elden-ring-map-ids.md");
const OPEN_WORLD_AREAS: [u8; 2] = [60, 61];
const SHADOW_REALM_AREA: u8 = 61;
/// Open-world tiles come in three sizes (`_00`, `_01`, `_02`); each size up
/// halves the grid coordinates.
const LARGEST_TILE_LEVEL: u8 = 2;
const SHADOW_REALM_FALLBACK: &str = "Realm of Shadow";
const LANDS_BETWEEN_FALLBACK: &str = "The Lands Between";
const REGION_SEPARATOR: &str = " - ";
const DESCRIPTION_SEPARATOR: char = ';';

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PlaceName {
    pub place: &'static str,
    pub region: &'static str,
    pub area: &'static str,
}

impl PlaceName {
    fn same_everywhere(text: &'static str) -> Self {
        Self {
            place: text,
            region: text,
            area: text,
        }
    }
}

pub fn place_name(map_id: MapId) -> PlaceName {
    if let Some(description) = named(map_id) {
        return split_description(description);
    }
    let [mut level, mut grid_y, mut grid_x, area] = map_id.0;
    if OPEN_WORLD_AREAS.contains(&area) {
        while level < LARGEST_TILE_LEVEL {
            level += 1;
            grid_x /= 2;
            grid_y /= 2;
            if let Some(description) = named(MapId([level, grid_y, grid_x, area])) {
                return split_description(description);
            }
        }
    }
    if area == SHADOW_REALM_AREA {
        PlaceName::same_everywhere(SHADOW_REALM_FALLBACK)
    } else {
        PlaceName::same_everywhere(LANDS_BETWEEN_FALLBACK)
    }
}

fn named(map_id: MapId) -> Option<&'static str> {
    table()
        .get(&map_id)
        .copied()
        .filter(|description| !description.is_empty())
}

fn table() -> &'static HashMap<MapId, &'static str> {
    static TABLE: OnceLock<HashMap<MapId, &'static str>> = OnceLock::new();
    TABLE.get_or_init(|| parse_table(MAP_LIST))
}

/// Rows look like `| m60_51_38_00 | Caelid - West Radahn Arena |`; any other
/// line is skipped. Rows with an empty description are kept as `""`.
fn parse_table(text: &'static str) -> HashMap<MapId, &'static str> {
    text.lines().filter_map(parse_row).collect()
}

fn parse_row(line: &'static str) -> Option<(MapId, &'static str)> {
    let cells = line.trim().strip_prefix('|')?.strip_suffix('|')?;
    let (id_cell, description_cell) = cells.split_once('|')?;
    Some((parse_map_id(id_cell.trim())?, description_cell.trim()))
}

fn parse_map_id(text: &str) -> Option<MapId> {
    let mut groups = text.strip_prefix('m')?.split('_').map(|group| {
        let is_two_digits = group.len() == 2 && group.bytes().all(|byte| byte.is_ascii_digit());
        is_two_digits.then(|| group.parse::<u8>().ok()).flatten()
    });
    let area = groups.next()??;
    let grid_x = groups.next()??;
    let grid_y = groups.next()??;
    let level = groups.next()??;
    if groups.next().is_some() {
        return None;
    }
    Some(MapId([level, grid_y, grid_x, area]))
}

fn split_description(description: &'static str) -> PlaceName {
    let first_entry = description
        .split(DESCRIPTION_SEPARATOR)
        .next()
        .unwrap_or(description)
        .trim();
    let (region, area) = first_entry
        .split_once(REGION_SEPARATOR)
        .map(|(region, area)| (region.trim(), area.trim()))
        .unwrap_or((first_entry, first_entry));
    PlaceName {
        place: description,
        region,
        area,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(text: &str) -> MapId {
        let groups: Vec<u8> = text[1..]
            .split('_')
            .map(|group| group.parse().expect("two-digit group"))
            .collect();
        MapId([groups[3], groups[2], groups[1], groups[0]])
    }

    #[test]
    fn whole_list_loads() {
        assert_eq!(table().len(), 891);
    }

    #[test]
    fn named_tile_splits() {
        let name = place_name(id("m60_51_38_00"));
        assert_eq!(name.place, "Caelid - West Radahn Arena");
        assert_eq!(name.region, "Caelid");
        assert_eq!(name.area, "West Radahn Arena");
    }

    #[test]
    fn name_without_dash_is_region_and_area() {
        let name = place_name(id("m10_00_00_00"));
        assert_eq!(
            (name.place, name.region, name.area),
            ("Stormveil Castle", "Stormveil Castle", "Stormveil Castle")
        );
    }

    #[test]
    fn several_regions_keep_the_first_area() {
        let name = split_description(
            "Gravesite Plain - Southeast Poison Swamp; Scadu Altus - Moorth Highway South",
        );
        assert_eq!(
            (name.region, name.area),
            ("Gravesite Plain", "Southeast Poison Swamp")
        );
    }

    #[test]
    fn semicolon_without_dash() {
        let name = split_description("Northwest Moonlight Altar; Liurnia Minor Erdtree");
        assert_eq!(
            (name.region, name.area),
            ("Northwest Moonlight Altar", "Northwest Moonlight Altar")
        );
        assert_eq!(
            name.place,
            "Northwest Moonlight Altar; Liurnia Minor Erdtree"
        );
    }

    #[test]
    fn unnamed_tile_climbs_two_levels() {
        // m61_21_23_01 is listed but unnamed; m61_10_11_02 is named.
        let name = place_name(id("m61_42_46_00"));
        assert_eq!(name, place_name(id("m61_10_11_02")));
        assert_eq!(name.place, "Ancient Ruins of Rauh / Enir-Ilim");
    }

    #[test]
    fn unnamed_dlc_tile_without_named_parent_is_realm_of_shadow() {
        let name = place_name(id("m61_43_40_00"));
        assert_eq!(
            (name.place, name.region, name.area),
            ("Realm of Shadow", "Realm of Shadow", "Realm of Shadow")
        );
    }

    #[test]
    fn unknown_interior_falls_back() {
        let name = place_name(id("m99_00_00_00"));
        assert_eq!(
            (name.place, name.region, name.area),
            (
                "The Lands Between",
                "The Lands Between",
                "The Lands Between"
            )
        );
    }

    #[test]
    fn malformed_rows_are_skipped() {
        let table = parse_table(
            "| ID | Description |\n|---|---|\n| m10_00_00_00 | Stormveil Castle |\n| bad | x |\n| m1_00_00_00 | y |\nm10_01_00_00 | z\n",
        );
        assert_eq!(table.len(), 1);
    }
}
