use super::*;
use std::f64::consts::TAU;
use tiara_circuit::schematic_document::{Pin, WireKind};
use tiara_simulation::ac_solver::PortImpedance;

fn pins() -> Vec<Pin> {
    vec![
        Pin::new("1", Point::default()),
        Pin::new("2", Point::new(0, 8)),
    ]
}

pub(super) fn network() -> Result<(Editor, [Id; 3]), String> {
    let mut editor = Editor::default();
    let mut branch = |x, kind, value| {
        let sheet = &mut editor.sheet;
        sheet.place_pinned_with_value(kind, Point::new(x, 0), pins(), value);
        sheet.place_pinned(
            "GND",
            Point::new(x + 4, 8),
            vec![Pin::new("1", Point::default())],
        );
        sheet.draw_wire(Point::new(x, 8), Point::new(x + 4, 8), WireKind::Wire);
        sheet
            .draw_wire(Point::new(x, 0), Point::new(x + 4, 0), WireKind::Wire)
            .ok_or("Missing test wire")
    };
    let wires = [
        branch(0, "C", "10n")?,
        branch(12, "L", "3m")?,
        branch(24, "R", "2k")?,
    ];
    Ok((editor, wires))
}

fn channel(wire: Id, frequency_hz: Option<f64>) -> InstrumentChannel {
    InstrumentChannel {
        number: 0,
        port: InstrumentPort::Impedance {
            leads: [Some(Terminal::Wire(wire)), Some(Terminal::Ground)],
            frequency_hz,
        },
    }
}

fn display(
    meter: Id,
    settings: Option<tiara_instrument_impedance_meter::Settings>,
) -> InstrumentChannel {
    InstrumentChannel {
        number: 0,
        port: InstrumentPort::SchematicImpedance { meter, settings },
    }
}

#[test]
fn displays_share_one_schematic_drive_and_preserve_distinct_meters() -> Result<(), String> {
    use tiara_instrument_impedance_meter::Settings;
    let (mut editor, [c, _, r]) = network()?;
    let id = editor
        .sheet
        .place_pinned_with_value("ImpedanceMeter", Point::new(4, 0), pins(), "1k");
    let before = editor.sheet.project_document();
    let session = setup(&mut editor, InstrumentMode::Impedance)?;
    let first = editor.add_instrument(session, &[display(id, None)])?;
    let second = editor.add_instrument(session, &[display(id, None)])?;
    let resistor = editor.add_instrument(session, &[channel(r, None)])?;
    let check = |readings: &ImpedanceReadings, meter, hz: f64| -> Result<(), String> {
        let PortImpedance::Finite { impedance, .. } = value(readings, meter) else {
            return Err("Expected finite capacitor".into());
        };
        assert!((impedance.imaginary + 1.0 / (TAU * hz * 1e-8)).abs() < 1e-7);
        Ok(())
    };
    let readings = measure(&mut editor, session)?;
    assert_eq!(readings.len(), 3);
    check(&readings, first, 1000.0)?;
    assert_eq!(value(&readings, first), value(&readings, second));
    let changed = display(
        id,
        Some(Settings::Impedance {
            frequency_hz: 120.0,
        }),
    );
    let pending = editor.prepare_impedance_tests(session)?.execute();
    assert!(
        editor
            .update_instrument(session, first, std::slice::from_ref(&changed))
            .is_err()
    );
    check(
        &editor.finish_impedance_tests(session, pending)?,
        first,
        1000.0,
    )?;
    editor.remove_instrument(session, second)?;
    let stale = editor.prepare_impedance_tests(session)?.execute();
    editor.update_instrument(session, first, &[changed])?;
    assert!(editor.finish_impedance_tests(session, stale).is_err());
    assert!(
        editor
            .update_instrument(
                session,
                first,
                &[display(id, Some(Settings::Resistance {}))]
            )
            .is_err()
    );
    assert!(
        editor
            .update_instrument(session, first, &[display(r, None)])
            .is_err()
    );
    check(&measure(&mut editor, session)?, first, 120.0)?;
    editor.remove_instrument(session, first)?;
    editor.update_instrument(session, resistor, &[channel(c, Some(1000.0))])?;
    assert!(measure(&mut editor, session).is_err_and(|e| e.contains("interference")));
    assert!(editor.sheet.project_document().same_contents(&before));
    Ok(())
}

#[test]
fn schematic_ohmmeter_allows_dc_and_ac_without_mutating_the_document() -> Result<(), String> {
    use tiara_instrument_impedance_meter::Settings;
    let (mut editor, _) = network()?;
    let id = editor
        .sheet
        .place_pinned("Ohmmeter", Point::new(4, 0), pins());
    let before = editor.sheet.project_document();
    let session = setup(&mut editor, InstrumentMode::Impedance)?;
    let instance = editor.add_instrument(session, &[display(id, None)])?;
    assert_eq!(
        value(&measure(&mut editor, session)?, instance),
        PortImpedance::Open
    );
    editor.update_instrument(session, instance, &[display(id, Some(Settings::default()))])?;
    assert!(matches!(
        value(&measure(&mut editor, session)?, instance),
        PortImpedance::Finite { .. }
    ));
    editor.update_instrument(
        session,
        instance,
        &[display(id, Some(Settings::Resistance {}))],
    )?;
    assert_eq!(
        value(&measure(&mut editor, session)?, instance),
        PortImpedance::Open
    );
    assert!(editor.sheet.project_document().same_contents(&before));
    Ok(())
}

