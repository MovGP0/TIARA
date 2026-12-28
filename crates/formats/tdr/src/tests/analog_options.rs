use super::*;

#[test]
fn markers_round_trip_only_on_selected_lines_independently_of_the_pen() -> TestResult {
    let source = diagrams::comparison()?;
    let archive = decode(&source)?;
    let pages = archive.chart_pages()?;
    let lines = &pages[1].coordinates[0].curves;
    let first = &lines[0];
    let last = &lines[3];
    assert_eq!(first.analog, Some(AnalogOptions::default()));
    assert!(first.shift_enabled);
    let triangle = AnalogOptions {
        marker: 2,
        count: 11,
        size: 9,
    };
    let cross = AnalogOptions {
        marker: 5,
        count: 4,
        size: 12,
    };
    let edited = encode_analog_options(&archive, &[(first.id, triangle), (last.id, cross)])?;
    let changed = decode(&edited)?;
    let reopened = changed.chart_pages()?;
    assert_eq!(reopened[0], pages[0]);
    let updated = &reopened[1].coordinates[0].curves;
    assert_eq!(updated[0].analog, Some(triangle));
    assert_eq!(updated[3].analog, Some(cross));
    assert_eq!(updated[1..3], lines[1..3]);
    assert_eq!(updated[0].pen, first.pen);
    assert_eq!(archive.objects.len(), changed.objects.len());
    for (old, new) in archive.objects.iter().zip(&changed.objects) {
        assert_eq!(old.kind, new.kind);
        if let Some(id) = old.kind.id()
            && (id == first.id || id == last.id)
        {
            let options = if id == first.id { triangle } else { cross };
            let mut expected = old.records[0].payload.to_vec();
            expected[25] = options.marker;
            expected[26..30].copy_from_slice(&options.count.to_le_bytes());
            expected[34..38].copy_from_slice(&options.size.to_le_bytes());
            assert_eq!(new.records[0].payload, expected);
        } else {
            // Includes every sample record, channel and axis.
            assert_eq!(old.records, new.records);
        }
    }
    Ok(())
}

#[test]
fn signal_shape_controls_shift_and_only_lines_have_markers() -> TestResult {
    let bytes = diagrams::sweep(&[CurveView::Amplitude])?;
    let archive = decode(&bytes)?;
    let pages = archive.chart_pages()?;
    let line = &pages[0].coordinates[0].curves[0];
    assert!(!line.shift_enabled);
    for marker in 0..=6 {
        let options = AnalogOptions {
            marker,
            ..AnalogOptions::default()
        };
        let rewritten = encode_analog_options(&archive, &[(line.id, options)])?;
        let reopened = decode(&rewritten)?.chart_pages()?;
        let changed = &reopened[0].coordinates[0].curves[0];
        assert!(!changed.shift_enabled);
        assert_eq!(changed.analog, Some(options));
    }
    let bytes = diagrams::digital()?;
    let archive = decode(&bytes)?;
    let pages = archive.chart_pages()?;
    let digital_curve = &pages[0].coordinates[0].curves[0];
    assert_eq!(digital_curve.analog, None);
    assert!(!digital_curve.shift_enabled);
    assert!(
        encode_analog_options(&archive, &[(digital_curve.id, AnalogOptions::default())]).is_err()
    );
    Ok(())
}

#[test]
fn bad_marker_edits_never_encode_a_partial_change() -> TestResult {
    let source = diagrams::transient()?;
    let archive = decode(&source)?;
    let page = &archive.chart_pages()?[0];
    let id = page.coordinates[0].curves[0].id;
    let valid = AnalogOptions::default();
    for invalid in [
        AnalogOptions { marker: 7, ..valid },
        AnalogOptions { count: 0, ..valid },
        AnalogOptions { size: -1, ..valid },
    ] {
        assert!(encode_analog_options(&archive, &[(id, invalid)]).is_err());
    }
    for other in [id, page.id, u32::MAX] {
        assert!(encode_analog_options(&archive, &[(id, valid), (other, valid)]).is_err());
    }
    assert_eq!(encode_analog_options(&archive, &[(id, valid)])?, source);
    Ok(())
}
