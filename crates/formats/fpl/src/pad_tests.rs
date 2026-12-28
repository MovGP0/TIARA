use crate::{Fpl, LayerShape, Library, Mapper, PadRecord, Record, wire};
use std::io;
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};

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

#[test]
fn map_mils_from_footprint_origin_and_preserve_axis_aligned_land_dimensions() -> io::Result<()> {
    let footprints = library()?.footprints()?;
    let first = Mapper.to_model(&footprints[0])?;
    assert_eq!(first.description, "example");
    assert_eq!(first.pads.len(), 1);
    let through = &first.pads[0];
    assert_eq!(through.kind, "thru_hole");
    assert_eq!(through.shape, "circle");
    assert_eq!(through.layers, ["F.Cu", "B.Cu"]);
    assert_eq!(through.position_mm, [-100.0 * 0.0254, 50.0 * 0.0254]);
    assert_eq!(through.size_mm, [50.0 * 0.0254; 2]);
    assert_eq!(through.drill_mm, Some([24.0 * 0.0254; 2]));
    assert!(through.copper_faces.is_empty());
    assert!(!through.has_shape_overrides);
    assert!(Mapper.to_record(&first).is_err());
    let smd = Mapper.to_model(&footprints[1])?;
    let pad = &smd.pads[0];
    assert_eq!(pad.number, "A1");
    assert_eq!(pad.kind, "smd");
    assert_eq!(pad.shape, "rect");
    assert_eq!(pad.layers, ["F.Cu", "F.Mask"]);
    assert_eq!(pad.position_mm, [50.0 * 0.0254, -50.0 * 0.0254]);
    assert_eq!(pad.size_mm, [40.0 * 0.0254, 100.0 * 0.0254]);
    assert_eq!(pad.drill_mm, None);
    assert!(pad.copper_faces.is_empty());
    assert!(pad.angle.abs() < f64::EPSILON);
    Ok(())
}

#[test]
fn mirrored_surface_and_unresolved_corner_style_remain_distinct() -> io::Result<()> {
    let mut lib = library()?;
    lib.records.splice(
        8..11,
        stack("TSmdPad", true, &["BOTTOM", "SMBOTTOM", "SPBOTTOM"])?,
    );
    let Some(style) = lib.records[9].data.last_mut() else {
        return Err(io::Error::other("missing style"));
    };
    *style = 1;
    let group = &lib.footprints()?[1];
    let model = Mapper.to_model(group)?;
    assert_eq!(model.pads[0].layers, ["B.Cu", "B.Mask", "B.Paste"]);
    assert!(model.pads[0].has_shape_overrides);
    assert_eq!(model.pads[0].corner_radius_mm, None);
    Ok(())
}

#[test]
fn refuse_a_partial_footprint_when_one_pad_is_ambiguous() -> io::Result<()> {
    for names in [
        &["TOP", "BOTTOM"][..],
        &["DRILLD", "DRILLT"],
        &["TOP", "DRILLD", "DRILLT"],
    ] {
        let mut lib = library()?;
        lib.records.splice(7..7, stack("TPad", true, names)?);
        let fp = &lib.footprints()?[0];
        assert_eq!(fp.pads.len(), 2);
        assert!(Mapper.to_model(fp).is_err());
    }
    for i in [1, 2, 3] {
        let mut groups = library()?.footprints()?;
        let PadRecord::Through(pad) = &mut groups[0].pads[0] else {
            return Err(io::Error::other("missing TPad"));
        };
        pad.0.layers[i].shape = LayerShape::FilledCircle {
            center: [400.0, 850.0],
            // A smaller rear face is valid only if it still fits the bore.
            radius: if i == 1 { 11.0 } else { 15.0 },
        };
        assert!(Mapper.to_model(&groups[0]).is_err());
    }
    let mut lib = library()?;
    lib.records
        .splice(8..11, stack("TSmdPad", true, &["TOP", "BOTTOM"])?);
    assert!(Mapper.to_model(&lib.footprints()?[1]).is_err());
    Ok(())
}

