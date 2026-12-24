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
