use super::application_tests::transient_test_application;
use super::*;
use tiara_core::schematic_document::{Id, Pin, Point, WireKind};

fn command(application: &mut TiaraApplication, name: &'static str) {
    let _ = application.update(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand(name),
    ));
}

fn part(application: &TiaraApplication, label: &str) -> Id {
    application
        .schematic_editor
        .sheet()
        .document()
        .parts()
        .iter()
        .find(|part| part.label == label)
        .unwrap()
        .id
}

fn set_value(application: &mut TiaraApplication, label: &str, value: &str) {
    let id = part(application, label);
    application.schematic_editor.sheet_mut().select(id, false);
    command(application, "mnEditAttributes");
    let _ = application.update(Message::SchematicEditor(
        schematic_editor::Message::ValueChanged(value.to_owned()),
    ));
    let _ = application.update(Message::SchematicEditor(
        schematic_editor::Message::PropertiesClosed(true),
    ));
}

fn digital_application() -> TiaraApplication {
    use tiara_core::component_registry::{Entry, Group, Registry, Source};
    use tiara_core::ddb_device::Facing;
    let bar = Registry::holding(vec![Group {
        id: "test".to_owned(),
        shown: true,
        icon_path: None,
        entries: vec![Entry {
            id: "test_and".to_owned(),
            code: 1,
            handler: "TAnd2Gate".to_owned(),
            source: Source::Library("test".to_owned()),
            icon: 0,
            icon_path: String::new(),
        }],
    }]);
    let kind = bar.groups()[0].entries[0].caption();
    let mut application = TiaraApplication {
        schematic_editor: schematic_editor::SchematicEditor::with_registry(bar),
        ..TiaraApplication::default()
    };
    let sheet = application.schematic_editor.sheet_mut();
    for (x, y) in [(0, 0), (0, 8), (8, 4), (0, 16)] {
        sheet.draw_wire(Point::new(x, y), Point::new(x + 4, y), WireKind::Wire);
    }
    sheet.place_pinned(
        &kind,
        Point::new(0, 0),
        vec![
            Pin::new("A", Point::new(0, 0)).facing(Facing::Left),
            Pin::new("B", Point::new(0, 8)).facing(Facing::Left),
            Pin::new("Y", Point::new(8, 4)).facing(Facing::Right),
        ],
    );
    for (y, span) in [(0, 16), (8, 8)] {
        let source = sheet.place_pinned(
            "V",
            Point::new(0, y),
            vec![
                Pin::new("+", Point::new(0, 0)),
                Pin::new("-", Point::new(0, span)),
            ],
        );
        sheet.set_value(source, "0");
    }
    sheet.place_pinned(
        "GND",
        Point::new(0, 16),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    command(&mut application, "mnIntDigital");
    application
}

// SE-INTERACTIVE-LIFECYCLE-001.
#[test]
fn interactive_lifecycle_start_stop_and_idle_ticks_keep_history_bounded() {
    let mut application = transient_test_application();
    let document = application.schematic_editor.sheet().document().clone();
    command(&mut application, "mnStartInteractive");
    let count = application.analysis_results.result_count();
    command(&mut application, "mnStartInteractive");
    let _ = application.update(Message::ShowWindow(WindowKind::SchematicEditor));
    for _ in 0..100 {
        let _ = application.update(Message::InteractiveTick);
    }
    assert_eq!(application.active_window(), WindowKind::SchematicEditor);
    assert_eq!(application.analysis_results.result_count(), count);
    assert_eq!(application.schematic_editor.sheet().document(), &document);
    assert!(application.schematic_editor.state().interactive_running);
    assert!(!schematic_editor::command_state::is_enabled(
        "mnStartInteractive",
        application.schematic_editor.state()
    ));
    set_value(&mut application, "V1", "4");
    assert_eq!(application.active_window(), WindowKind::SchematicEditor);
    assert_eq!(application.analysis_results.result_count(), count);
    assert_eq!(
        application
            .analysis_results
            .result_manager()
            .active_result()
            .unwrap()
            .series,
        application.schematic_editor.last_curves()
    );
    command(&mut application, "mnStopInteractive");
    assert!(!application.schematic_editor.state().interactive_running);
    assert!(!schematic_editor::command_state::is_enabled(
        "mnStopInteractive",
        application.schematic_editor.state()
    ));
    let previous = application.schematic_editor.last_curves();
    set_value(&mut application, "V1", "8");
    let _ = application.update(Message::InteractiveTick);
    assert_eq!(application.schematic_editor.last_curves(), previous);
    command(&mut application, "mnStartInteractive");
    assert_eq!(application.analysis_results.result_count(), count + 1);
}

#[test]
fn interactive_lifecycle_ac_recomputes_every_frequency_after_a_source_change() {
    let mut application = transient_test_application();
    command(&mut application, "mnIntAC");
    command(&mut application, "mnStartInteractive");
    assert!(application.schematic_editor.state().interactive_running);
    let count = application.analysis_results.result_count();
    set_value(&mut application, "V1", "10 AC 2");
    assert!(application.schematic_editor.state().interactive_running);
    let curves = application.schematic_editor.last_curves();
    let output = curves.iter().find(|curve| curve.name == "V(2)").unwrap();
    for point in &output.points {
        let omega_rc = 2.0 * std::f64::consts::PI * point.independent * 1000.0 * 1e-6;
        assert!((point.dependent - 2.0 / omega_rc.mul_add(omega_rc, 1.0).sqrt()).abs() < 1e-9);
    }
    assert_eq!(application.analysis_results.result_count(), count);
}

#[test]
fn interactive_lifecycle_digital_refreshes_the_and_truth_table_without_an_engine() {
    let mut application = digital_application();
    command(&mut application, "mnStartInteractive");
    assert!(
        application.schematic_editor.state().interactive_running,
        "{:?}",
        application.schematic_editor.said()
    );
    let count = application.analysis_results.result_count();
    for (a, b) in [(false, false), (true, false), (false, true), (true, true)] {
        set_value(&mut application, "V1", if a { "1" } else { "0" });
        set_value(&mut application, "V2", if b { "1" } else { "0" });
        let curves = application.schematic_editor.last_curves();
        let output = curves
            .iter()
            .find(|curve| curve.name == "Logic(N3)")
            .unwrap();
        assert!((output.points[0].dependent - f64::from(u8::from(a && b))).abs() < 1e-12);
    }
    assert_eq!(application.analysis_results.result_count(), count);
    command(&mut application, "mnStopInteractive");
    command(&mut application, "RunLastSimulation");
    assert_eq!(application.analysis_results.result_count(), count + 1);
}

#[test]
fn interactive_lifecycle_digital_rejects_invalid_drivers_and_floating_inputs() {
    for fault in 0..7 {
        let mut application = digital_application();
        command(&mut application, "mnStartInteractive");
        let previous = application.schematic_editor.last_curves();
        let count = application.analysis_results.result_count();
        match fault {
            0 => set_value(&mut application, "V1", "5"),
            1 => set_value(&mut application, "V1", "1/0"),
            2 => {
                let source = part(&application, "V2");
                application
                    .schematic_editor
                    .sheet_mut()
                    .select(source, false);
                command(&mut application, "mnDelete");
            }
            3 => {
                let id = application.schematic_editor.sheet_mut().place_pinned(
                    "V",
                    Point::new(0, 0),
                    vec![
                        Pin::new("+", Point::new(0, 0)),
                        Pin::new("-", Point::new(0, 16)),
                    ],
                );
                application.schematic_editor.sheet_mut().set_value(id, "1");
                let _ = application.update(Message::InteractiveTick);
            }
            4 => {
                let gate = application
                    .schematic_editor
                    .sheet()
                    .document()
                    .parts()
                    .iter()
                    .find(|part| part.label != "V1" && part.label != "V2" && part.kind != "GND")
                    .unwrap()
                    .clone();
                application
                    .schematic_editor
                    .sheet_mut()
                    .place_pinned(&gate.kind, gate.at, gate.pins);
                let _ = application.update(Message::InteractiveTick);
            }
            5 => {
                let source = part(&application, "V1");
                let sheet = application.schematic_editor.sheet_mut();
                sheet.select(source, false);
                sheet.delete_selection();
                sheet.draw_wire(Point::new(8, 4), Point::new(0, 0), WireKind::Wire);
                let _ = application.update(Message::InteractiveTick);
                assert!(
                    application
                        .schematic_editor
                        .said()
                        .unwrap()
                        .contains("feedback")
                );
            }
            _ => {
                application
                    .schematic_editor
                    .sheet_mut()
                    .place("R", Point::new(40, 40));
                let _ = application.update(Message::InteractiveTick);
                assert!(
                    application
                        .schematic_editor
                        .said()
                        .unwrap()
                        .contains("not supported")
                );
            }
        }
        assert!(!application.schematic_editor.state().interactive_running);
        assert_eq!(application.schematic_editor.last_curves(), previous);
        assert_eq!(application.analysis_results.result_count(), count);
        assert!(
            application
                .schematic_editor
                .said()
                .unwrap()
                .starts_with("Interactive stopped:")
        );
    }
}

fn continuous_application() -> TiaraApplication {
    use crate::transient_analysis::{Message as Transient, StartingPoint};
    let mut application = transient_test_application();
    application.handle(Message::TransientAnalysis(Transient::EndDisplayChanged(
        "1m".to_owned(),
    )));
    application.handle(Message::TransientAnalysis(
        Transient::StartingPointSelected(StartingPoint::ZeroInitialValues),
    ));
    command(&mut application, "mnIntTransient");
    command(&mut application, "mnStartInteractive");
    application
}

#[test]
fn interactive_lifecycle_transient_retains_time_and_voltage_across_ticks_and_edits() {
    let mut application = continuous_application();
    assert!(application.schematic_editor.state().interactive_running);
    let _ = application.update(Message::InteractiveTick);
    let before = application.schematic_editor.last_curves();
    let output = before.iter().find(|curve| curve.name == "V(2)").unwrap();
    let previous = output.points.last().unwrap();
    let expected = 10.0 * (1.0 - 1.001_f64.powi(-32));
    assert!((previous.dependent - expected).abs() < 1e-9);
    assert!((previous.independent - 32e-6).abs() < 1e-12);
    set_value(&mut application, "V1", "0");
    let _ = application.update(Message::InteractiveTick);
    let curves = application.schematic_editor.last_curves();
    let output = curves.iter().find(|curve| curve.name == "V(2)").unwrap();
    let last = output.points.last().unwrap();
    assert!(
        1.001_f64
            .powi(-32)
            .mul_add(-previous.dependent, last.dependent)
            .abs()
            < 1e-9
    );
    assert!((last.independent - 64e-6).abs() < 1e-12);
    for _ in 0..35 {
        let _ = application.update(Message::InteractiveTick);
    }
    let curves = application.schematic_editor.last_curves();
    assert!(curves.iter().all(|curve| curve.points.len() <= 1001));
    assert_eq!(application.analysis_results.result_count(), 1);
}

#[test]
fn interactive_lifecycle_transient_topology_change_stops_and_preserves_results() {
    let mut application = continuous_application();
    let _ = application.update(Message::InteractiveTick);
    let previous = application.schematic_editor.last_curves();
    let resistor = part(&application, "R1");
    application
        .schematic_editor
        .sheet_mut()
        .rename(resistor, "R9");
    let _ = application.update(Message::InteractiveTick);
    assert!(!application.schematic_editor.state().interactive_running);
    assert_eq!(application.schematic_editor.last_curves(), previous);
    assert!(
        application
            .schematic_editor
            .said()
            .unwrap()
            .contains("topology")
    );
}

#[test]
fn interactive_lifecycle_single_shot_uses_settings_and_finishes_without_repeating() {
    let mut application = continuous_application();
    command(&mut application, "mnIntTransientSingleShot");
    assert!(!application.schematic_editor.state().interactive_running);
    command(&mut application, "mnStartInteractive");
    let curves = application.schematic_editor.last_curves();
    let output = curves.iter().find(|curve| curve.name == "V(2)").unwrap();
    assert!(output.points[0].dependent.abs() < 1e-9);
    assert!((output.points.last().unwrap().independent - 1e-3).abs() < 1e-12);
    assert!(!application.schematic_editor.state().interactive_running);
    let count = application.analysis_results.result_count();
    set_value(&mut application, "V1", "1");
    let _ = application.update(Message::InteractiveTick);
    assert_eq!(application.schematic_editor.last_curves(), curves);
    assert_eq!(application.analysis_results.result_count(), count);
}

#[test]
fn interactive_lifecycle_unsupported_transient_settings_are_refused_in_both_modes() {
    for mode in ["mnIntTransient", "mnIntTransientSingleShot"] {
        let mut application = transient_test_application();
        application.handle(Message::TransientAnalysis(
            crate::transient_analysis::Message::StartingPointSelected(
                crate::transient_analysis::StartingPoint::UseInitialConditions,
            ),
        ));
        command(&mut application, mode);
        command(&mut application, "mnStartInteractive");
        assert!(!application.schematic_editor.state().interactive_running);
        assert!(!application.schematic_editor.has_run());
        assert!(
            application
                .schematic_editor
                .said()
                .unwrap()
                .contains("Use initial conditions")
        );
    }
}
