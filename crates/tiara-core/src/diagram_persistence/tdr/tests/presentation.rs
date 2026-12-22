use crate::diagram_axis::{AxisRange, AxisScale};

use super::*;

pub(super) fn fixture(path: &str) -> io::Result<Vec<u8>> {
    fs::read(Path::new(env!("TIARA_EXAMPLES")).to_path_buf().join(path))
}

#[test]
fn restores_transient_axis_labels_extents_and_curve_source() -> TestResult {
    let bytes = fixture("MEAS/RLC_1_meas_transient_1.tdr")?;
    let archive = decode(&bytes)?;
    let pages = archive.chart_pages()?;
    let [page] = pages.as_slice() else {
        panic!("expected one transient page")
    };
    assert_eq!(page.title, b"Transient");
    let [group] = page.coordinates.as_slice() else {
        panic!("expected one coordinate system")
    };
    let [time, voltage] = group.axes.as_slice() else {
        panic!("expected time and voltage axes")
    };
    assert_eq!(time.caption, ArchiveText::Unicode("Time (".into()));
    assert_eq!(time.unit_suffix, b"s)");
    assert_eq!(time.scale, AxisScale::Linear);
    assert_eq!(
        time.current_range,
        AxisRange::new(0.0, 0.002_000_000_000_000_000_5)
    );
    assert_eq!(time.saved_range, time.current_range);
    assert_eq!(voltage.caption, ArchiveText::Unicode("Voltage (".into()));
    assert_eq!(voltage.unit_suffix, b"V)");
    assert_eq!(voltage.current_range, AxisRange::new(-3.0, 3.0));

    let [curve] = group.curves.as_slice() else {
        panic!("expected one curve")
    };
    assert_eq!(curve.view, CurveView::Values);
    assert_eq!([curve.x_axis, curve.y_axis], [time.id, voltage.id]);
    assert_eq!(
        curve.source,
        CurveSource {
            provider_id: 1,
            signal_id: 7,
            channel: 0,
            name: ArchiveText::Unicode("A".into()),
            kind: CurveSourceKind::Analog,
        }
    );
    assert_eq!(
        curve.pen,
        ChartPen {
            color: 128,
            style: 0,
            width: 1
        }
    );
    Ok(())
}

#[test]
fn restores_bode_views_with_separate_saved_coordinate_systems() -> TestResult {
    let bytes = fixture("MEAS/RLC_1_meas_ac_5.tdr")?;
    let archive = decode(&bytes)?;
    let pages = archive.chart_pages()?;
    let [page] = pages.as_slice() else {
        panic!("expected one combined Bode page")
    };
    assert_eq!(page.title, b"AC Bode");
    let [gain, phase] = page.coordinates.as_slice() else {
        panic!("expected gain and phase groups")
    };
    assert_eq!([gain.id, phase.id], [3, 9]);
    assert_eq!(
        gain.axes[0].caption,
        ArchiveText::Unicode("Frequency (".into())
    );
    assert_eq!(gain.axes[0].unit_suffix, b"Hz)");
    assert_eq!(gain.axes[0].scale, AxisScale::Logarithmic);
    assert_eq!(
        gain.axes[0].current_range,
        AxisRange::new(999.999_999_999_999_8, 100_000.000_000_000_01)
    );
    assert!(gain.axes[1].decibels);
    assert_eq!(gain.axes[1].scale, AxisScale::Linear);
    assert_eq!(gain.axes[1].unit_suffix, b"dB)");
    assert_eq!(gain.curves[0].view, CurveView::Amplitude);
    assert_eq!(
        phase.axes[1].caption,
        ArchiveText::Unicode("Phase [".into())
    );
    assert_eq!(phase.axes[1].unit_suffix, b"deg]");
    assert_eq!(phase.curves[0].view, CurveView::Phase);
    assert_eq!(gain.curves[0].source, phase.curves[0].source);
    Ok(())
}

#[test]
fn preserves_multiple_page_order_and_provider_membership() -> TestResult {
    let bytes = fixture("MEAS/Analog/12 - Breadboard/Oscilloscope - TR Analysis.tdr")?;
    let archive = decode(&bytes)?;
    let pages = archive.chart_pages()?;
    let [scope, transient] = pages.as_slice() else {
        panic!("expected scope and transient pages")
    };
    assert_eq!(scope.title, b"Oscilloscope - LabXplorer");
    assert_eq!(transient.title, b"TR - Analysis");
    let bindings = |page: &ChartPage<'_>| {
        page.coordinates[0]
            .curves
            .iter()
            .map(|curve| (curve.id, curve.source.provider_id, curve.source.channel))
            .collect::<Vec<_>>()
    };
    assert_eq!(bindings(scope), [(8, 1, 0), (10, 1, 1)]);
    assert_eq!(
        bindings(transient),
        [(17, 2, 1), (19, 2, 0), (21, 3, 0), (23, 3, 1)]
    );
    Ok(())
}