fn measure(editor: &mut Editor, session: InstrumentSession) -> Result<ImpedanceReadings, String> {
    let reply = editor.prepare_impedance_tests(session)?.execute();
    editor.finish_impedance_tests(session, reply)
}

fn value(readings: &ImpedanceReadings, instrument: InstrumentId) -> PortImpedance {
    readings[&ChannelId {
        instrument,
        channel: 0,
    }]
}

#[test]
fn shared_passive_network_reports_each_frequency_dc_open_and_short() -> Result<(), String> {
    let (mut editor, [c, l, r]) = network()?;
    let session = setup(&mut editor, InstrumentMode::Impedance)?;
    let cap = editor.add_instrument(session, &[channel(c, Some(120.0))])?;
    let coil = editor.add_instrument(session, &[channel(l, Some(1000.0))])?;
    let resistor = editor.add_instrument(session, &[channel(r, None)])?;
    let mut loose = channel(r, None);
    if let InstrumentPort::Impedance { leads, .. } = &mut loose.port {
        leads[0] = None;
    }
    let open = editor.add_instrument(session, &[loose])?;
    let mut same = channel(r, Some(120.0));
    if let InstrumentPort::Impedance { leads, .. } = &mut same.port {
        leads[1] = leads[0].clone();
    }
    let short = editor.add_instrument(session, &[same])?;
    assert!(editor.add_instrument(session, &[meter(c)]).is_err());
    assert!(
        editor
            .update_instrument(session, cap, &[channel(c, Some(0.0))])
            .is_err()
    );
    let readings = measure(&mut editor, session)?;
    for (id, real, imaginary) in [
        (cap, 0.0, -1.0 / (TAU * 120.0 * 1e-8)),
        (coil, 0.0, TAU * 1000.0 * 0.003),
        (resistor, 2000.0, 0.0),
    ] {
        let PortImpedance::Finite { impedance, .. } = value(&readings, id) else {
            return Err("Missing finite impedance".into());
        };
        assert!((impedance.real - real).abs() < 1e-8);
        assert!((impedance.imaginary - imaginary).abs() < 1e-8);
    }
    assert_eq!(value(&readings, short), PortImpedance::Short);
    assert_eq!(value(&readings, open), PortImpedance::Open);
    Ok(())
}

#[test]
fn active_drives_and_coupled_test_ports_are_refused_together() -> Result<(), String> {
    let (mut editor, [c, _, _]) = network()?;
    let session = setup(&mut editor, InstrumentMode::Impedance)?;
    let primary = editor.add_instrument(session, &[channel(c, Some(100.0))])?;
    let other = editor.add_instrument(session, &[channel(c, Some(1000.0))])?;
    assert!(measure(&mut editor, session).is_err_and(|e| e.contains("interference")));
    editor.remove_instrument(session, other)?;
    let readings = measure(&mut editor, session)?;
    assert!(matches!(
        value(&readings, primary),
        PortImpedance::Finite { .. }
    ));
    editor.example();
    let powered = setup(&mut editor, InstrumentMode::Impedance)?;
    editor.add_instrument(powered, &[channel(output(&editor)?, None)])?;
    assert!(
        measure(&mut editor, powered).is_err_and(|e| e.contains("passive") && e.contains("V1"))
    );
    Ok(())
}

#[test]
fn disconnect_supersession_and_owner_changes_invalidate_impedance_results() -> Result<(), String> {
    let (mut editor, [c, _, _]) = network()?;
    let session = setup(&mut editor, InstrumentMode::Impedance)?;
    let id = editor.add_instrument(session, &[channel(c, Some(1000.0))])?;
    let old = editor.prepare_impedance_tests(session)?.execute();
    let latest = editor.prepare_impedance_tests(session)?;
    assert!(editor.finish_impedance_tests(session, old).is_err());
    editor.finish_impedance_tests(session, latest.execute())?;
    let pending = editor.prepare_impedance_tests(session)?.execute();
    editor.update_instrument(session, id, &[])?;
    assert!(editor.finish_impedance_tests(session, pending).is_err());
    assert!(editor.prepare_impedance_tests(session).is_err());
    editor.update_instrument(session, id, &[channel(c, None)])?;
    assert_eq!(
        value(&measure(&mut editor, session)?, id),
        PortImpedance::Open
    );
    let late = editor.prepare_impedance_tests(session)?.execute();
    editor.example();
    assert!(editor.finish_impedance_tests(session, late).is_err());
    Ok(())
}

#[test]
fn schematic_meters_participate_in_the_same_interference_check() -> Result<(), String> {
    let (mut editor, [c, _, r]) = network()?;
    editor
        .sheet
        .place_pinned_with_value("ImpedanceMeter", Point::new(4, 0), pins(), "1k");
    let session = setup(&mut editor, InstrumentMode::Impedance)?;
    let id = editor.add_instrument(session, &[channel(c, Some(100.0))])?;
    assert!(measure(&mut editor, session).is_err_and(|e| e.contains("interference")));
    editor.update_instrument(session, id, &[channel(r, None)])?;
    let readings = measure(&mut editor, session)?;
    assert_eq!(readings.len(), 1);
    assert!(matches!(value(&readings, id), PortImpedance::Finite { .. }));
    Ok(())
}
