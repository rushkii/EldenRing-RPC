use super::error::{ParseError, ParseErrorKind};

pub struct SaveReader<'a> {
    bytes: &'a [u8],
    block: &'static str,
    base_offset: usize,
    cursor: usize,
}

impl<'a> SaveReader<'a> {
    pub fn new(bytes: &'a [u8], block: &'static str, base_offset: usize) -> Self {
        Self {
            bytes,
            block,
            base_offset,
            cursor: 0,
        }
    }

    pub fn position(&self) -> usize {
        self.base_offset + self.cursor
    }

    pub fn seek(&mut self, relative_offset: usize) {
        self.cursor = relative_offset;
    }

    pub fn bytes(&mut self, length: usize) -> Result<&'a [u8], ParseError> {
        let slice = self
            .cursor
            .checked_add(length)
            .and_then(|end| self.bytes.get(self.cursor..end))
            .ok_or_else(|| ParseError {
                block: self.block,
                offset: self.position(),
                kind: ParseErrorKind::UnexpectedEnd { needed: length },
            })?;
        self.cursor += length;
        Ok(slice)
    }

    pub fn skip(&mut self, length: usize) -> Result<(), ParseError> {
        self.bytes(length).map(|_| ())
    }

    pub fn u8(&mut self) -> Result<u8, ParseError> {
        Ok(self.bytes(1)?[0])
    }

    pub fn u16(&mut self) -> Result<u16, ParseError> {
        self.array().map(u16::from_le_bytes)
    }

    pub fn u32(&mut self) -> Result<u32, ParseError> {
        self.array().map(u32::from_le_bytes)
    }

    pub fn u64(&mut self) -> Result<u64, ParseError> {
        self.array().map(u64::from_le_bytes)
    }

    pub fn f32(&mut self) -> Result<f32, ParseError> {
        self.array().map(f32::from_le_bytes)
    }

    pub fn utf16_name(&mut self, char_count: usize) -> Result<String, ParseError> {
        let raw_bytes = self.bytes(char_count.saturating_mul(2))?;
        let units = raw_bytes
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .take_while(|&unit| unit != 0);
        Ok(char::decode_utf16(units)
            .map(|decoded| decoded.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect())
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], ParseError> {
        let slice = self.bytes(N)?;
        let mut array = [0u8; N];
        array.copy_from_slice(slice);
        Ok(array)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::error::ParseErrorKind;

    const BASE_OFFSET: usize = 0x100;

    fn utf16_field(units: &[u16], total_bytes: usize) -> Vec<u8> {
        let mut field: Vec<u8> = units.iter().flat_map(|unit| unit.to_le_bytes()).collect();
        field.resize(total_bytes, 0);
        field
    }

    #[test]
    fn reads_little_endian_values() {
        let bytes = [0x01, 0x00, 0x00, 0x00, 0xFF];
        let mut reader = SaveReader::new(&bytes, "test", BASE_OFFSET);
        assert_eq!(reader.u32().unwrap(), 1);
        assert_eq!(reader.u8().unwrap(), 0xFF);
        assert_eq!(reader.position(), BASE_OFFSET + 5);
    }

    #[test]
    fn read_past_end_is_error() {
        let bytes = [0x01, 0x02, 0x03];
        let mut reader = SaveReader::new(&bytes, "test", BASE_OFFSET);
        let error = reader.u32().unwrap_err();
        assert_eq!(error.kind, ParseErrorKind::UnexpectedEnd { needed: 4 });
        assert_eq!(error.offset, BASE_OFFSET);
    }

    #[test]
    fn utf16_name_stops_at_nul() {
        let units: Vec<u16> = "Kiizuha".encode_utf16().collect();
        let bytes = utf16_field(&units, 32);
        let mut reader = SaveReader::new(&bytes, "test", BASE_OFFSET);
        assert_eq!(reader.utf16_name(16).unwrap(), "Kiizuha");
        assert_eq!(reader.position(), BASE_OFFSET + 32);
    }

    #[test]
    fn utf16_name_invalid_is_lossy() {
        let bytes = utf16_field(&[0x0041, 0xD800, 0x0042], 32);
        let mut reader = SaveReader::new(&bytes, "test", BASE_OFFSET);
        assert!(reader.utf16_name(16).unwrap().contains('\u{FFFD}'));
    }
}
