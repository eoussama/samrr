//! The binary form: what is read from it, what is refused, and that writing gives it back.

use samrr_keyvalues::{
    BinaryOptions, MAX_DEPTH, ParseError, Section, Value, read_binary, read_binary_prefix,
    read_binary_with, write_binary,
};

/// A key or a text as the file holds it: its bytes and the zero byte that ends it.
fn text(value: &str) -> Vec<u8> {
    let mut bytes = value.as_bytes().to_vec();
    bytes.push(0);

    bytes
}

/// A named value as the file holds it: its type byte, its key and its payload.
fn entry(kind: u8, key: &str, payload: &[u8]) -> Vec<u8> {
    let mut bytes = vec![kind];
    bytes.extend(text(key));
    bytes.extend_from_slice(payload);

    bytes
}

#[test]
fn reads_every_scalar_the_format_has() {
    let mut bytes = Vec::new();
    bytes.extend(entry(0x01, "name", &text("Spacewar")));
    bytes.extend(entry(0x02, "max", &(-7_i32).to_le_bytes()));
    bytes.extend(entry(0x03, "rate", &1.5_f32.to_le_bytes()));
    bytes.extend(entry(0x04, "pointer", &0xDEAD_BEEF_u32.to_le_bytes()));
    bytes.extend(entry(0x06, "color", &0x00FF_00FF_u32.to_le_bytes()));
    bytes.extend(entry(0x07, "id", &76_561_197_960_287_930_u64.to_le_bytes()));
    bytes.extend(entry(0x0A, "delta", &(-5_000_000_000_i64).to_le_bytes()));
    bytes.push(0x08);

    let section = read_binary(&bytes).unwrap();

    assert_eq!(section.len(), 7);
    assert_eq!(section.get("name"), Some(&Value::Text("Spacewar".into())));
    assert_eq!(section.get("max"), Some(&Value::Int32(-7)));
    assert_eq!(section.get("rate"), Some(&Value::Float32(1.5)));
    assert_eq!(section.get("pointer"), Some(&Value::Pointer(0xDEAD_BEEF)));
    assert_eq!(section.get("color"), Some(&Value::Color(0x00FF_00FF)));
    assert_eq!(
        section.get("id"),
        Some(&Value::UInt64(76_561_197_960_287_930))
    );
    assert_eq!(section.get("delta"), Some(&Value::Int64(-5_000_000_000)));
}

#[test]
fn reads_sections_inside_sections() {
    let mut inner = entry(0x01, "name", &text("ACH_WIN_ONE_GAME"));
    inner.push(0x08);

    let mut outer = entry(0x00, "0", &inner);
    outer.push(0x08);

    let mut bytes = entry(0x00, "bits", &outer);
    bytes.push(0x08);

    let section = read_binary(&bytes).unwrap();

    assert_eq!(
        section.at(&["bits", "0", "name"]).and_then(Value::as_str),
        Some("ACH_WIN_ONE_GAME"),
    );
}

#[test]
fn the_outermost_section_may_end_with_the_data() {
    let bytes = entry(0x02, "version", &3_i32.to_le_bytes());

    let section = read_binary(&bytes).unwrap();

    assert_eq!(section.get("version"), Some(&Value::Int32(3)));
}

#[test]
fn an_empty_file_is_an_empty_section() {
    assert!(read_binary(&[]).unwrap().is_empty());
    assert!(read_binary(&[0x08]).unwrap().is_empty());
}

#[test]
fn either_end_marker_ends_a_section() {
    let mut bytes = entry(0x00, "stats", &[0x0B]);
    bytes.push(0x08);

    let section = read_binary(&bytes).unwrap();

    assert_eq!(section.section("stats"), Some(&Section::new()));
}

#[test]
fn tells_how_many_bytes_the_first_section_took() {
    let mut bytes = entry(0x02, "a", &1_i32.to_le_bytes());
    bytes.push(0x08);
    let taken = bytes.len();
    bytes.extend_from_slice(b"what follows is not ours");

    let (section, length) = read_binary_prefix(&bytes, BinaryOptions::default()).unwrap();

    assert_eq!(length, taken);
    assert_eq!(section.get("a"), Some(&Value::Int32(1)));
}

