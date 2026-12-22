use super::*;

mod fixtures;
use fixtures::{font, format4, put16, put32, table};

#[test]
fn reads_family_and_complete_symbol_map_and_resolves_legacy_and_private_codes() {
    let parsed = parse(&font(format4())).unwrap();
    assert_eq!(parsed.family(), "Test Ω Symbol");
    assert_eq!(parsed.first_character(), 0xf020);
    assert_eq!(
        parsed.glyphs(),
        [
            SymbolGlyph {
                code: 0xf020,
                glyph: 5
            },
            SymbolGlyph {
                code: 0xf062,
                glyph: 9
            },
            SymbolGlyph {
                code: 0xf063,
                glyph: 10
            },
            SymbolGlyph {
                code: 0xf0fe,
                glyph: 11
            },
        ]
    );
    assert_eq!(
        parsed.encode(" bcþ").unwrap(),
        "\u{f020}\u{f062}\u{f063}\u{f0fe}"
    );
    assert_eq!(parsed.resolve('\u{f062}').unwrap(), '\u{f062}');
    let value = serde_json::to_value(parsed).unwrap();
    assert_eq!(value["firstCharacter"], 0xf020);
    assert_eq!(value["glyphs"][1]["glyph"], 9);
}

#[test]
fn zero_glyph_array_entries_stay_missing_before_delta_is_applied() {
    let parsed = parse(&font(format4())).unwrap();
    assert!(parsed.resolve('a').unwrap_err().contains("U+0061"));
    for value in ['β', '😀', '\t', '\u{f061}'] {
        assert!(parsed.resolve(value).unwrap_err().contains("has no glyph"));
    }
    assert!(parsed.encode("bax").is_err());
    assert_eq!(parsed.encode("").unwrap(), "");
}

#[test]
fn all_truncated_prefixes_fail_without_a_panic() {
    let data = font(format4());
    for end in 0..data.len() {
        assert!(parse(&data[..end]).is_err(), "prefix {end}");
    }
}

#[test]
fn rejects_unsupported_sfnt_and_missing_or_duplicate_tables() {
    let data = font(format4());
    for tag in [b"ttcf", b"wOFF", b"bad!"] {
        let mut bad = data.clone();
        bad[..4].copy_from_slice(tag);
        assert!(parse(&bad).unwrap_err().contains("SFNT"));
    }
    for tag in [b"cmap", b"maxp", b"name", b"OS/2"] {
        let mut bad = data.clone();
        let record = fixtures::record(&bad, *tag);
        bad[record..record + 4].copy_from_slice(b"none");
        assert!(parse(&bad).unwrap_err().contains("table"));
    }
    let mut bad = data.clone();
    put16(&mut bad, 4, 0);
    assert!(parse(&bad).unwrap_err().contains("empty"));
    let mut bad = data;
    bad[28..32].copy_from_slice(b"cmap");
    assert!(parse(&bad).unwrap_err().contains("duplicate"));
}

#[test]
fn rejects_out_of_file_and_overlapping_table_ranges() {
    for (offset, length, reason) in [
        (u32::MAX, 4, "truncated"),
        (12, 4, "directory"),
        (80, u32::MAX, "truncated"),
    ] {
        let mut bad = font(format4());
        put32(&mut bad, 20, offset);
        put32(&mut bad, 24, length);
        assert!(parse(&bad).unwrap_err().contains(reason));
    }
    let mut bad = font(format4());
    let at = table(&bad, *b"cmap");
    put32(&mut bad, 36, u32::try_from(at).unwrap());
    assert!(parse(&bad).unwrap_err().contains("overlapping"));
}

#[test]
fn requires_one_microsoft_symbol_cmap_and_format_four() {
    let mut data = font(format4());
    let at = table(&data, *b"cmap");
    put16(&mut data, at + 6, 1);
    assert!(parse(&data).unwrap_err().contains("platform 3, encoding 0"));
    let mut data = font(format4());
    let at = table(&data, *b"cmap");
    put16(&mut data, at, 1);
    assert!(parse(&data).unwrap_err().contains("cmap version"));
    let mut map = format4();
    put16(&mut map, 0, 12);
    assert!(parse(&font(map)).unwrap_err().contains("format 4"));
    let map = format4();
    let mut duplicated = vec![0, 0, 0, 2];
    for _ in 0..2 {
        duplicated.extend_from_slice(&[0, 3, 0, 0, 0, 0, 0, 20]);
    }
    duplicated.extend_from_slice(&map);
    assert!(
        parse(&fixtures::font_with_cmap(duplicated))
            .unwrap_err()
            .contains("multiple")
    );
}

#[test]
fn rejects_cmap_offsets_into_records_and_outside_the_table() {
    for offset in [0, 4, u32::MAX] {
        let mut data = font(format4());
        let at = table(&data, *b"cmap");
        put32(&mut data, at + 8, offset);
        assert!(parse(&data).is_err());
    }
}

#[test]
fn checks_segment_count_length_language_pad_and_terminal_segment() {
    for (offset, value, reason) in [
        (6, 0, "count"),
        (6, 7, "count"),
        (2, 20, "truncated"),
        (4, 1, "language"),
        (22, 1, "pad"),
        (20, 0xfffe, "terminal"),
        (30, 0xfffe, "terminal"),
    ] {
        let mut map = format4();
        put16(&mut map, offset, value);
        assert!(
            parse(&font(map)).unwrap_err().contains(reason),
            "offset {offset}"
        );
    }
}

