use crate::{Fpl, Library, PadRecord, Record, wire};
use std::io;
use tiara_format_ports::{Export, Import};

fn record(tag: &str, subtype: u16, data: Vec<u8>) -> Record {
    Record {
        tag: tag.as_bytes().to_vec(),
        subtype,
        data,
    }
}

fn header(name: &str) -> io::Result<Record> {
    let mut data = vec![];
    for s in [name, "test", "example"] {
        wire::put_text(&mut data, s, true)?;
    }
    data.extend([0; 5]);
    wire::put_text(&mut data, "source", true)?;
    data.extend([500.0_f32, 800.0].into_iter().flat_map(f32::to_le_bytes));
    data.extend([0; 28]);
    Ok(record("TFootPrint", 2, data))
}

fn stack(tag: &str, wide: bool, names: &[&str]) -> io::Result<Vec<Record>> {
    let mut data = vec![];
    let subtype = if wide { 2 } else { 1 };
    wire::put_text(&mut data, "A1", wide)?;
    data.push(1);
    wire::put_text(&mut data, &names.join("\r\n"), wide)?;
    let mut records = vec![record(tag, subtype, data)];
    for name in names {
        let mut layer = vec![];
        wire::put_text(&mut layer, "A1", wide)?;
        wire::put_text(&mut layer, name, wide)?;
        if tag == "TPad" {
            let radius = if name.starts_with("DRILL") {
                12.0
            } else {
                25.0
            };
            layer.extend(
                [400.0_f32, 850.0, radius, 12.0]
                    .into_iter()
                    .flat_map(f32::to_le_bytes),
            );
            records.push(record("TSLFilledCircle", subtype, layer));
        } else {
            layer.extend(
                [530.0_f32, 700.0, 570.0, 800.0, 0.0]
                    .into_iter()
                    .flat_map(f32::to_le_bytes),
            );
            layer.push(0);
            records.push(record("TSLFilledRect", subtype, layer));
        }
    }
    Ok(records)
}

fn library() -> io::Result<Library> {
    let mut fields = std::array::from_fn(|_| String::new());
    fields[0] = "TINA FootPrint Library".into();
    fields[1] = "V1.0".into();
    let mut records = vec![header("same")?, record("Artwork", 12, vec![0x4f])];
    records.extend(stack(
        "TPad",
        false,
        &["TOP", "BOTTOM", "DRILLD", "DRILLT"],
    )?);
    records.push(header("same")?);
    records.extend(stack("TSmdPad", true, &["TOP", "SMTOP"])?);
    records.push(record("[END_OF_FILE]", 0, vec![]));
    Ok(Library {
        preamble: 0,
        version: record("[FILE_VERSION]", 1, vec![]),
        fields,
        flags: 0,
        library: record("TFootPrintLibrary", 2, vec![]),
        name: "test".into(),
        records,
    })
}

#[test]
fn duplicate_names_and_unknown_artwork_keep_record_ownership() -> io::Result<()> {
    let lib = library()?;
    let mut bytes = vec![];
    Fpl.export(&lib, &mut bytes)?;
    let mut decoded = Fpl.import(&bytes)?;
    let footprints = decoded.footprints()?;
    assert_eq!(footprints.len(), 2);
    assert_eq!((footprints[0].index, footprints[1].index), (0, 7));
    assert!(matches!(
        footprints[0].pads.as_slice(),
        [PadRecord::Through(_)]
    ));
    assert!(matches!(
        footprints[1].pads.as_slice(),
        [PadRecord::Surface(_)]
    ));
    let stack = footprints[0].pads[0].stack();
    assert_eq!(stack.index, 2);
    assert_eq!(stack.number, "A1");
    assert_eq!(stack.layers[3].index, 6);
    let mut edited = footprints[1].entry.clone();
    edited.name = "renamed".into();
    decoded.replace_entry(b"TFootPrint", 7, &edited)?;
    assert_eq!(decoded.footprints()?[1].pads, footprints[1].pads);
    decoded.replace_entry(b"TFootPrint", 7, &footprints[1].entry)?;
    let mut restored = vec![];
    Fpl.export(&decoded, &mut restored)?;
    assert_eq!(restored, bytes);
    Ok(())
}

#[test]
fn reject_orphans_truncation_and_mismatched_layers() -> io::Result<()> {
    let lib = library()?;
    for index in [0, 3, 6, 10, 11] {
        let mut damaged = lib.clone();
        damaged.records.remove(index);
        assert!(damaged.footprints().is_err());
    }
    let mut damaged = lib.clone();
    damaged.records.push(lib.records[2].clone());
    assert!(damaged.footprints().is_err());
    let mut damaged = lib.clone();
    damaged.records[3].data[4] = b'B';
    assert!(damaged.footprints().is_err());
    let mut damaged = lib.clone();
    damaged.records.swap(3, 4);
    assert!(damaged.footprints().is_err());
    let mut damaged = lib.clone();
    damaged
        .records
        .splice(8..11, stack("TSmdPad", true, &["TOP", "TOP"])?);
    assert!(damaged.footprints().is_err());
    let mut damaged = lib;
    let data = &mut damaged.records[9].data;
    let offset = data.len() - 21;
    data[offset..offset + 4].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(damaged.footprints().is_err());
    Ok(())
}

#[test]
fn catalogue_inference_excludes_pad_headers() -> io::Result<()> {
    let mut lib = library()?;
    let mut data = vec![];
    wire::put_text(&mut data, "example", true)?;
    wire::put_text(&mut data, "", true)?;
    lib.records = vec![
        record("TPad", 2, data.clone()),
        record("TSmdPad", 2, data.clone()),
        record("Other", 2, data),
    ];
    assert_eq!(lib.candidate_tag()?, b"Other");
    Ok(())
}
