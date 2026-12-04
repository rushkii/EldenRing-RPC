use crate::save::slot::CharacterSlot;
use crate::save::SaveFile;

pub const DEFAULT_TEXT_TEMPLATE: &str =
    "[slot {slot}] {name} | Lv {level} | Runes {runes} | {map} | {playtime}";

const NO_ACTIVE_CHARACTER: &str = "no active character";
const MILLISECONDS_PER_MINUTE: u64 = 60_000;
const MINUTES_PER_HOUR: u64 = 60;
const CONTROL_CHARACTER_REPLACEMENT: char = '?';

pub fn text_line(save: &SaveFile, active_slot: Option<usize>, template: &str) -> String {
    match active_slot.and_then(|slot_index| save.slot(slot_index)) {
        Some(slot) => render_template(template, slot),
        None => NO_ACTIVE_CHARACTER.to_string(),
    }
}

/// Unknown keys and malformed braces are copied through unchanged. Control
/// characters in values become `?` so each change stays on one line.
pub fn render_template(template: &str, slot: &CharacterSlot) -> String {
    let mut rendered = String::with_capacity(template.len());
    let mut remaining = template;

    while let Some(open_index) = remaining.find('{') {
        rendered.push_str(&remaining[..open_index]);
        let after_open = &remaining[open_index + 1..];
        let value = after_open.find('}').and_then(|close_index| {
            placeholder_value(slot, &after_open[..close_index])
                .map(|value| (close_index, without_control_characters(&value)))
        });
        match value {
            Some((close_index, value)) => {
                rendered.push_str(&value);
                remaining = &after_open[close_index + 1..];
            }
            None => {
                rendered.push('{');
                remaining = after_open;
            }
        }
    }
    rendered.push_str(remaining);
    rendered
}

fn without_control_characters(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_control() {
                CONTROL_CHARACTER_REPLACEMENT
            } else {
                character
            }
        })
        .collect()
}

fn format_playtime(play_time_ms: u64) -> String {
    let total_minutes = play_time_ms / MILLISECONDS_PER_MINUTE;
    format!(
        "{}h {}m",
        total_minutes / MINUTES_PER_HOUR,
        total_minutes % MINUTES_PER_HOUR
    )
}

fn placeholder_value(slot: &CharacterSlot, key: &str) -> Option<String> {
    let stats = &slot.stats;
    let attributes = &stats.attributes;
    let buildup = &stats.buildup;
    let value = match key {
        "slot" => slot.slot_index.to_string(),
        "name" => stats.name.clone(),
        "level" => stats.level.to_string(),
        "runes" => stats.runes.to_string(),
        "runes_memory" => stats.runes_memory.to_string(),
        "map" => slot.map_id.to_string(),
        "playtime" => format_playtime(slot.play_time_ms),
        "version" => slot.version.to_string(),
        "vigor" => attributes.vigor.to_string(),
        "mind" => attributes.mind.to_string(),
        "endurance" => attributes.endurance.to_string(),
        "strength" => attributes.strength.to_string(),
        "dexterity" => attributes.dexterity.to_string(),
        "intelligence" => attributes.intelligence.to_string(),
        "faith" => attributes.faith.to_string(),
        "arcane" => attributes.arcane.to_string(),
        "hp" => stats.hp.current.to_string(),
        "hp_max" => stats.hp.max.to_string(),
        "hp_base_max" => stats.hp.base_max.to_string(),
        "fp" => stats.fp.current.to_string(),
        "fp_max" => stats.fp.max.to_string(),
        "fp_base_max" => stats.fp.base_max.to_string(),
        "stamina" => stats.stamina.current.to_string(),
        "stamina_max" => stats.stamina.max.to_string(),
        "stamina_base_max" => stats.stamina.base_max.to_string(),
        "buildup_poison" => buildup.poison.to_string(),
        "buildup_rot" => buildup.rot.to_string(),
        "buildup_bleed" => buildup.bleed.to_string(),
        "buildup_death" => buildup.death.to_string(),
        "buildup_frost" => buildup.frost.to_string(),
        "buildup_sleep" => buildup.sleep.to_string(),
        "buildup_madness" => buildup.madness.to_string(),
        "chr_type" => stats.chr_type.to_string(),
        "body_type" => stats.body_type.to_string(),
        "archetype" => stats.archetype.to_string(),
        "voice_type" => stats.voice_type.to_string(),
        "starting_gift" => stats.starting_gift.to_string(),
        "memory_stones" => stats.memory_stones.to_string(),
        "extra_talisman_slots" => stats.extra_talisman_slots.to_string(),
        "summon_spirit_level" => stats.summon_spirit_level.to_string(),
        "total_summons" => stats.total_summons.to_string(),
        "coop_successes" => stats.coop_successes.to_string(),
        "invasion_successes" => stats.invasion_successes.to_string(),
        "invaders_killed" => stats.invaders_killed.to_string(),
        "scadutree_blessing" => stats.scadutree_blessing.to_string(),
        "revered_spirit_ash_blessing" => stats.revered_spirit_ash_blessing.to_string(),
        "great_rune_active" => stats.great_rune_active.to_string(),
        "max_crimson_flasks" => stats.max_crimson_flasks.to_string(),
        "max_cerulean_flasks" => stats.max_cerulean_flasks.to_string(),
        _ => return None,
    };
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::test_fixture::load_fixture;

    fn fixture_save() -> Option<SaveFile> {
        let fixture_bytes = load_fixture()?;
        Some(SaveFile::parse(&fixture_bytes).expect("fixture parses"))
    }

    #[test]
    fn default_template_matches_example() {
        let Some(save) = fixture_save() else { return };
        assert_eq!(
            text_line(&save, Some(1), DEFAULT_TEXT_TEMPLATE),
            "[slot 1] Kiizuha | Lv 126 | Runes 76851 | m60_49_53_00 | 63h 48m"
        );
    }

    #[test]
    fn unknown_placeholder_is_kept() {
        let Some(save) = fixture_save() else { return };
        let slot = save.slot(1).expect("slot 1");
        assert_eq!(render_template("{name} {foo}", slot), "Kiizuha {foo}");
    }

    #[test]
    fn malformed_template_is_literal() {
        let Some(save) = fixture_save() else { return };
        let slot = save.slot(1).expect("slot 1");
        assert_eq!(render_template("{} {name", slot), "{} {name");
        assert_eq!(render_template("}{level}", slot), "}126");
    }

    #[test]
    fn no_active_character() {
        let Some(save) = fixture_save() else { return };
        assert_eq!(
            text_line(&save, None, DEFAULT_TEXT_TEMPLATE),
            "no active character"
        );
    }

    #[test]
    fn playtime_minutes_are_not_padded() {
        assert_eq!(format_playtime(63 * 3_600_000 + 8 * 60_000), "63h 8m");
    }

    #[test]
    fn control_characters_in_values_are_replaced() {
        assert_eq!(without_control_characters("Ki\nzu\r\t\u{1b}"), "Ki?zu???");
        let Some(save) = fixture_save() else { return };
        let mut slot = save.slot(1).expect("slot 1").clone();
        slot.stats.name = "Ki\nzu".to_string();
        assert_eq!(render_template("{name} Lv {level}", &slot), "Ki?zu Lv 126");
    }
}
