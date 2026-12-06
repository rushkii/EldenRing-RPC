use std::fs;

pub fn load_fixture() -> Option<Vec<u8>> {
    fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/ER0000.sl2"
    ))
    .ok()
}