#[test]
fn varying_copper_preserves_each_face_and_one_shared_drill() -> io::Result<()> {
    let mut lib = library()?;
    let names = ["TOP", "IN1", "BOTTOM", "SMTOP", "DRILLD", "DRILLT"];
    let mut layers = stack("TPad", true, &names)?;
    // The drill is at (400,850). Both outer faces are offset from it,
    // while the inner face retains the original centred circle.
    for (index, corners, style) in [
        (1, [379.0_f32, 825.0, 429.0, 865.0], 0),
        (3, [378.0, 836.0, 418.0, 868.0], 1),
    ] {
        let mut data = Vec::new();
        wire::put_text(&mut data, "A1", true)?;
        wire::put_text(&mut data, names[index - 1], true)?;
        data.extend(corners.into_iter().flat_map(f32::to_le_bytes));
        data.extend(12.0_f32.to_le_bytes());
        data.push(style);
        layers[index] = record("TSLFilledRect", 2, data);
    }
    lib.records.splice(2..7, layers);
    let mut bytes = Vec::new();
    Fpl.export(&lib, &mut bytes)?;
    let decoded = Fpl.import(&bytes)?;
    let model = Mapper.to_model(&decoded.footprints()?[0])?;
    let [pad] = model.pads.as_slice() else {
        return Err(io::Error::other("A stack must stay one physical pad"));
    };
    assert_eq!(pad.number, "A1");
    assert_eq!(pad.position_mm, [-100.0 * 0.0254, 50.0 * 0.0254]);
    assert_eq!(pad.drill_mm, Some([24.0 * 0.0254; 2]));
    assert_eq!(pad.layers, ["F.Cu", "In1.Cu", "B.Cu", "F.Mask"]);
    assert!(pad.has_shape_overrides);
    assert!(pad.corner_radius_mm.is_none());
    assert_eq!(pad.copper_faces.len(), 3);
    for (index, layer, shape, size, offset) in [
        (0, "F.Cu", "rect", [50.0, 40.0], [4.0, -5.0]),
        (1, "In1.Cu", "circle", [50.0; 2], [0.0; 2]),
        (2, "B.Cu", "custom", [40.0, 32.0], [-2.0, 2.0]),
    ] {
        let face = &pad.copper_faces[index];
        assert_eq!(face.layer, layer);
        assert_eq!(face.shape, shape);
        assert_eq!(face.size_mm, size.map(|v| v * 0.0254));
        assert_eq!(face.offset_mm, offset.map(|v| v * 0.0254));
    }
    assert_eq!(pad.shape, pad.copper_faces[0].shape);
    assert_eq!(pad.size_mm, pad.copper_faces[0].size_mm);
    assert_eq!(pad.offset_mm, pad.copper_faces[0].offset_mm);
    let mut round_trip = Vec::new();
    Fpl.export(&decoded, &mut round_trip)?;
    assert_eq!(round_trip, bytes);
    Ok(())
}

#[test]
fn unequal_circles_are_valid_but_conflicting_bores_and_unknown_styles_fail() -> io::Result<()> {
    let mut lib = library()?;
    lib.records.splice(
        2..7,
        stack("TPad", false, &["TOP", "BOTTOM", "IN1", "DRILLD", "DRILLT"])?,
    );
    let mut groups = lib.footprints()?;
    let PadRecord::Through(through) = &mut groups[0].pads[0] else {
        return Err(io::Error::other("missing TPad"));
    };
    through.0.layers[1].shape = LayerShape::FilledCircle {
        center: [400.0, 850.0],
        radius: 15.0,
    };
    let mapped = Mapper.to_model(&groups[0])?;
    assert_eq!(mapped.pads[0].copper_faces.len(), 3);
    assert_eq!(mapped.pads[0].copper_faces[1].size_mm, [30.0 * 0.0254; 2]);
    for index in 0..5 {
        let mut broken = groups[0].clone();
        let PadRecord::Through(through) = &mut broken.pads[0] else {
            return Err(io::Error::other("missing TPad"));
        };
        through.0.layers[index].hole_radius_mil = 11.0;
        assert!(Mapper.to_model(&broken).is_err());
    }
    let PadRecord::Through(through) = &mut groups[0].pads[0] else {
        return Err(io::Error::other("missing TPad"));
    };
    through.0.layers[2].shape = LayerShape::FilledRect {
        first: [380.0, 830.0],
        second: [420.0, 870.0],
        style: 7,
    };
    assert!(Mapper.to_model(&groups[0]).is_err());
    Ok(())
}

#[test]
fn square_land_has_a_round_bore_and_rejects_an_off_centre_drill() -> io::Result<()> {
    let mut groups = library()?.footprints()?;
    let PadRecord::Through(pad) = &mut groups[0].pads[0] else {
        return Err(io::Error::other("missing TPad"));
    };
    for layer in &mut pad.0.layers {
        let half = if layer.name.starts_with("DRILL") {
            12.0
        } else {
            25.0
        };
        layer.shape = LayerShape::FilledRect {
            first: [400.0 - half, 850.0 - half],
            second: [400.0 + half, 850.0 + half],
            style: 0,
        };
    }
    let model = Mapper.to_model(&groups[0])?;
    assert_eq!(model.pads[0].shape, "rect");
    assert_eq!(model.pads[0].drill_mm, Some([24.0 * 0.0254; 2]));
    let PadRecord::Through(pad) = &mut groups[0].pads[0] else {
        return Err(io::Error::other("missing TPad"));
    };
    pad.0.layers[2].shape = LayerShape::FilledCircle {
        center: [401.0, 850.0],
        radius: 12.0,
    };
    assert!(Mapper.to_model(&groups[0]).is_err());
    Ok(())
}
