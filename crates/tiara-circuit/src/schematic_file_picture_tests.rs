use super::*;
use crate::schematic_document::Document;
use crate::schematic_file::{EmbeddedPicture, PictureContent, checked, pictures};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const LEGACY: &str = "Texas Instruments/Noise Sources/TINA Noise Sources revC.TSC";
const RASTER: &str = "Infineon/Products/ILD4001/SIM_ILD4001_DIMMING comp.TSC";

fn example(name: &str) -> std::io::Result<Vec<u8>> {
    std::fs::read(Path::new(env!("TIARA_EXAMPLES")).to_path_buf().join(name))
}

fn first_picture(document: &Document) -> Result<&crate::schematic_document::Picture, &'static str> {
    document.pictures().first().ok_or("Missing TSC picture")
}

#[test]
fn native_picture_fixtures_keep_subgrid_anchors_and_original_media() -> TestResult {
    for (name, revision, anchor, header, extent, media_size) in [
        ("ACTFILT.TSC", 0x14, [508, 144], 55, [19281, 11916], 17220),
        ("555_MON.TSC", 0x16, [547, 140], 87, [11754, 6725], 12588),
        (
            "Noise Filtering in Diagram Wndow.TSC",
            0x17,
            [928, 43],
            99,
            [7356, 4352],
            27424,
        ),
    ] {
        let source = example(name)?;
        let document = decode(&source)?;
        let picture = first_picture(&document)?;
        assert_eq!(picture.native_anchor(), anchor);
        assert_eq!(picture.image().revision(), revision);
        assert_eq!(
            picture.image().scale().map(|scale| scale.map(f64::to_bits)),
            Some([1.0_f64.to_bits(); 2])
        );
        let original = decode_container(&source)?;
        let record = original
            .records
            .iter()
            .find(|record| record.tag == pictures::TAG)
            .ok_or("Missing native picture record")?;
        assert_eq!(
            picture.image().content(),
            Some(PictureContent::EnhancedMetafile {
                bytes: &record.data[header..],
                extent
            })
        );
        assert_eq!(record.data.len() - header, media_size);
        assert_eq!(checked::encode(&document)?.0, source);
    }

    let legacy = decode(&example(LEGACY)?)?;
    let picture = first_picture(&legacy)?;
    assert_eq!(picture.native_anchor(), [24, 435]);
    let Some(PictureContent::LegacyMetafile { bytes, extent }) = picture.image().content() else {
        return Err("Missing legacy WMF content".into());
    };
    assert_eq!(bytes.len(), 178_780);
    assert_eq!(extent, [32000, 20469]);
    assert_eq!(&bytes[..4], &[1, 0, 9, 0]);

    let raster = decode(&example(RASTER)?)?;
    let picture = first_picture(&raster)?;
    assert_eq!(picture.native_anchor(), [85, 649]);
    let Some(PictureContent::Gif(bytes)) = picture.image().content() else {
        return Err("Missing native GIF content".into());
    };
    assert_eq!(bytes.len(), 4488);
    assert_eq!(&bytes[..10], b"GIF87a\x5f\x02\x70\x01");
    assert_eq!(
        picture.image().scale().map(|scale| scale.map(f64::to_bits)),
        Some([1.0_f64.to_bits(); 2])
    );
    Ok(())
}

#[test]
fn edited_picture_properties_round_trip_each_native_media_type() -> TestResult {
    for name in ["ACTFILT.TSC", LEGACY, RASTER] {
        let document = decode(&example(name)?)?;
        let original = first_picture(&document)?;
        let image = original.image();
        let mut properties = image
            .properties()
            .ok_or("Missing original picture properties")?;
        if image.can_scale() {
            properties.scale = [1.25, 0.75];
        }
        properties.appearance.border = Some(0x0056_3412);
        properties.appearance.border_width = 3;
        properties.appearance.background = None;
        properties.action_link = "https://example.com/picture?name=größer".into();
        let mut sheet = Sheet::holding(document.clone());
        sheet.set_picture_properties(original.id, &properties)?;
        let edited = first_picture(sheet.document())?;
        assert_eq!(edited.native_anchor(), original.native_anchor());
        assert_eq!(edited.image().content(), image.content());
        assert_eq!(edited.image().properties(), Some(properties.clone()));
        let packed = checked::encode(sheet.document())?.0;
        let reopened = decode(&packed)?;
        assert_eq!(first_picture(&reopened)?.image(), edited.image());
        sheet.undo();
        assert_eq!(first_picture(sheet.document())?.image(), image);
        sheet.redo();
        assert_eq!(
            first_picture(sheet.document())?.image().properties(),
            Some(properties)
        );
    }
    Ok(())
}

