use std::{fs, io};
use tiara_format_fpl::{Fpl, Mapper};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};

// Synthetic tags. The first record uses the old single-byte representation.
// The library subtype selects encoding independently for the remaining text.
fn frame(tag: u8, subtype: u16, data: &[u8]) -> io::Result<Vec<u8>> {
    let mut bytes = vec![1, tag];
    bytes.extend(subtype.to_le_bytes());
    bytes.extend(
        u32::try_from(data.len())
            .map_err(io::Error::other)?
            .to_le_bytes(),
    );
    bytes.extend(data);
    Ok(bytes)
}

fn fixture(wide: bool) -> io::Result<Vec<u8>> {
    let mut bytes = b"OBSS\x1a\x01\x00\x02\x03\x04\x05".to_vec();
    let mut header = b"\x16\0\0\0TINA FootPrint Library\x04\0\0\0V1.0".to_vec();
    header.extend([0; 16]);
    header.extend([1, 0, 0, 0, 0xab]);
    bytes.extend(frame(b'H', 0, &header)?);
    let name: &[u8] = if wide {
        b"\x01\0\0\0\xa9\x03!"
    } else {
        b"\x01\0\0\0\x80!"
    };
    let pair: &[u8] = if wide {
        b"\x02\0\0\0A\0B\0\x01\0\0\0C\0"
    } else {
        b"\x02\0\0\0AB\x01\0\0\0C"
    };
    bytes.extend(frame(b'L', if wide { 2 } else { 1 }, name)?);
    bytes.extend(frame(b'F', 9, pair)?);
    bytes.extend(frame(234, 7, b"\xff\0\x03")?);
    bytes.extend(frame(b'F', 8, &[pair, b"\x04"].concat())?);
    Ok(bytes)
}

#[test]
fn edit_metadata_without_changing_vendor_data() -> io::Result<()> {
    for wide in [false, true] {
        let bytes = fixture(wide)?;
        let mut library = Fpl.import(&bytes)?;
        assert_eq!(library.name, if wide { "Ω" } else { "€" });
        assert_eq!(library.flags, 1);
        assert_eq!(library.version.data, [0xab]);
        let mut original = vec![];
        Fpl.export(&library, &mut original)?;
        assert_eq!(bytes, original);
        let tag = library.candidate_tag()?.to_vec();
        let entries = library.entries(&tag)?;
        assert_eq!(entries.len(), 2);
        let mut model = Mapper.to_model(&entries[1].1)?;
        assert_eq!(model.name, "AB");
        assert_eq!(model.tags, "C");
        assert!(model.pads.is_empty());
        model.name = if wide { "Ω💡" } else { "€" }.to_owned();
        model.tags = "Group A\r\nGroup B\r\n".to_owned();
        let edited = Mapper.to_record(&model)?;
        library.replace_entry(&tag, entries[1].0, &edited)?;
        let mut out = vec![];
        Fpl.export(&library, &mut out)?;
        let after = Fpl.import(&out)?;
        assert_eq!(after.records[1].data, [255, 0, 3]);
        assert_eq!(after.records[2].data.last(), Some(&4));
        assert_eq!(after.entries(&tag)?, vec![entries[0].clone(), (2, edited)]);
        model.layer = "F.Cu".into();
        assert!(Mapper.to_record(&model).is_err());
    }
    Ok(())
}

#[test]
fn bad_lengths_encoding_and_ambiguous_tags() -> io::Result<()> {
    let bytes = fixture(false)?;
    for size in [0, 10, 14, 18, 20, bytes.len() - 1] {
        assert!(Fpl.import(&bytes[..size]).is_err());
    }
    for offset in [0, 15, 19, 23] {
        let mut bad = bytes.clone();
        bad[offset..offset + 4].fill(0xff);
        assert!(Fpl.import(&bad).is_err());
    }
    let mut lib = Fpl.import(&bytes)?;
    let mut changed = lib.entries(b"F")?[0].1.clone();
    changed.name = "Ω".to_owned();
    assert!(lib.replace_entry(b"F", 0, &changed).is_err());
    assert_eq!(lib, Fpl.import(&bytes)?);
    lib.records[1].data = lib.records[0].data.clone();
    assert!(lib.candidate_tag().is_err());
    lib.records[1].tag.resize(256, 0);
    let mut out = vec![];
    assert!(Fpl.export(&lib, &mut out).is_err());
    assert!(out.is_empty());
    Ok(())
}

#[test]
fn installed_libraries_preserve_every_byte() -> io::Result<()> {
    let Some(dir) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    for entry in fs::read_dir(dir)? {
        let p = entry?.path();
        if p.extension().is_some_and(|s| s.eq_ignore_ascii_case("fpl")) {
            let original = fs::read(p)?;
            let lib = Fpl.import(&original)?;
            let mut out = vec![];
            Fpl.export(&lib, &mut out)?;
            assert_eq!(out, original);
        }
    }
    Ok(())
}
