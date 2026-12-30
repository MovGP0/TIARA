use super::*;
use crate::Edit;
use std::f64::consts::TAU;
use std::path::Path;
use tiara_circuit::schematic_document::WireKind;

fn native() -> Result<Workspace, String> {
    let mut workspace = Workspace::default();
    workspace.active_mut().symbols = crate::editor::measurement_symbols::symbols();
    workspace
        .active_mut()
        .open(&Path::new(env!("TIARA_TEST_FIXTURES")).join("measurements/series.tsc"))?;
    workspace.select_interactive_mode(Mode::Ac);
    Ok(workspace)
}

fn tick(workspace: &mut Workspace, session: &str) -> InteractiveJob {
    workspace
        .prepare_interactive_tick(session, &ComponentLibrary::at(None))
        .unwrap()
        .unwrap()
}

fn reactance(status: &InteractiveStatus, meter: &str, hz: f64, expected: f64) {
    assert!(status.running, "{:?}", status.notice);
    let reading = status.impedances.iter().find(|r| r.meter == meter).unwrap();
    assert_eq!(reading.frequency.to_bits(), hz.to_bits());
    let z = reading.impedance.unwrap();
    assert!(z.real.abs() < 1e-8);
    assert!(
        (z.imaginary - expected).abs() < 1e-10 * expected.abs().max(1.0),
        "{z:?}, expected {expected}"
    );
    assert!((reading.admittance.unwrap().imaginary + expected.recip()).abs() < 1e-9);
}

#[test]
fn missing_meter_terminals_report_an_error_without_a_reading() -> Result<(), String> {
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    editor.symbols = tiara_circuit::symbol_library::SymbolLibrary::at(None);
    editor.open(&Path::new(env!("TIARA_TEST_FIXTURES")).join("measurements/series.tsc"))?;
    workspace.select_interactive_mode(Mode::Ac);
    let status = start(&mut workspace);
    assert!(!status.running);
    assert!(status.notice.is_some());
    assert!(status.impedances.is_empty());
    Ok(())
}

#[test]
fn interactive_native_meter_keeps_sweep_and_nodal_results_separate() -> Result<(), String> {
    let mut workspace = native()?;
    let first = start(&mut workspace);
    let omega = TAU * 1000.0;
    reactance(
        &first,
        "ZM1",
        1000.0,
        omega.mul_add(0.006, -(1.0 / (omega * 22e-9))),
    );
    assert!(first.page.is_none() && first.analysis.pages.is_empty());
    let session = first.session.unwrap();
    assert!(
        workspace
            .prepare_interactive_tick(&session, &ComponentLibrary::at(None))?
            .is_none()
    );
    change_value(&mut workspace, "ZM1", "50");
    assert!(workspace.interactive_status().impedances.is_empty());
    let stale = tick(&mut workspace, &session).execute();
    change_value(&mut workspace, "ZM1", "120");
    let discarded = workspace.finish_interactive(stale)?;
    assert!(discarded.running && discarded.impedances.is_empty());
    let job = tick(&mut workspace, &session);
    let current = workspace.finish_interactive(job.execute())?;
    let omega = TAU * 120.0;
    reactance(
        &current,
        "ZM1",
        120.0,
        omega.mul_add(0.006, -(1.0 / (omega * 22e-9))),
    );
    assert_eq!(current.session.as_deref(), Some(session.as_str()));
    change_value(&mut workspace, "ZM1", "0");
    let job = tick(&mut workspace, &session);
    let error = workspace.finish_interactive(job.execute())?;
    assert!(!error.running && error.impedances.is_empty());
    assert!(error.notice.unwrap().contains("frequency"));
    Ok(())
}

#[test]
fn interactive_native_open_short_and_overlapping_ports_are_distinct() -> Result<(), String> {
    let mut workspace = native()?;
    let sheet = &mut workspace.active_mut().sheet;
    let wire = sheet
        .document()
        .wires()
        .iter()
        .find(|w| w.from == Point::new(13, 12))
        .unwrap()
        .id;
    sheet.select(wire, false);
    sheet.delete_selection();
    // Return the LC branch to ground, leaving only the meter terminal open.
    sheet.draw_wire(Point::new(21, 12), Point::new(20, 17), WireKind::Wire);
    let first = start(&mut workspace);
    assert!(first.running, "{:?}", first.notice);
    let session = first.session.unwrap();
    assert!(first.impedances[0].impedance.is_none());
    workspace
        .active_mut()
        .sheet
        .draw_wire(Point::new(13, 12), Point::new(13, 17), WireKind::Wire);
    let job = tick(&mut workspace, &session);
    let short = workspace.finish_interactive(job.execute())?;
    assert!(short.running, "{:?}", short.notice);
    assert!(short.impedances[0].admittance.is_none());
    let mut workspace = native()?;
    let editor = workspace.active_mut();
    let id = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|p| p.label == "ZM1")
        .unwrap()
        .id;
    editor.sheet.select(id, false);
    editor.edit(Edit::Copy {})?;
    let pasted = editor.edit(Edit::Paste {})?;
    let at = pasted
        .parts
        .iter()
        .find(|p| p.id.number() == pasted.selected[0])
        .unwrap()
        .at;
    let source = pasted.parts.iter().find(|p| p.id == id).unwrap().at;
    editor
        .sheet
        .move_selection(source.x - 5 - at.x, source.y - at.y);
    for y in [12, 17] {
        editor
            .sheet
            .draw_wire(Point::new(8, y), Point::new(13, y), WireKind::Wire);
    }
    let coupled = start(&mut workspace);
    assert!(coupled.impedances.is_empty());
    assert!(!coupled.running);
    assert!(coupled.notice.unwrap().contains("Isolate"));
    Ok(())
}