#[test]
fn takes_keys_from_a_table_when_given_one() {
    let keys = vec!["appinfo".to_owned(), "appid".to_owned()];

    let mut inner = vec![0x02];
    inner.extend_from_slice(&1_u32.to_le_bytes());
    inner.extend_from_slice(&480_i32.to_le_bytes());
    inner.push(0x08);

    let mut bytes = vec![0x00];
    bytes.extend_from_slice(&0_u32.to_le_bytes());
    bytes.extend(inner);
    bytes.push(0x08);

    let section = read_binary_with(&bytes, BinaryOptions { keys: Some(&keys) }).unwrap();

    assert_eq!(section.at(&["appinfo", "appid"]), Some(&Value::Int32(480)));
}

#[test]
fn refuses_a_key_the_table_does_not_hold() {
    let keys = vec!["only".to_owned()];

    let mut bytes = vec![0x02];
    bytes.extend_from_slice(&9_u32.to_le_bytes());
    bytes.extend_from_slice(&1_i32.to_le_bytes());

    let error = read_binary_with(&bytes, BinaryOptions { keys: Some(&keys) }).unwrap_err();

    assert_eq!(
        error,
        ParseError::UnknownKey {
            index: 9,
            offset: 1
        }
    );
}

#[test]
fn refuses_data_that_stops_in_the_middle() {
    let unfinished_key = [0x01, b'n', b'a'];
    let unfinished_number = entry(0x02, "max", &[0x01, 0x02]);
    let unfinished_section = entry(0x00, "stats", &[]);

    assert_eq!(
        read_binary(&unfinished_key),
        Err(ParseError::UnexpectedEnd { offset: 3 })
    );
    assert_eq!(
        read_binary(&unfinished_number),
        Err(ParseError::UnexpectedEnd {
            offset: unfinished_number.len()
        }),
    );
    assert_eq!(
        read_binary(&unfinished_section),
        Err(ParseError::UnexpectedEnd {
            offset: unfinished_section.len()
        }),
    );
}

#[test]
fn refuses_a_type_the_format_does_not_have() {
    let bytes = entry(0x7F, "what", &[]);

    assert_eq!(
        read_binary(&bytes),
        Err(ParseError::UnknownType {
            kind: 0x7F,
            offset: 0
        })
    );
}

#[test]
fn refuses_a_wide_text() {
    let bytes = entry(0x05, "wide", &[0x00, 0x00]);

    assert_eq!(read_binary(&bytes), Err(ParseError::WideText { offset: 0 }));
}

#[test]
fn refuses_sections_nested_too_deep() {
    let mut bytes = Vec::new();

    for _ in 0..=MAX_DEPTH {
        bytes.extend(entry(0x00, "deeper", &[]));
    }

    assert_eq!(
        read_binary(&bytes),
        Err(ParseError::TooDeep { limit: MAX_DEPTH })
    );

    // As deep as it may be is not too deep.
    let deepest = (0..MAX_DEPTH).fold(Section::new(), |inner, _| Section::new().with("a", inner));
    assert_eq!(read_binary(&write_binary(&deepest)), Ok(deepest));
}

#[test]
fn replaces_bytes_that_are_not_utf8() {
    let mut bytes = vec![0x01];
    bytes.extend(text("name"));
    bytes.extend_from_slice(&[b'a', 0xFF, b'b', 0x00]);

    let section = read_binary(&bytes).unwrap();

    assert_eq!(
        section.get("name").and_then(Value::as_str),
        Some("a\u{FFFD}b")
    );
}

#[test]
fn writing_gives_back_what_was_read() {
    let section = Section::new()
        .with(
            "480",
            Section::new()
                .with("gamename", "Spacewar")
                .with("version", 7)
                .with(
                    "stats",
                    Section::new().with(
                        "1",
                        Section::new()
                            .with("type", "4")
                            .with("default", 0.25_f32)
                            .with("owner", 76_561_197_960_287_930_u64)
                            .with("delta", -1_i64)
                            .with("pointer", Value::Pointer(1))
                            .with("color", Value::Color(2)),
                    ),
                ),
        )
        .with("empty", Section::new());

    let bytes = write_binary(&section);

    assert_eq!(read_binary(&bytes).unwrap(), section);
    assert_eq!(
        read_binary_prefix(&bytes, BinaryOptions::default())
            .unwrap()
            .1,
        bytes.len()
    );
}

#[test]
fn a_text_is_written_up_to_its_first_zero_byte() {
    let section = Section::new().with("na\0me", "va\0lue");

    let read = read_binary(&write_binary(&section)).unwrap();

    assert_eq!(read, Section::new().with("na", "va"));
}
