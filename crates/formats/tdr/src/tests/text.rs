use super::{presentation::fixture, *};

const IBIS: &str = "IBIS/Impedance matching of TMS320C6748.tdr";

#[test]
fn restores_labels_and_curve_references_without_touching_records() -> TestResult {
    let bytes = fixture(IBIS)?;
    let archive = decode(&bytes)?;
    let labels = archive.chart_text()?;
    let [first, second] = labels.as_slice() else {
        panic!("expected two labels")
    };
    assert_eq!((first.id, first.page, first.curve), (24, Some(3), Some(18)));
    assert_eq!(first.lines[0].text, "R = 100 Ohm");
    assert_eq!(first.absolute, [162, 281]);
    assert!((first.position[1] - 2. / 3.).abs() < 1e-12);
    assert!((first.point_to[1] - 82. / 33.).abs() < 1e-12);
    assert_eq!(first.font.family, b"Arial");
    assert_eq!(first.font.color, 0x8000);
    assert_eq!(first.font.size_points, 12);
    assert_eq!(first.symbol_font, b"Symbol");
    assert_eq!(
        (first.border, first.background_mode, first.background_color),
        (1, 1, 0x00ff_ffff)
    );
    assert_eq!((second.page, second.curve), (Some(3), Some(14)));
    assert_eq!(second.lines[0].text, "R = 0 Ohm");
    assert!(second.extension.is_empty());
    assert_eq!(encode(&archive)?, bytes);
    Ok(())
}

#[test]
fn multiple_lines_keep_their_own_metadata_and_page_coordinates() -> TestResult {
    let bytes = fixture("MEAS/Characteristic/BJT PNP IC(VBE,VCE) Transfer Characteristics.tdr")?;
    let archive = decode(&bytes)?;
    let labels = archive.chart_text()?;
    let item = labels
        .iter()
        .find(|t| t.lines.len() == 4)
        .ok_or("Missing multiline text")?;
    assert_eq!(item.curve, None);
    assert_eq!(item.page, Some(19));
    assert_eq!(item.lines[1].text, "VBE= -350..-650mV");
    assert_eq!(item.lines[3].text, "VCEstep= -2V");
    assert!((item.position[0] - 286. / 548.).abs() < 1e-12);
    Ok(())
}

#[test]
fn malformed_fields_do_not_borrow_following_records_or_resolve_axes_as_curves() -> TestResult {
    let bytes = fixture(IBIS)?;
    let original = decode(&bytes)?;
    let idx = original
        .objects
        .iter()
        .position(|o| o.kind == ObjectKind::Text { id: 24 })
        .ok_or("No label")?;
    let payload = original.objects[idx].records[0].payload;
    for end in 0..payload.len() {
        let mut archive = decode(&bytes)?;
        archive.objects[idx].records[0].payload = &payload[..end];
        assert!(archive.chart_text().is_err(), "accepted prefix {end}");
    }
    for (at, bad) in [
        (41, &[99, 0][..]),
        (payload.len() - 18, &[4, 0]),
        (7, &f64::NAN.to_le_bytes()),
        (62, &u32::MAX.to_le_bytes()),
        (70, &[0, 0xdc]),
    ] {
        let mut data = payload.to_vec();
        data[at..at + bad.len()].copy_from_slice(bad);
        let mut archive = decode(&bytes)?;
        archive.objects[idx].records[0].payload = &data;
        assert!(
            archive.chart_text().is_err(),
            "accepted malformed field at {at}"
        );
    }
    let mut extended = payload.to_vec();
    extended.extend([1, 2, 3]);
    let mut archive = decode(&bytes)?;
    archive.objects[idx].records[0].payload = &extended;
    assert_eq!(archive.chart_text()?[0].extension, &[1, 2, 3]);
    Ok(())
}

#[test]
fn moving_linked_text_only_changes_its_data_coordinates() -> TestResult {
    let bytes = fixture(IBIS)?;
    let archive = decode(&bytes)?;
    let (saved, ids) = encode_text(
        &archive,
        3,
        &[TextEdit::Update {
            id: 24,
            patch: TextPatch {
                position: Some([-2., 17.]),
                ..Default::default()
            },
        }],
    )?;
    assert!(ids.is_empty());
    let payload = archive
        .objects
        .iter()
        .find(|obj| obj.kind == ObjectKind::Text { id: 24 })
        .ok_or("Missing text")?
        .records[0]
        .payload;
    let offset = bytes
        .windows(payload.len())
        .position(|slice| slice == payload)
        .ok_or("Missing payload")?;
    let mut expected = bytes.clone();
    expected[offset + 7..offset + 15].copy_from_slice(&(-2f64).to_le_bytes());
    expected[offset + 15..offset + 23].copy_from_slice(&17f64.to_le_bytes());
    assert_eq!(saved, expected);
    Ok(())
}