#[test]
fn interactive_native_inductor_and_capacitor_refresh_independently() -> Result<(), String> {
    let mut workspace = native()?;
    // Separate the series elements and copy the native meter across C.
    let editor = workspace.active_mut();
    let sheet = &mut editor.sheet;
    let wires = sheet
        .document()
        .wires()
        .iter()
        .filter(|w| w.from.x >= 20)
        .map(|w| w.id)
        .collect::<Vec<_>>();
    assert_eq!(wires.len(), 2);
    sheet.clear_selection();
    for id in wires {
        sheet.select(id, true);
    }
    sheet.delete_selection();
    sheet.draw_wire(Point::new(26, 12), Point::new(26, 17), WireKind::Wire);
    sheet.draw_wire(Point::new(26, 17), Point::new(20, 17), WireKind::Wire);
    let id = sheet
        .document()
        .parts()
        .iter()
        .find(|p| p.label == "ZM1")
        .unwrap()
        .id;
    sheet.select(id, false);
    editor.edit(Edit::Copy {})?;
    let pasted = editor.edit(Edit::Paste {})?;
    let copy = pasted.selected[0];
    let at = pasted
        .parts
        .iter()
        .find(|p| p.id.number() == copy)
        .unwrap()
        .at;
    let source = pasted.parts.iter().find(|p| p.id == id).unwrap().at;
    let sheet = &mut editor.sheet;
    sheet.move_selection(source.x + 22 - at.x, source.y - at.y);
    let meter = sheet
        .document()
        .parts()
        .iter()
        .find(|p| p.id.number() == copy)
        .unwrap()
        .id;
    assert!(sheet.set_properties(meter, "ZC".into(), "120".into()));
    sheet.set_value(id, "50");
    let coil = sheet
        .document()
        .parts()
        .iter()
        .find(|p| p.kind == "L")
        .unwrap()
        .id;
    sheet.set_value(coil, "0.003");
    for y in [12, 17] {
        sheet.draw_wire(Point::new(35, y), Point::new(30, y), WireKind::Wire);
    }
    let first = start(&mut workspace);
    reactance(&first, "ZM1", 50.0, TAU * 50.0 * 0.003);
    reactance(&first, "ZC", 120.0, -1.0 / (TAU * 120.0 * 22e-9));
    let session = first.session.unwrap();
    let editor = workspace.active_mut();
    editor.edit(Edit::Select {
        id: Some(id.number()),
    })?;
    let draft = editor.component_properties(id.number())?;
    editor.apply_component_properties(&draft.session, "ZM1".into(), "200000".into())?;
    let job = tick(&mut workspace, &session);
    let changed = workspace.finish_interactive(job.execute())?;
    reactance(&changed, "ZM1", 200_000.0, TAU * 200_000.0 * 0.003);
    reactance(&changed, "ZC", 120.0, -1.0 / (TAU * 120.0 * 22e-9));
    workspace.active_mut().sheet.set_value(coil, "0.006");
    let job = tick(&mut workspace, &session);
    let changed = workspace.finish_interactive(job.execute())?;
    reactance(&changed, "ZM1", 200_000.0, TAU * 200_000.0 * 0.006);
    // Display labels can coincide. Route by the original component identities.
    assert!(
        workspace
            .active_mut()
            .sheet
            .set_properties(meter, "ZM1".into(), "120".into())
    );
    let job = tick(&mut workspace, &session);
    let same_name = workspace.finish_interactive(job.execute())?;
    assert_eq!(same_name.impedances.len(), 2, "{:?}", same_name.notice);
    for (part, expected) in [
        (id, TAU * 200_000.0 * 0.006),
        (meter, -1.0 / (TAU * 120.0 * 22e-9)),
    ] {
        let value = same_name.impedances.iter().find(|r| r.id == part).unwrap();
        assert_eq!(value.meter, "ZM1");
        assert!((value.impedance.unwrap().imaginary - expected).abs() < 1e-8);
    }
    workspace.active_mut().sheet.set_value(coil, "0.007");
    let late = tick(&mut workspace, &session).execute();
    workspace.stop_interactive();
    assert!(workspace.finish_interactive(late).is_err());
    assert!(workspace.interactive_status().impedances.is_empty());
    Ok(())
}
