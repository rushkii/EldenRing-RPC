use serde::Serialize;

use crate::save::SaveFile;

pub const JSON_SCHEMA_VERSION: u32 = 1;

#[derive(Serialize)]
struct SaveChangedEvent<'a> {
    schema_version: u32,
    event: &'static str,
    active_slot: Option<usize>,
    save: &'a SaveFile,
}

#[derive(Serialize)]
struct ErrorEvent<'a> {
    schema_version: u32,
    event: &'static str,
    message: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonStyle {
    Compact,
    Pretty,
}

fn render<T: Serialize>(event: &T, style: JsonStyle) -> String {
    match style {
        JsonStyle::Compact => serde_json::to_string(event),
        JsonStyle::Pretty => serde_json::to_string_pretty(event),
    }
    .expect("event serializes to JSON")
}

pub fn save_changed_json(save: &SaveFile, active_slot: Option<usize>, style: JsonStyle) -> String {
    let event = SaveChangedEvent {
        schema_version: JSON_SCHEMA_VERSION,
        event: "save_changed",
        active_slot,
        save,
    };
    render(&event, style)
}

pub fn error_json(message: &str, style: JsonStyle) -> String {
    let event = ErrorEvent {
        schema_version: JSON_SCHEMA_VERSION,
        event: "error",
        message,
    };
    render(&event, style)
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::place_names::place_name;
    use crate::save::{
        test_fixture::load_fixture, test_slot::synthetic_slot, types::MapId, SlotState,
    };

    fn fixture_save() -> Option<SaveFile> {
        let fixture_bytes = load_fixture()?;
        Some(SaveFile::parse(&fixture_bytes).expect("fixture parses"))
    }

    #[test]
    fn parsed_slot_has_place_fields() {
        let mut slot = synthetic_slot("Kiizuha", 126, 0);
        slot.map_id = MapId([0, 38, 51, 60]);
        slot.place = place_name(slot.map_id);
        let value = serde_json::to_value(&slot).expect("slot serializes");
        assert_eq!(value["map_id"], "m60_51_38_00");
        assert_eq!(value["region"], "Caelid");
        assert_eq!(value["area"], "West Radahn Arena");
        assert_eq!(value["place"], "Caelid - West Radahn Arena");
    }

    #[test]
    fn json_is_single_line_and_valid() {
        let Some(save) = fixture_save() else { return };
        let line = save_changed_json(&save, Some(1), JsonStyle::Compact);
        assert!(!line.contains('\n'));
        let value: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(value["schema_version"], 1);
        assert_eq!(value["event"], "save_changed");
        assert_eq!(value["active_slot"], 1);
        assert_eq!(value["save"]["slots"][1]["state"], "parsed");
        assert_eq!(value["save"]["slots"][1]["stats"]["level"], 126);
        assert_eq!(value["save"]["slots"][2]["state"], "empty");
        assert_eq!(value["save"]["slots"][1]["map_id"], "m60_49_53_00");
    }

    #[test]
    fn json_escapes_names() {
        let Some(mut save) = fixture_save() else {
            return;
        };
        let SlotState::Parsed(slot) = &mut save.slots[1] else {
            panic!("slot 1 is parsed");
        };
        slot.stats.name = "Ki\"zu\\ha 名".to_string();
        let line = save_changed_json(&save, None, JsonStyle::Compact);
        let value: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(value["active_slot"], Value::Null);
        assert_eq!(value["save"]["slots"][1]["stats"]["name"], "Ki\"zu\\ha 名");
    }

    #[test]
    fn failed_slot_shape() {
        use crate::save::error::{ParseError, ParseErrorKind};
        let Some(mut save) = fixture_save() else {
            return;
        };
        save.slots[0] = SlotState::Failed(ParseError {
            block: "slot_header",
            offset: 16,
            kind: ParseErrorKind::BadMagic,
        });
        let value: Value =
            serde_json::from_str(&save_changed_json(&save, None, JsonStyle::Compact)).unwrap();
        let failed = &value["save"]["slots"][0];
        assert_eq!(failed["state"], "failed");
        assert_eq!(failed["block"], "slot_header");
        assert_eq!(failed["offset"], 16);
        assert_eq!(failed["message"], "bad magic");
    }

    #[test]
    fn pretty_and_compact_have_same_payload() {
        let Some(save) = fixture_save() else { return };
        let compact = save_changed_json(&save, Some(1), JsonStyle::Compact);
        let pretty = save_changed_json(&save, Some(1), JsonStyle::Pretty);
        assert!(pretty.starts_with("{\n  \"schema_version\": 1"));
        assert!(pretty.contains('\n'));
        assert_eq!(
            serde_json::from_str::<Value>(&pretty).unwrap(),
            serde_json::from_str::<Value>(&compact).unwrap()
        );
    }

    #[test]
    fn pretty_error_json_is_multiline() {
        let pretty = error_json("bad", JsonStyle::Pretty);
        assert!(pretty.contains('\n'));
        let value: Value = serde_json::from_str(&pretty).unwrap();
        assert_eq!(value["event"], "error");
    }

    #[test]
    fn error_json_shape() {
        let value: Value = serde_json::from_str(&error_json("bad", JsonStyle::Compact)).unwrap();
        assert_eq!(value["event"], "error");
        assert_eq!(value["message"], "bad");
        assert_eq!(value["schema_version"], 1);
    }
}