#[test]
fn changing_lines_retains_metadata_extensions_and_other_labels() -> TestResult {
    let bytes = fixture(IBIS)?;
    let mut archive = decode(&bytes)?;
    let label = archive
        .objects
        .iter_mut()
        .find(|obj| obj.kind == ObjectKind::Text { id: 24 })
        .ok_or("Missing text")?;
    let mut payload = label.records[0].payload.to_vec();
    let data = 70 + 2 * "R = 100 Ohm".len();
    payload[data..data + 4].copy_from_slice(&123_456u32.to_le_bytes());
    payload.extend([99, 98, 97]);
    label.records[0].payload = &payload;
    let (saved, _) = encode_text(
        &archive,
        3,
        &[TextEdit::Update {
            id: 24,
            patch: TextPatch {
                body: Some("R = 1 Ω\n\n😀"),
                ..Default::default()
            },
        }],
    )?;
    let reopened = decode(&saved)?;
    let labels = reopened.chart_text()?;
    assert_eq!(labels[0].extension, &[99, 98, 97]);
    assert_eq!(labels[0].lines[0].data, 123_456);
    assert_eq!(labels[0].lines[0].text, "R = 1 Ω");
    assert_eq!(labels[0].lines[1].text, "");
    assert_eq!(labels[0].lines[2].text, "😀");
    assert_eq!(labels[0].curve, Some(18));
    assert_eq!(labels[1], archive.chart_text()?[1]);
    Ok(())
}

#[test]
fn insert_and_remove_restore_original_bytes_and_reject_bad_edits() -> TestResult {
    let bytes = fixture(IBIS)?;
    let archive = decode(&bytes)?;
    let new = |body, position| {
        TextEdit::Insert(NewChartText {
            anchor: None,
            body,
            position,
            font: ChartFont {
                family: b"Arial",
                color: 123,
                size_points: 14,
                style_flags: 5,
            },
            border: 2,
            background: Some(42),
        })
    };
    let (saved, ids) = encode_text(
        &archive,
        3,
        &[new("abc\nΔ", [0.1, 0.5]), new("def", [0., 0.])],
    )?;
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
    let reopened = decode(&saved)?;
    let labels = reopened.chart_text()?;
    let label = &labels[2];
    assert_eq!(label.id, ids[0]);
    assert_eq!(label.page, Some(3));
    assert_eq!(label.curve, None);
    assert_eq!(label.lines[1].text, "Δ");
    assert_eq!(label.absolute, [88, 200]);
    assert_eq!(
        (label.border, label.background_mode, label.background_color),
        (2, 1, 42)
    );
    assert_eq!(label.font.style_flags, 5);
    let remove = || TextEdit::Delete { id: ids[0] };
    assert_eq!(
        encode_text(&reopened, 3, &[remove(), TextEdit::Delete { id: ids[1] }])?.0,
        bytes
    );
    assert!(encode_text(&reopened, 3, &[remove(), remove()]).is_err());
    assert!(encode_text(&archive, 3, &[remove()]).is_err());
    assert!(encode_text(&archive, 18, &[TextEdit::Delete { id: 24 }]).is_err());
    assert!(encode_text(&archive, 3, &[new("abc\0", [0., 0.])]).is_err());
    assert!(encode_text(&archive, 3, &[new("abc", [f64::NAN, 0.])]).is_err());
    Ok(())
}

#[test]
fn anchor_without_pointer_and_retarget_use_curve_ids_and_data_units() -> TestResult {
    let source = fixture(IBIS)?;
    let archive = decode(&source)?;
    let label = TextEdit::Insert(NewChartText {
        anchor: Some(TextAnchor {
            curve: 18,
            point_to: None,
        }),
        body: "Peak",
        font: archive.chart_text()?[0].font,
        position: [-2., 15.],
        background: None,
        border: 0,
    });
    let (added, ids) = encode_text(&archive, 3, &[label])?;
    let draft = decode(&added)?;
    let labels = draft.chart_text()?;
    assert_eq!(labels[2].curve, Some(18));
    assert_eq!(
        labels[2].position.map(f64::to_bits),
        [-2f64, 15.].map(f64::to_bits)
    );
    assert_eq!(
        labels[2].point_to.map(f64::to_bits),
        [1e30f64; 2].map(f64::to_bits)
    );
    let point = |curve, position, point_to| TextEdit::Update {
        id: ids[0],
        patch: TextPatch {
            anchor: Some(TextAnchor {
                curve,
                point_to: Some(point_to),
            }),
            position,
            ..Default::default()
        },
    };
    for bad in [
        point(14, None, [1., 1.]),
        point(3, Some([0., 0.]), [1., 2.]),
        point(65535, Some([0., 0.]), [1., 1.]),
        point(18, None, [1e30, 0.]),
        point(18, None, [0., f64::NAN]),
    ] {
        assert!(encode_text(&draft, 3, &[bad]).is_err());
    }
    let (saved, _) = encode_text(&draft, 3, &[point(14, Some([3., 4.]), [1., 2.])])?;
    let updated = decode(&saved)?.chart_text()?;
    assert_eq!(updated[2].curve, Some(14));
    assert_eq!(
        updated[2].point_to.map(f64::to_bits),
        [1f64, 2.].map(f64::to_bits)
    );
    assert_eq!(updated[..2], labels[..2]);
    Ok(())
}