#[test]
fn segment_ranges_must_be_ordered_and_non_overlapping() {
    for (offset, value) in [(26, 0xf020), (26, 0xf064), (16, 0xf01f)] {
        let mut map = format4();
        put16(&mut map, offset, value);
        assert!(parse(&font(map)).unwrap_err().contains("segments"));
    }
}

#[test]
fn validates_relative_glyph_array_offsets_and_maxp_glyph_bounds() {
    for (offset, value, reason) in [
        (42, 1, "offset"),
        (42, 2, "offset"),
        (42, 100, "truncated"),
        (50, 20, "maxp"),
    ] {
        let mut map = format4();
        put16(&mut map, offset, value);
        assert!(parse(&font(map)).unwrap_err().contains(reason));
    }
    let mut data = font(format4());
    let at = table(&data, *b"maxp");
    put16(&mut data, at + 4, 0);
    assert!(parse(&data).unwrap_err().contains("no glyphs"));
    let mut data = font(format4());
    let at = table(&data, *b"maxp");
    put32(&mut data, at, 7);
    assert!(parse(&data).unwrap_err().contains("maxp version"));
}

#[test]
fn checks_first_character_and_family_name_metadata() {
    let mut data = font(format4());
    let at = table(&data, *b"OS/2");
    put16(&mut data, at + 64, 0xf021);
    assert!(parse(&data).unwrap_err().contains("first-character"));
    for (offset, value, reason) in [
        (0, 2, "format"),
        (4, 0, "overlap"),
        (12, 2, "family name"),
        (14, 3, "odd"),
        (16, u16::MAX, "truncated"),
        (18, 0xd800, "UTF-16"),
        (18, 0, "controls"),
    ] {
        let mut data = font(format4());
        let at = table(&data, *b"name");
        put16(&mut data, at + offset, value);
        assert!(
            parse(&data).unwrap_err().contains(reason),
            "offset {offset}"
        );
    }
}

#[test]
fn ignores_untrusted_search_accelerators_and_uses_validated_segment_arrays() {
    let expected = parse(&font(format4())).unwrap();
    let mut map = format4();
    for at in [8, 10, 12] {
        put16(&mut map, at, u16::MAX);
    }
    assert_eq!(parse(&font(map)).unwrap(), expected);
}

#[test]
fn font_byte_limit_is_explicit_and_checked_before_parsing() {
    assert!(
        parse(&vec![0; MAX_FONT_BYTES + 1])
            .unwrap_err()
            .contains("16 MiB")
    );
}

#[test]
fn mapped_surrogates_and_an_empty_map_are_refused() {
    let mut map = format4();
    for (at, value) in [
        (14, 0x20),
        (24, 0x20),
        (32, 5_u16.wrapping_sub(0x20)),
        (16, 0xd802),
        (26, 0xd800),
    ] {
        put16(&mut map, at, value);
    }
    assert!(parse(&font(map)).unwrap_err().contains("surrogate"));
    let mut map = format4();
    put16(&mut map, 32, 0_u16.wrapping_sub(0xf020));
    put16(&mut map, 36, 0_u16.wrapping_sub(0xf0fe));
    for at in [48, 50, 52] {
        put16(&mut map, at, 0);
    }
    assert!(parse(&font(map)).unwrap_err().contains("no mapped glyphs"));
}

#[test]
fn prefers_an_english_typographic_family_without_assuming_the_symbol_name() {
    let records = [
        (1_u16, 0x0409_u16, "Legacy"),
        (16, 0x0407, "Deutsch"),
        (16, 0x0409, "Chosen Ω Family"),
    ];
    let mut name = vec![0; 6 + records.len() * 12];
    put16(&mut name, 2, 3);
    put16(&mut name, 4, 42);
    let mut strings = Vec::new();
    for (index, (id, language, value)) in records.into_iter().enumerate() {
        let encoded: Vec<_> = value.encode_utf16().flat_map(u16::to_be_bytes).collect();
        let at = 6 + index * 12;
        put16(&mut name, at, 3);
        put16(&mut name, at + 2, 1);
        put16(&mut name, at + 4, language);
        put16(&mut name, at + 6, id);
        put16(&mut name, at + 8, u16::try_from(encoded.len()).unwrap());
        put16(&mut name, at + 10, u16::try_from(strings.len()).unwrap());
        strings.extend_from_slice(&encoded);
    }
    name.extend_from_slice(&strings);
    let mut data = font(format4());
    let at = table(&data, *b"name");
    data.truncate(at);
    data.extend_from_slice(&name);
    let record = fixtures::record(&data, *b"name");
    put32(&mut data, record + 12, u32::try_from(name.len()).unwrap());
    assert_eq!(parse(&data).unwrap().family(), "Chosen Ω Family");
}

#[test]
fn maxp_length_is_checked_for_the_declared_outline_format() {
    let mut data = font(format4());
    let at = fixtures::record(&data, *b"maxp");
    put32(&mut data, at + 12, 6);
    assert!(
        parse(&data)
            .unwrap_err()
            .contains("maxp table is truncated")
    );
    let at = table(&data, *b"maxp");
    put32(&mut data, at, 0x0000_5000);
    data[..4].copy_from_slice(b"OTTO");
    assert!(parse(&data).is_ok());
}

#[test]
fn non_unicode_windows_name_records_are_not_decoded_as_utf16() {
    for encoding in [3, 4, 5] {
        let mut data = font(format4());
        let at = table(&data, *b"name");
        put16(&mut data, at + 8, encoding);
        assert!(
            parse(&data).unwrap_err().contains("no Unicode family name"),
            "encoding {encoding}"
        );
    }
}