#[test]
fn restores_digital_lane_names_and_independent_provider_bindings() -> TestResult {
    let bytes = fixture(
        "MEAS/Digital/Digital circuits/TC-01030600 Asynchronous Counter_meas_digital_1.tdr",
    )?;
    let archive = decode(&bytes)?;
    let pages = archive.chart_pages()?;
    let [first, second] = pages.as_slice() else {
        panic!("expected two digital pages")
    };
    assert_eq!(first.title, b"DTR result10");
    assert_eq!(second.title, b"DTR result13");
    let group = &first.coordinates[0];
    assert_eq!(group.curves.len(), 7);
    let curve = &group.curves[0];
    assert_eq!(curve.source.name, ArchiveText::Unicode("QF1:1".into()));
    assert_eq!(curve.source.kind, CurveSourceKind::ScalarDigital);
    assert_eq!((curve.source.provider_id, curve.source.channel), (1, 1));
    assert_eq!(curve.view, CurveView::Digital);
    assert_eq!(curve.member_selector, Some(b"".as_slice()));
    let lane = &group.axes[1];
    assert_eq!(lane.id, curve.y_axis);
    assert_eq!(lane.caption, ArchiveText::Unicode("QF1".into()));
    assert_eq!(lane.current_range, AxisRange::new(0.0, 1.0));
    let group = &second.coordinates[0];
    assert_eq!(group.curves.len(), 16);
    assert_eq!(
        (
            group.curves[0].source.provider_id,
            group.curves[0].source.channel
        ),
        (2, 0)
    );
    Ok(())
}

#[test]
fn binds_digital_curve_to_named_bus_signal() -> TestResult {
    let mut bytes = fixture(
        "MEAS/Digital/Digital circuits/TC-01030600 Asynchronous Counter_meas_digital_1.tdr",
    )?;
    let mut container = Container::open(Cursor::new(&bytes))?;
    let curve = container
        .find(DIGITAL_CURVE)?
        .ok_or_else(|| invalid("Missing fixture digital curve"))?;
    let start = usize::try_from(curve.data_at)?;
    let bus_provider = 500_u32.to_le_bytes();
    bytes[start + 24..start + 28].copy_from_slice(&bus_provider);
    bytes[start + 28..start + 32].copy_from_slice(&0_u32.to_le_bytes());

    let definition = bus_definition(0);
    let trace = bus_trace(2, 1, &[(0.0, &[0, 1])]);
    let bus = file(
        1,
        &[
            (PROVIDER, &bus_provider),
            (PROVIDER_SIGNALS, &1_u32.to_le_bytes()),
            (BUS_SIGNAL, &definition),
            (PROVIDER_DATA, &[1, 0, 0, 0, 20, 0, 0, 0, 10, 0, 0, 0]),
            (BUS_TRACE, &trace),
        ],
    );
    let mut archive = decode(&bytes)?;
    archive.objects.extend(decode(&bus)?.objects);
    let pages = archive.chart_pages()?;
    let curve = &pages[0].coordinates[0].curves[0];
    assert_eq!(curve.source.provider_id, 500);
    assert_eq!(curve.source.name, ArchiveText::Unicode("Données".into()));
    assert_eq!(curve.source.kind, CurveSourceKind::DigitalBus);
    assert_eq!(curve.view, CurveView::Digital);
    assert_eq!(curve.source.channel, 0);
    Ok(())
}

#[test]
fn reports_invalid_curve_provider_signal_and_axis_references() -> TestResult {
    let bytes = fixture("MEAS/RLC_1_meas_transient_1.tdr")?;
    let mut container = Container::open(Cursor::new(&bytes))?;
    let record = container
        .find(ANALOG_CURVE)?
        .ok_or_else(|| invalid("Missing fixture curve"))?;
    let start = usize::try_from(record.data_at)?;
    for (offset, value, message) in [
        (38, 999_u32, "in provider 999"),
        (42, 999, "missing signal 999"),
        (47, 2, "references axis 2 outside coordinate system 3"),
    ] {
        let mut malformed = bytes.clone();
        malformed[start + offset..start + offset + 4].copy_from_slice(&value.to_le_bytes());
        let archive = decode(&malformed)?;
        assert!(matches!(archive.chart_pages(), Err(error) if error.to_string().contains(message)));
    }
    Ok(())
}
