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
            verify_catalogue_round_trip(&original)?;
            let library = Fpl.import(&original)?;
            let groups = library.footprints()?;
            assert_eq!(groups.len(), library.entries(b"TFootPrint")?.len());
            let pads = groups.iter().flat_map(|group| &group.pads).count();
            let layers: usize = groups
                .iter()
                .flat_map(|group| &group.pads)
                .map(|p| p.stack().layers.len())
                .sum();
            assert_eq!(
                pads,
                library
                    .records
                    .iter()
                    .filter(|r| matches!(r.tag.as_slice(), b"TPad" | b"TSmdPad"))
                    .count()
            );
            eprintln!("Verified {pads} pads and {layers} layer primitives");
            verify_physical(&groups)?;
        }
    }
    Ok(())
}

#[test]
fn named_footprint_with_a_suffix_takes_priority_over_unrelated_text() -> io::Result<()> {
    let mut library = Fpl.import(&fixture(true)?)?;
    library.records[2].tag = b"TFootPrint".to_vec();
    let mut bytes = Vec::new();
    Fpl.export(&library, &mut bytes)?;
    assert_eq!(library.candidate_tag()?, b"TFootPrint");
    verify_catalogue_round_trip(&bytes)?;
    library.records[2].data.clear();
    assert!(library.candidate_tag().is_err());
    Ok(())
}

fn verify_catalogue_round_trip(original: &[u8]) -> io::Result<()> {
    let baseline = Fpl.import(original)?;
    let mut out = Vec::new();
    Fpl.export(&baseline, &mut out)?;
    assert!(out == original);
    let mut library = baseline.clone();
    let tag = library.candidate_tag()?.to_vec();
    let entries = library.entries(&tag)?;

    eprintln!("Verified {} FPL catalogue records", entries.len());
    for (_, entry) in &entries {
        let footprint = Mapper.to_model(entry)?;
        assert_eq!(footprint.name, entry.name);
        assert_eq!(footprint.tags, entry.categories);
        assert_eq!(&Mapper.to_record(&footprint)?, entry);
    }

    let Some((index, unchanged)) = entries.first().cloned() else {
        return Err(io::Error::other("catalogue has no entries"));
    };
    let mut footprint = Mapper.to_model(&unchanged)?;
    footprint.name = String::from("TIARA_EDITED");
    footprint.tags = String::from("Edited\r\nRound trip");
    let edited = Mapper.to_record(&footprint)?;
    assert_ne!(edited, unchanged);

    library.replace_entry(&tag, index, &edited)?;
    let mut changed = Vec::new();
    Fpl.export(&library, &mut changed)?;
    assert!(changed != original);

    let mut reread = Fpl.import(&changed)?;
    let reread_entries = reread.entries(&tag)?;
    assert_eq!(reread_entries.len(), entries.len());
    assert!(reread_entries.contains(&(index, edited)));
    assert_eq!(reread.records.len(), baseline.records.len());
    for (position, (after, before)) in reread.records.iter().zip(&baseline.records).enumerate() {
        if position != index {
            assert_eq!(after, before, "record {position} changed");
        }
    }

    reread.replace_entry(&tag, index, &unchanged)?;
    let mut restored = Vec::new();
    Fpl.export(&reread, &mut restored)?;
    assert!(
        restored == original,
        "restore did not reproduce the original bytes"
    );
    Ok(())
}

fn verify_physical(groups: &[tiara_format_fpl::FootprintRecord]) -> io::Result<()> {
    let mut mapped = 0;
    let mut pads = 0;
    let mut overrides = 0;
    let mut varying = 0;
    let mut rejected = std::collections::BTreeMap::new();
    for group in groups {
        match Mapper.to_model(group) {
            Ok(model) => {
                assert_eq!(model.pads.len(), group.pads.len());
                mapped += 1;
                pads += model.pads.len();
                overrides += model
                    .pads
                    .iter()
                    .filter(|pad| pad.has_shape_overrides)
                    .count();
                for (raw, pad) in group.pads.iter().zip(&model.pads) {
                    assert_eq!(raw.stack().number, pad.number);
                    check_copper(raw, pad);
                    assert!(pad.position_mm.iter().all(|v| v.is_finite()));
                    assert!(pad.size_mm.iter().all(|&v| v > 0.0));
                }
                varying += usize::from(model.pads.iter().any(|pad| !pad.copper_faces.is_empty()));
                check_known_dimensions(&model)?;
            }
            Err(error) => {
                let reason = error.to_string();
                let message = reason.rsplit_once(": ").map_or(reason.as_str(), |(_, s)| s);
                *rejected.entry(message.to_owned()).or_insert(0_u32) += 1;
                if matches!(
                    group.entry.name.as_str(),
                    "DIP8" | "PG-DIP-7" | "R2012_0805" | "SOT23"
                ) {
                    return Err(error);
                }
            }
        }
    }
    eprintln!(
        "Mapped {mapped} footprints ({varying} with varying copper), {pads} pads, {overrides} shape overrides. Refusals {rejected:?}"
    );
    Ok(())
}

fn check_copper(raw: &tiara_format_fpl::PadRecord, pad: &tiara_parts::Pad) {
    let mut copper = raw
        .stack()
        .layers
        .iter()
        .filter(|l| matches!(l.name.as_str(), "TOP" | "BOTTOM" | "IN1"));
    let count = copper.clone().count();
    let varying = copper
        .next()
        .is_some_and(|first| copper.any(|layer| layer.shape != first.shape));
    if !varying {
        assert!(pad.copper_faces.is_empty());
        return;
    }
    assert!(pad.drill_mm.is_some());
    assert!(pad.has_shape_overrides);
    assert_eq!(pad.copper_faces.len(), count);
    for face in &pad.copper_faces {
        assert!(pad.layers.contains(&face.layer));
        assert!(face.offset_mm.iter().all(|v| v.is_finite()));
        assert!(face.size_mm.iter().all(|&v| v.is_finite() && v > 0.0));
    }
}

fn check_known_dimensions(model: &tiara_parts::Footprint) -> io::Result<()> {
    let pad = |number: &str| {
        model
            .pads
            .iter()
            .find(|p| p.number == number)
            .ok_or_else(|| io::Error::other(format!("Missing {number} in {}", model.name)))
    };
    let close = |value: f64, expected: f64| {
        assert!((value - expected).abs() < 0.0001, "{value} != {expected}");
    };
    match model.name.as_str() {
        "DIP8" | "PG-DIP-7" => {
            let first = pad("1")?;
            assert_eq!(first.kind, "thru_hole");
            close(pad("2")?.position_mm[0] - first.position_mm[0], 2.54);
            if model.name == "DIP8" {
                assert_eq!(model.pads.len(), 8);
                close(first.position_mm[1] - pad("8")?.position_mm[1], 3.0 * 2.54);
                close(first.position_mm[0] + pad("4")?.position_mm[0], 0.0);
            }
        }
        "R2012_0805" | "SOT23" => {
            let first = pad("1")?;
            assert_eq!(first.kind, "smd");
            assert!(first.drill_mm.is_none());
            close(pad("2")?.position_mm[0] - first.position_mm[0], 1.90);
            if model.name == "R2012_0805" {
                close(first.size_mm[0], 1.3);
                close(first.size_mm[1], 1.5);
            }
        }
        _ => {}
    }
    Ok(())
}
