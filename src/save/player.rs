use super::error::ParseError;
use super::reader::SaveReader;
use super::types::{Attributes, Gauge, StatusBuildup};
use serde::Serialize;

pub const PLAYER_GAME_DATA_SIZE: usize = 0x1B0;

const HP_OFFSET: usize = 0x08;
const FP_OFFSET: usize = 0x14;
const STAMINA_OFFSET: usize = 0x24;
const ATTRIBUTES_OFFSET: usize = 0x34;
const LEVEL_OFFSET: usize = 0x60;
const RUNES_OFFSET: usize = 0x64;
const RUNES_MEMORY_OFFSET: usize = 0x68;
const BUILDUP_OFFSET: usize = 0x70;
const CHR_TYPE_OFFSET: usize = 0x90;
const NAME_OFFSET: usize = 0x94;
const NAME_CHAR_COUNT: usize = 16;
const BODY_TYPE_OFFSET: usize = 0xB6;
const ARCHETYPE_OFFSET: usize = 0xB7;
const VOICE_TYPE_OFFSET: usize = 0xBA;
const STARTING_GIFT_OFFSET: usize = 0xBB;
const MEMORY_STONES_OFFSET: usize = 0xBD;
const EXTRA_TALISMAN_SLOTS_OFFSET: usize = 0xBE;
const SUMMON_SPIRIT_LEVEL_OFFSET: usize = 0xBF;
const TOTAL_SUMMONS_OFFSET: usize = 0xC0;
const COOP_SUCCESSES_OFFSET: usize = 0xC4;
const INVASION_SUCCESSES_OFFSET: usize = 0xE8;
const INVADERS_KILLED_OFFSET: usize = 0xF0;
const SCADUTREE_BLESSING_OFFSET: usize = 0xF4;
const REVERED_SPIRIT_ASH_BLESSING_OFFSET: usize = 0xF5;
const GREAT_RUNE_ACTIVE_OFFSET: usize = 0xF7;
const MAX_CRIMSON_FLASKS_OFFSET: usize = 0xF9;
const MAX_CERULEAN_FLASKS_OFFSET: usize = 0xFA;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlayerStats {
    pub name: String,
    pub level: u32,
    pub runes: u32,
    pub runes_memory: u32,
    pub hp: Gauge,
    pub fp: Gauge,
    pub stamina: Gauge,
    pub attributes: Attributes,
    pub buildup: StatusBuildup,
    pub chr_type: u32,
    pub body_type: u8,
    pub archetype: u8,
    pub voice_type: u8,
    pub starting_gift: u8,
    pub memory_stones: u8,
    pub extra_talisman_slots: u8,
    pub summon_spirit_level: u8,
    pub total_summons: u32,
    pub coop_successes: u32,
    pub invasion_successes: u32,
    pub invaders_killed: u32,
    pub scadutree_blessing: u8,
    pub revered_spirit_ash_blessing: u8,
    pub great_rune_active: bool,
    pub max_crimson_flasks: u8,
    pub max_cerulean_flasks: u8,
}

/// Consumes exactly `PLAYER_GAME_DATA_SIZE` bytes from `reader`.
pub fn parse_player_stats(reader: &mut SaveReader) -> Result<PlayerStats, ParseError> {
    let start_position = reader.position();
    let block_bytes = reader.bytes(PLAYER_GAME_DATA_SIZE)?;
    let mut fields = SaveReader::new(block_bytes, "player_game_data", start_position);

    fields.seek(HP_OFFSET);
    let hp = read_gauge(&mut fields)?;
    fields.seek(FP_OFFSET);
    let fp = read_gauge(&mut fields)?;
    fields.seek(STAMINA_OFFSET);
    let stamina = read_gauge(&mut fields)?;

    fields.seek(ATTRIBUTES_OFFSET);
    let attributes = Attributes {
        vigor: fields.u32()?,
        mind: fields.u32()?,
        endurance: fields.u32()?,
        strength: fields.u32()?,
        dexterity: fields.u32()?,
        intelligence: fields.u32()?,
        faith: fields.u32()?,
        arcane: fields.u32()?,
    };

    fields.seek(LEVEL_OFFSET);
    let level = fields.u32()?;
    fields.seek(RUNES_OFFSET);
    let runes = fields.u32()?;
    fields.seek(RUNES_MEMORY_OFFSET);
    let runes_memory = fields.u32()?;

    fields.seek(BUILDUP_OFFSET);
    let buildup = StatusBuildup {
        poison: fields.u32()?,
        rot: fields.u32()?,
        bleed: fields.u32()?,
        death: fields.u32()?,
        frost: fields.u32()?,
        sleep: fields.u32()?,
        madness: fields.u32()?,
    };

    fields.seek(CHR_TYPE_OFFSET);
    let chr_type = fields.u32()?;
    fields.seek(NAME_OFFSET);
    let name = fields.utf16_name(NAME_CHAR_COUNT)?;

    Ok(PlayerStats {
        name,
        level,
        runes,
        runes_memory,
        hp,
        fp,
        stamina,
        attributes,
        buildup,
        chr_type,
        body_type: u8_at(&mut fields, BODY_TYPE_OFFSET)?,
        archetype: u8_at(&mut fields, ARCHETYPE_OFFSET)?,
        voice_type: u8_at(&mut fields, VOICE_TYPE_OFFSET)?,
        starting_gift: u8_at(&mut fields, STARTING_GIFT_OFFSET)?,
        memory_stones: u8_at(&mut fields, MEMORY_STONES_OFFSET)?,
        extra_talisman_slots: u8_at(&mut fields, EXTRA_TALISMAN_SLOTS_OFFSET)?,
        summon_spirit_level: u8_at(&mut fields, SUMMON_SPIRIT_LEVEL_OFFSET)?,
        total_summons: u32_at(&mut fields, TOTAL_SUMMONS_OFFSET)?,
        coop_successes: u32_at(&mut fields, COOP_SUCCESSES_OFFSET)?,
        invasion_successes: u32_at(&mut fields, INVASION_SUCCESSES_OFFSET)?,
        invaders_killed: u32_at(&mut fields, INVADERS_KILLED_OFFSET)?,
        scadutree_blessing: u8_at(&mut fields, SCADUTREE_BLESSING_OFFSET)?,
        revered_spirit_ash_blessing: u8_at(&mut fields, REVERED_SPIRIT_ASH_BLESSING_OFFSET)?,
        great_rune_active: u8_at(&mut fields, GREAT_RUNE_ACTIVE_OFFSET)? != 0,
        max_crimson_flasks: u8_at(&mut fields, MAX_CRIMSON_FLASKS_OFFSET)?,
        max_cerulean_flasks: u8_at(&mut fields, MAX_CERULEAN_FLASKS_OFFSET)?,
    })
}

fn read_gauge(reader: &mut SaveReader) -> Result<Gauge, ParseError> {
    Ok(Gauge {
        current: reader.u32()?,
        max: reader.u32()?,
        base_max: reader.u32()?,
    })
}

fn u8_at(reader: &mut SaveReader, offset: usize) -> Result<u8, ParseError> {
    reader.seek(offset);
    reader.u8()
}

fn u32_at(reader: &mut SaveReader, offset: usize) -> Result<u32, ParseError> {
    reader.seek(offset);
    reader.u32()
}