#[test]
fn bitmap_picture_properties_keep_the_signed_mode_and_reject_resizing() -> TestResult {
    let document = decode(&example("ACTFILT.TSC")?)?;
    let Some(PictureContent::EnhancedMetafile { bytes, .. }) =
        first_picture(&document)?.image().content()
    else {
        return Err("The fixture must contain an EMF".into());
    };
    let image = EmbeddedPicture::from_bitmap_metafile(bytes)?;
    let original = image.properties().ok_or("Missing bitmap attributes")?;
    let mut resize = original.clone();
    resize.scale = [2.0, 1.0];
    assert!(image.with_properties(&resize).is_err());
    let mut style = original;
    style.appearance.border_width = 7;
    style.appearance.border = None;
    let changed = image.with_properties(&style)?;
    assert!(!changed.can_scale());
    assert_eq!(changed.content(), image.content());
    assert_eq!(changed.properties(), Some(style.clone()));
    style.action_link = "https://example.com/\u{1F600}".into();
    assert!(changed.with_properties(&style).is_err());
    Ok(())
}

#[test]
fn rewrites_keep_picture_records_and_allow_placing_an_embedded_copy() -> TestResult {
    let source = example("ACTFILT.TSC")?;
    let original = decode_container(&source)?;
    let record = original
        .records
        .iter()
        .find(|record| record.tag == pictures::TAG)
        .ok_or("Missing fixture picture")?;
    let document = decode(&source)?;
    let mut sheet = Sheet::holding(document.clone());
    let picture = first_picture(&document)?;
    let original_id = picture.id;
    let Some(PictureContent::EnhancedMetafile { bytes, .. }) = picture.image().content() else {
        return Err("The test schematic has no EMF".into());
    };
    let image = EmbeddedPicture::from_enhanced_metafile(bytes)?;
    let points = (Point::new(-8, -9), Point::new(-8, -4));
    sheet.draw_wire(points.0, points.1, WireKind::Wire);
    let placed = sheet
        .place_picture(Point::new(72, -3), image.clone())
        .ok_or("Picture placement failed")?;
    assert!(sheet.place_picture(Point::new(4096, 0), image).is_none());
    sheet.undo();
    assert!(
        sheet
            .document()
            .pictures()
            .iter()
            .all(|picture| picture.id != placed)
    );
    sheet.redo();
    let (modified, ids) = checked::encode(sheet.document())?;
    let modified_container = decode_container(&modified)?;
    let mut written = modified_container
        .records
        .iter()
        .filter(|candidate| candidate.tag == pictures::TAG);
    assert_eq!(written.next(), Some(record));
    let new = written.next().ok_or("Missing added picture")?;
    assert_eq!(new.version, 0x17);
    assert_eq!(&new.data[..4], &[0x40, 0x02, 0xe8, 0xff]);
    assert_eq!(&new.data[new.data.len() - bytes.len()..], bytes);
    assert!(written.next().is_none());
    let opened = decode(&modified)?;
    assert_eq!(opened.pictures()[1].native_anchor(), [576, -24]);
    assert!(
        opened
            .wires()
            .iter()
            .any(|wire| wire.from == points.0 && wire.to == points.1)
    );

    sheet.retain_native_source(&modified, &ids);
    sheet.select(original_id, false);
    sheet.delete_selection();
    let (modified, ids) = checked::encode(sheet.document())?;
    assert!(ids.contains(&placed.number()));
    assert!(!ids.contains(&original_id.number()));
    let final_container = decode_container(&modified)?;
    let retained = final_container
        .records
        .iter()
        .filter(|candidate| candidate.tag == pictures::TAG)
        .collect::<Vec<_>>();
    assert_eq!(retained, [new]);
    Ok(())
}

#[test]
fn raster_picture_creation_survives_tsm_round_trip_and_refuses_a_truncated_native_stream()
-> TestResult {
    let source = decode(&example(RASTER)?)?;
    let Some(PictureContent::Gif(bytes)) = first_picture(&source)?.image().content() else {
        return Err("Missing source GIF".into());
    };
    let image = EmbeddedPicture::from_gif(bytes)?;
    assert!(EmbeddedPicture::from_gif(&bytes[..9]).is_err());
    assert!(EmbeddedPicture::from_enhanced_metafile(bytes).is_err());
    let mut sheet = Sheet::default();
    sheet
        .place_picture(Point::new(4, 8), image)
        .ok_or("Picture placement failed")?;
    assert!(!sheet.document().is_empty());
    let restored: Document = serde_json::from_slice(&serde_json::to_vec(sheet.document())?)?;
    assert_eq!(restored.pictures(), sheet.document().pictures());
    assert!(crate::netlist::nets(&restored).is_empty());
    let (native, _) = checked::encode(&restored)?;
    let reopened = decode(&native)?;
    assert_eq!(reopened.pictures(), restored.pictures());
    assert_eq!(
        first_picture(&reopened)?.image().content(),
        Some(PictureContent::Gif(bytes))
    );

    let mut corrupt = decode_container(&native)?;
    let index = corrupt
        .records
        .iter()
        .position(|record| record.tag == pictures::TAG)
        .ok_or("Missing native picture record")?;
    corrupt.records[index].data.pop();
    let truncated = crate::schematic_file::encode_container(&corrupt)?;
    assert!(matches!(decode(&truncated), Err(Error::Corrupt(_))));

    let mut corrupt = decode_container(&native)?;
    corrupt.records[index].data[35..39].copy_from_slice(&u32::MAX.to_le_bytes());
    let invalid_metadata = crate::schematic_file::encode_container(&corrupt)?;
    assert!(matches!(decode(&invalid_metadata), Err(Error::Corrupt(_))));
    Ok(())
}
