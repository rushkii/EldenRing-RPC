//! What the Stdout page shows, without any GPUI types, so it can be tested.

use crate::output::{
    text::{TemplateSegment, PLACEHOLDER_GROUPS},
    OutputMode,
};

pub const OUTPUT_MODES: [OutputMode; 3] =
    [OutputMode::Text, OutputMode::Json, OutputMode::PrettyJson];

pub fn output_mode_index(output_mode: OutputMode) -> usize {
    OUTPUT_MODES
        .iter()
        .position(|candidate| *candidate == output_mode)
        .unwrap_or(0)
}

#[derive(Debug, PartialEq, Eq)]
pub struct PlaceholderCounts {
    pub total: usize,
    pub unknown: usize,
}

pub fn placeholder_counts(segments: &[TemplateSegment]) -> PlaceholderCounts {
    let unknown = unknown_placeholders(segments).count();
    let resolved = segments
        .iter()
        .filter(|segment| matches!(segment, TemplateSegment::Resolved { .. }))
        .count();
    PlaceholderCounts {
        total: resolved + unknown,
        unknown,
    }
}

/// `None` when every placeholder is known.
pub fn unknown_placeholder_alert(segments: &[TemplateSegment]) -> Option<String> {
    let unknown: Vec<&str> = unknown_placeholders(segments).collect();
    match unknown.as_slice() {
        [] => None,
        [single] => Some(format!(
            "Unknown placeholder {single}. It prints literally."
        )),
        several => Some(format!(
            "Unknown placeholders {}. They print literally.",
            several.join(", ")
        )),
    }
}

/// Groups whose keys contain `filter` (case-insensitive); empty groups are dropped.
pub fn filtered_groups(filter: &str) -> Vec<(&'static str, Vec<&'static str>)> {
    let filter = filter.trim().to_lowercase();
    PLACEHOLDER_GROUPS
        .iter()
        .map(|group| {
            let keys: Vec<&'static str> = group
                .keys
                .iter()
                .copied()
                .filter(|key| key.contains(filter.as_str()))
                .collect();
            (group.name, keys)
        })
        .filter(|(_, keys)| !keys.is_empty())
        .collect()
}

pub fn placeholder_key_count() -> usize {
    PLACEHOLDER_GROUPS
        .iter()
        .map(|group| group.keys.len())
        .sum()
}

pub fn with_placeholder_appended(template: &str, key: &str) -> String {
    format!("{template}{{{key}}}")
}

fn unknown_placeholders(segments: &[TemplateSegment]) -> impl Iterator<Item = &str> {
    segments.iter().filter_map(|segment| match segment {
        TemplateSegment::Unknown(text) => Some(text.as_str()),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolved(key: &str) -> TemplateSegment {
        TemplateSegment::Resolved {
            key: key.to_string(),
            value: "1".to_string(),
        }
    }

    #[test]
    fn output_modes_map_to_tab_indexes_in_order() {
        for (index, output_mode) in OUTPUT_MODES.into_iter().enumerate() {
            assert_eq!(output_mode_index(output_mode), index);
        }
    }

    #[test]
    fn counts_every_placeholder_and_the_unknown_ones() {
        let segments = [
            TemplateSegment::Literal("Lv ".to_string()),
            resolved("level"),
            TemplateSegment::Unknown("{foo}".to_string()),
        ];

        assert_eq!(
            placeholder_counts(&segments),
            PlaceholderCounts {
                total: 2,
                unknown: 1
            }
        );
    }

    #[test]
    fn alert_names_unknown_placeholders() {
        assert_eq!(unknown_placeholder_alert(&[resolved("level")]), None);
        assert_eq!(
            unknown_placeholder_alert(&[TemplateSegment::Unknown("{foo}".to_string())]).as_deref(),
            Some("Unknown placeholder {foo}. It prints literally.")
        );
        assert_eq!(
            unknown_placeholder_alert(&[
                TemplateSegment::Unknown("{foo}".to_string()),
                TemplateSegment::Unknown("{bar}".to_string()),
            ])
            .as_deref(),
            Some("Unknown placeholders {foo}, {bar}. They print literally.")
        );
    }

    #[test]
    fn filter_matches_key_substrings_and_hides_empty_groups() {
        let groups = filtered_groups("  HP_ma ");

        assert_eq!(groups, vec![("Gauges", vec!["hp_max"])]);
        assert!(filtered_groups("no such key").is_empty());
        assert_eq!(filtered_groups("").len(), PLACEHOLDER_GROUPS.len());
    }

    #[test]
    fn key_count_comes_from_the_formatter() {
        assert_eq!(placeholder_key_count(), 49);
    }

    #[test]
    fn appends_the_key_in_braces() {
        assert_eq!(with_placeholder_appended("Lv ", "level"), "Lv {level}");
    }
}
