use super::*;

// SE-INTERACTIVE-LIFECYCLE-001: live DC must react to an edited source.
#[test]
fn interactive_lifecycle_dc_refreshes_after_a_source_value_change() {
    let mut application = transient_test_application();
    let _ = application.update(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("mnStartInteractive"),
    ));
    let previous = application.schematic_editor.last_curves();
    let source = application
        .schematic_editor
        .sheet()
        .document()
        .parts()
        .iter()
        .find(|part| part.label == "V1")
        .unwrap()
        .id;
    application
        .schematic_editor
        .sheet_mut()
        .set_value(source, "4");
    let _ = application.update(Message::SchematicEditor(schematic_editor::Message::NoOp));
    let curves = application.schematic_editor.last_curves();
    assert_ne!(curves, previous);
    let output = curves.iter().find(|curve| curve.name == "V(2)").unwrap();
    assert!((output.points[0].dependent - 4.0).abs() < 1e-9);
}

#[test]
fn interactive_lifecycle_start_exposes_the_stop_command() {
    let mut application = transient_test_application();
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("mnStartInteractive"),
    ));
    assert!(schematic_editor::command_state::is_shown(
        "mnStopInteractive",
        false,
        application.schematic_editor.state()
    ));
}

#[test]
fn interactive_lifecycle_digital_uses_the_gate_solver() {
    let mut application = TiaraApplication::default();
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("mnIntDigital"),
    ));
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("mnStartInteractive"),
    ));
    assert_eq!(
        application.schematic_editor.said(),
        Some("Cannot run: there are no gates on this sheet")
    );
}

fn dc_nested_test_application() -> TiaraApplication {
    use tiara_core::schematic_document::{Pin, Point, WireKind};
    let mut application = TiaraApplication::default();
    let sheet = application.schematic_editor.sheet_mut();
    for y in [0, 8, 16, 24] {
        sheet.draw_wire(Point::new(0, y), Point::new(4, y), WireKind::Wire);
    }
    for (kind, y, span, value) in [
        ("V", 0, 16, "0"),
        ("V", 24, -8, "0"),
        ("R", 0, 8, "1k"),
        ("R", 24, -16, "1k"),
    ] {
        let part = sheet.place_pinned(
            kind,
            Point::new(0, y),
            vec![
                Pin::new("1", Point::new(0, 0)),
                Pin::new("2", Point::new(0, span)),
            ],
        );
        sheet.set_value(part, value);
    }
    sheet.place_pinned(
        "GND",
        Point::new(0, 16),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("DCTransferCharacteristic"),
    ));
    application
}

fn configure_dc_nested(application: &mut TiaraApplication) {
    use crate::dc_transfer_analysis::Message as Dc;
    for message in [
        Dc::EndChanged("2".to_owned()),
        Dc::PointsChanged("3".to_owned()),
        Dc::TabChosen(1),
        Dc::InputChosen("V2".to_owned()),
        Dc::EndChanged("2".to_owned()),
        Dc::PointsChanged("3".to_owned()),
    ] {
        application.handle(Message::DcTransferAnalysis(message));
    }
}

// DC-NESTED-RUN-001: check every output point, repeat, and publication.
#[test]
fn dc_nested_accept_publishes_complete_named_families_and_repeat_keeps_them() {
    let mut application = dc_nested_test_application();
    let before = application.schematic_editor.sheet().document().clone();
    let history = application.schematic_editor.sheet().can_undo();
    configure_dc_nested(&mut application);
    let _ = application.update(Message::DcTransferAnalysis(
        crate::dc_transfer_analysis::Message::Accepted,
    ));
    assert_eq!(application.active_window(), WindowKind::AnalysisResults);
    assert!(!application.dock.holds(WindowKind::DcTransferAnalysis));
    assert_eq!(application.schematic_editor.sheet().document(), &before);
    assert_eq!(application.schematic_editor.sheet().can_undo(), history);
    let curves = application.schematic_editor.last_curves();
    for outer in 0..3 {
        let curve = curves
            .iter()
            .find(|curve| curve.name == format!("V(2) [V2={outer}]"))
            .unwrap();
        assert_eq!(curve.points.len(), 3);
        for point in &curve.points {
            assert!((point.dependent - point.independent.midpoint(f64::from(outer))).abs() < 1e-10);
        }
    }
    let count = application.analysis_results.result_count();
    assert!(application.schematic_editor.state().has_run_a_simulation);
    let _ = application.update(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("RunLastSimulation"),
    ));
    assert_eq!(application.schematic_editor.last_curves(), curves);
    assert_eq!(application.analysis_results.result_count(), count + 1);
}

fn configure_dc_nested_logarithmic(application: &mut TiaraApplication, descending: bool) {
    use crate::dc_transfer_analysis::{Message as Dc, SweepType};
    configure_dc_nested(application);
    application.handle(Message::DcTransferAnalysis(Dc::StartChanged(
        "1".to_owned(),
    )));
    application.handle(Message::DcTransferAnalysis(Dc::EndChanged(
        "100".to_owned(),
    )));
    application.handle(Message::DcTransferAnalysis(Dc::SweepTypeSelected(
        SweepType::Logarithmic,
    )));
    if descending {
        for message in [
            Dc::TabChosen(0),
            Dc::StartChanged("2".to_owned()),
            Dc::EndChanged("0".to_owned()),
        ] {
            application.handle(Message::DcTransferAnalysis(message));
        }
    }
}

// DC-NESTED-LOG-RUN-001: verify real host control routing and every output.
#[test]
fn dc_nested_logarithmic_host_publishes_physical_families_and_repeats_the_whole_request() {
    use crate::dc_transfer_analysis::Message as Dc;
    for descending in [false, true] {
        let mut application = dc_nested_test_application();
        let document = application.schematic_editor.sheet().document().clone();
        let history = application.schematic_editor.sheet().can_undo();
        configure_dc_nested_logarithmic(&mut application, descending);
        application.handle(Message::DcTransferAnalysis(Dc::Accepted));
        assert!(!application.dock.holds(WindowKind::DcTransferAnalysis));
        let curves = application.schematic_editor.last_curves();
        let outputs = curves
            .iter()
            .filter(|curve| curve.name.starts_with("V(2)"))
            .collect::<Vec<_>>();
        assert_eq!(outputs.len(), 3);
        for (curve, outer) in outputs.iter().zip([1.0, 10.0, 100.0]) {
            assert_eq!(curve.name, format!("V(2) [V2={outer}]"));
            assert_eq!(curve.points.len(), 3);
            for (at, point) in curve.points.iter().enumerate() {
                let at = i32::try_from(at).unwrap();
                let input = f64::from(if descending { 2 - at } else { at });
                assert!((point.independent - input).abs() < 1e-12);
                assert!((point.dependent - input.midpoint(outer)).abs() < 1e-10);
            }
        }
        let accepted = application.dc_transfer_analysis.clone();
        let count = application.analysis_results.result_count();
        application.handle(Message::SchematicEditor(
            schematic_editor::Message::MenuCommand("RunLastSimulation"),
        ));
        assert_eq!(application.schematic_editor.last_curves(), curves);
        assert_eq!(application.analysis_results.result_count(), count + 1);
        for escape in [false, true] {
            application.handle(Message::SchematicEditor(
                schematic_editor::Message::MenuCommand("DCTransferCharacteristic"),
            ));
            application.handle(Message::DcTransferAnalysis(Dc::EndChanged("9".to_owned())));
            if escape {
                let _ = application.update(Message::KeyPressed(
                    iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                    iced::keyboard::Modifiers::empty(),
                ));
            } else {
                application.handle(Message::DcTransferAnalysis(Dc::Cancelled));
            }
            assert_eq!(application.dc_transfer_analysis, accepted);
            assert!(!application.dock.holds(WindowKind::DcTransferAnalysis));
            assert_eq!(application.analysis_results.result_count(), count + 1);
            assert_eq!(application.schematic_editor.last_curves(), curves);
        }
        assert_eq!(application.schematic_editor.sheet().document(), &document);
        assert_eq!(application.schematic_editor.sheet().can_undo(), history);
    }
}

#[test]
fn dc_nested_logarithmic_failure_preserves_results_and_keeps_settings_open() {
    use crate::dc_transfer_analysis::Message as Dc;
    let mut application = dc_nested_test_application();
    configure_dc_nested_logarithmic(&mut application, false);
    application.handle(Message::DcTransferAnalysis(Dc::Accepted));
    let curves = application.schematic_editor.last_curves();
    assert!(!curves.is_empty());
    let count = application.analysis_results.result_count();
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("DCTransferCharacteristic"),
    ));
    let sheet = application.schematic_editor.sheet_mut();
    let resistor = sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.label == "R1")
        .unwrap()
        .id;
    sheet.set_value(resistor, "invalid-resistance");
    application.handle(Message::DcTransferAnalysis(Dc::Accepted));
    assert!(application.dock.holds(WindowKind::DcTransferAnalysis));
    assert_eq!(application.schematic_editor.last_curves(), curves);
    assert_eq!(application.analysis_results.result_count(), count);
}

#[test]
fn dc_nested_logarithmic_repeat_is_replaced_by_another_analysis_or_interactive_run() {
    use crate::dc_transfer_analysis::Message as Dc;
    for command in ["CalculateNodalVoltages", "mnStartInteractive"] {
        let mut application = dc_nested_test_application();
        configure_dc_nested_logarithmic(&mut application, false);
        application.handle(Message::DcTransferAnalysis(Dc::Accepted));
        assert_eq!(
            application
                .schematic_editor
                .last_curves()
                .iter()
                .filter(|curve| curve.name.starts_with("V(2)"))
                .count(),
            3
        );
        application.handle(Message::SchematicEditor(
            schematic_editor::Message::MenuCommand(command),
        ));
        application.handle(Message::SchematicEditor(
            schematic_editor::Message::MenuCommand("RunLastSimulation"),
        ));
        let curves = application.schematic_editor.last_curves();
        let output = curves.iter().find(|curve| curve.name == "V(2)").unwrap();
        assert_eq!(output.points.len(), 1);
        assert!(output.points[0].dependent.abs() < 1e-12);
        assert!(curves.iter().all(|curve| !curve.name.contains("[V2=")));
    }
}

#[test]
fn dc_nested_logarithmic_switching_to_linear_replaces_the_schedule() {
    use crate::dc_transfer_analysis::{Message as Dc, SweepType};
    let mut application = dc_nested_test_application();
    configure_dc_nested_logarithmic(&mut application, false);
    application.handle(Message::DcTransferAnalysis(Dc::Accepted));
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("DCTransferCharacteristic"),
    ));
    application.handle(Message::DcTransferAnalysis(Dc::SweepTypeSelected(
        SweepType::Linear,
    )));
    application.handle(Message::DcTransferAnalysis(Dc::Accepted));
    let curves = application.schematic_editor.last_curves();
    let names = curves
        .iter()
        .filter(|curve| curve.name.starts_with("V(2)"))
        .map(|curve| curve.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, ["V(2) [V2=1]", "V(2) [V2=50.5]", "V(2) [V2=100]"]);
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("RunLastSimulation"),
    ));
    assert_eq!(application.schematic_editor.last_curves(), curves);
}

// DC-DESCENDING-RUN-001: actual menu/input/accept/repeat/cancel routes.
#[test]
fn descending_dc_host_preserves_curve_order_repeat_and_cancel_state() {
    use crate::dc_transfer_analysis::Message as Dc;
    for main_descending in [false, true] {
        for nested_descending in [None, Some(false), Some(true)] {
            let mut application = dc_nested_test_application();
            let before = application.schematic_editor.sheet().document().clone();
            let history = application.schematic_editor.sheet().can_undo();
            let main = if main_descending { [2, 0] } else { [0, 2] };
            for message in [
                Dc::StartChanged(main[0].to_string()),
                Dc::EndChanged(main[1].to_string()),
                Dc::PointsChanged("3".to_owned()),
            ] {
                application.handle(Message::DcTransferAnalysis(message));
            }
            let outer = nested_descending.map_or_else(
                || vec![0],
                |descending| {
                    let bounds = if descending { [2, 0] } else { [0, 2] };
                    for message in [
                        Dc::TabChosen(1),
                        Dc::InputChosen("V2".to_owned()),
                        Dc::StartChanged(bounds[0].to_string()),
                        Dc::EndChanged(bounds[1].to_string()),
                        Dc::PointsChanged("3".to_owned()),
                    ] {
                        application.handle(Message::DcTransferAnalysis(message));
                    }
                    if descending {
                        vec![2, 1, 0]
                    } else {
                        vec![0, 1, 2]
                    }
                },
            );
            application.handle(Message::DcTransferAnalysis(Dc::Accepted));
            assert!(!application.dock.holds(WindowKind::DcTransferAnalysis));
            let curves = application.schematic_editor.last_curves();
            let outputs = curves
                .iter()
                .filter(|curve| curve.name.starts_with("V(2)"))
                .collect::<Vec<_>>();
            assert_eq!(outputs.len(), outer.len());
            for (curve, value) in outputs.iter().zip(outer) {
                let name = if nested_descending.is_some() {
                    format!("V(2) [V2={value}]")
                } else {
                    "V(2)".to_owned()
                };
                assert_eq!(curve.name, name);
                assert_eq!(curve.points.len(), 3);
                for (at, point) in curve.points.iter().enumerate() {
                    let index = i32::try_from(at).unwrap();
                    let input = f64::from(if main_descending { 2 - index } else { index });
                    assert!((point.independent - input).abs() < 1e-12);
                    assert!((point.dependent - input.midpoint(f64::from(value))).abs() < 1e-10);
                }
            }
            let accepted = application.dc_transfer_analysis.clone();
            let count = application.analysis_results.result_count();
            application.handle(Message::SchematicEditor(
                schematic_editor::Message::MenuCommand("RunLastSimulation"),
            ));
            assert_eq!(application.schematic_editor.last_curves(), curves);
            assert_eq!(application.analysis_results.result_count(), count + 1);
            for escape in [false, true] {
                application.handle(Message::SchematicEditor(
                    schematic_editor::Message::MenuCommand("DCTransferCharacteristic"),
                ));
                application.handle(Message::DcTransferAnalysis(Dc::EndChanged("9".to_owned())));
                if escape {
                    let _ = application.update(Message::KeyPressed(
                        iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                        iced::keyboard::Modifiers::empty(),
                    ));
                } else {
                    application.handle(Message::DcTransferAnalysis(Dc::Cancelled));
                }
                assert_eq!(application.dc_transfer_analysis, accepted);
                assert!(!application.dock.holds(WindowKind::DcTransferAnalysis));
                assert_eq!(application.analysis_results.result_count(), count + 1);
                assert_eq!(application.schematic_editor.last_curves(), curves);
            }
            assert_eq!(application.schematic_editor.sheet().document(), &before);
            assert_eq!(application.schematic_editor.sheet().can_undo(), history);
        }
    }
}

#[test]
fn dc_nested_cancel_and_escape_restore_the_last_accepted_settings() {
    use crate::dc_transfer_analysis::Message as Dc;
    let mut application = dc_nested_test_application();
    configure_dc_nested(&mut application);
    application.handle(Message::DcTransferAnalysis(Dc::Accepted));
    let accepted = application.dc_transfer_analysis.clone();
    let before = application.schematic_editor.sheet().document().clone();
    let count = application.analysis_results.result_count();
    for cancel_with_escape in [false, true] {
        application.handle(Message::SchematicEditor(
            schematic_editor::Message::MenuCommand("DCTransferCharacteristic"),
        ));
        application.handle(Message::DcTransferAnalysis(Dc::EndChanged("9".to_owned())));
        if cancel_with_escape {
            let _ = application.update(Message::KeyPressed(
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                iced::keyboard::Modifiers::empty(),
            ));
        } else {
            application.handle(Message::DcTransferAnalysis(Dc::Cancelled));
        }
        assert!(!application.dock.holds(WindowKind::DcTransferAnalysis));
        assert_eq!(application.dc_transfer_analysis, accepted);
        assert_eq!(application.analysis_results.result_count(), count);
        assert_eq!(application.schematic_editor.sheet().document(), &before);
    }
}

#[test]
fn dc_nested_unsupported_options_are_named_and_publish_nothing() {
    use crate::dc_transfer_analysis::{Message as Dc, SweepType};
    for (option, name) in [
        (Dc::SweepTypeSelected(SweepType::Logarithmic), "logarithmic"),
        (Dc::HysteresisToggled(true), "Hysteresis"),
        (Dc::FineDcToggled(true), "Fine DC"),
    ] {
        let mut application = dc_nested_test_application();
        configure_dc_nested(&mut application);
        application.handle(Message::DcTransferAnalysis(option));
        application.handle(Message::DcTransferAnalysis(Dc::Accepted));
        assert!(application.dock.holds(WindowKind::DcTransferAnalysis));
        assert!(
            application
                .schematic_editor
                .said()
                .unwrap_or_default()
                .contains(name)
        );
        assert!(!application.schematic_editor.has_run());
        assert_eq!(application.analysis_results.result_count(), 0);
    }
}

#[test]
fn dc_nested_failure_keeps_previous_results_and_the_settings_dialog() {
    use crate::dc_transfer_analysis::Message as Dc;
    let mut application = dc_nested_test_application();
    configure_dc_nested(&mut application);
    application.handle(Message::DcTransferAnalysis(Dc::Accepted));
    let curves = application.schematic_editor.last_curves();
    let count = application.analysis_results.result_count();
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("DCTransferCharacteristic"),
    ));
    let sheet = application.schematic_editor.sheet_mut();
    let resistor = sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.label == "R1")
        .unwrap()
        .id;
    sheet.set_value(resistor, "invalid-resistance");
    application.handle(Message::DcTransferAnalysis(Dc::Accepted));
    assert!(application.dock.holds(WindowKind::DcTransferAnalysis));
    assert_eq!(application.schematic_editor.last_curves(), curves);
    assert_eq!(application.analysis_results.result_count(), count);
    assert!(
        application
            .schematic_editor
            .said()
            .unwrap_or_default()
            .starts_with("Cannot run:")
    );
}

#[test]
fn dc_nested_source_validation_uses_the_current_sheet() {
    use crate::dc_transfer_analysis::Message as Dc;
    for logarithmic in [false, true] {
        let mut application = dc_nested_test_application();
        if logarithmic {
            configure_dc_nested_logarithmic(&mut application, false);
            let sheet = application.schematic_editor.sheet_mut();
            let nested = sheet
                .document()
                .parts()
                .iter()
                .find(|part| part.label == "V2")
                .unwrap()
                .id;
            sheet.rename(nested, "V9");
        } else {
            configure_dc_nested(&mut application);
            application.schematic_editor.sheet_mut().clear();
        }
        application.handle(Message::DcTransferAnalysis(Dc::Accepted));
        assert!(application.dock.holds(WindowKind::DcTransferAnalysis));
        let input = if logarithmic {
            "Nested sweep input"
        } else {
            "Main sweep input"
        };
        assert!(
            application
                .schematic_editor
                .said()
                .unwrap_or_default()
                .contains(input)
        );
        assert!(!application.schematic_editor.has_run());
    }
}

#[test]
fn dc_nested_off_runs_only_the_main_sweep_and_keeps_the_nested_range() {
    use crate::dc_transfer_analysis::{Message as Dc, NO_NESTED_INPUT};
    for logarithmic in [false, true] {
        let mut application = dc_nested_test_application();
        if logarithmic {
            configure_dc_nested_logarithmic(&mut application, false);
        } else {
            configure_dc_nested(&mut application);
        }
        application.handle(Message::DcTransferAnalysis(Dc::InputChosen(
            NO_NESTED_INPUT.to_owned(),
        )));
        application.handle(Message::DcTransferAnalysis(Dc::Accepted));
        assert_eq!(application.active_window(), WindowKind::AnalysisResults);
        assert_eq!(
            application.dc_transfer_analysis.nested().end,
            if logarithmic { "100" } else { "2" }
        );
        let curves = application.schematic_editor.last_curves();
        assert!(curves.iter().all(|curve| !curve.name.contains("[V2=")));
        let output = curves.iter().find(|curve| curve.name == "V(2)").unwrap();
        assert_eq!(output.points.len(), 3);
        assert!(
            output
                .points
                .iter()
                .all(|point| (point.dependent - point.independent / 2.0).abs() < 1e-10)
        );
    }
}

// DC-NESTED-RUN-001: selecting the menu opens settings before a run.
#[test]
fn dc_nested_menu_opens_settings_without_starting_a_run() {
    let mut application = transient_test_application();
    let before = application.schematic_editor.sheet().document().clone();
    let _ = application.update(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("DCTransferCharacteristic"),
    ));
    assert_eq!(
        application.active_window().title(),
        "DC Transfer Characteristic"
    );
    assert!(!application.schematic_editor.has_run());
    assert_eq!(application.schematic_editor.sheet().document(), &before);
}

pub(super) fn transient_test_application() -> TiaraApplication {
    use tiara_core::schematic_document::{Pin, Point, WireKind};

    let mut application = TiaraApplication::default();
    let sheet = application.schematic_editor.sheet_mut();
    for y in [0, 8, 16] {
        sheet.draw_wire(Point::new(0, y), Point::new(4, y), WireKind::Wire);
    }
    for (kind, y, span, value) in [("V", 0, 16, "10"), ("R", 0, 8, "1k"), ("C", 8, 8, "1u")] {
        let part = sheet.place_pinned(
            kind,
            Point::new(0, y),
            vec![
                Pin::new("1", Point::new(0, 0)),
                Pin::new("2", Point::new(0, span)),
            ],
        );
        sheet.set_value(part, value);
    }
    sheet.place_pinned(
        "GND",
        Point::new(0, 16),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    application
}

// TRAN-RUN-CANCEL-001: use the messages emitted by the menu and buttons.
#[test]
fn transient_accept_runs_and_publishes_the_configured_response() {
    let mut application = transient_test_application();
    let before = application.schematic_editor.sheet().document().clone();
    let _ = application.update(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("Transient"),
    ));
    assert_eq!(application.active_window(), WindowKind::TransientAnalysis);
    assert!(!application.schematic_editor.has_run());
    let _ = application.update(Message::TransientAnalysis(
        crate::transient_analysis::Message::EndDisplayChanged("1m".to_owned()),
    ));
    let _ = application.update(Message::TransientAnalysis(
        crate::transient_analysis::Message::StartingPointSelected(
            crate::transient_analysis::StartingPoint::ZeroInitialValues,
        ),
    ));
    let _ = application.update(Message::TransientAnalysis(
        crate::transient_analysis::Message::Accepted,
    ));

    assert_eq!(application.active_window(), WindowKind::AnalysisResults);
    assert!(!application.dock.holds(WindowKind::TransientAnalysis));
    assert_eq!(application.schematic_editor.sheet().document(), &before);
    let curves = application.schematic_editor.last_curves();
    let capacitor = curves.iter().find(|curve| curve.name == "V(2)").unwrap();
    assert!(capacitor.points.len() > 100);
    assert!(capacitor.points[0].dependent.abs() < 1e-9);
    let last = capacitor.points.last().unwrap();
    assert!((last.independent - 1e-3).abs() < 1e-12);
    let expected = 10.0 * (1.0 - (-1.0_f64).exp());
    assert!((last.dependent - expected).abs() < 0.01);
}

#[test]
fn transient_cancel_closes_without_running_and_restores_accepted_settings() {
    let mut application = transient_test_application();
    let before = application.schematic_editor.sheet().document().clone();
    let _ = application.update(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("Transient"),
    ));
    let _ = application.update(Message::TransientAnalysis(
        crate::transient_analysis::Message::EndDisplayChanged("2m".to_owned()),
    ));
    let _ = application.update(Message::TransientAnalysis(
        crate::transient_analysis::Message::Cancelled,
    ));
    assert!(!application.dock.holds(WindowKind::TransientAnalysis));
    assert!(!application.schematic_editor.has_run());
    assert_eq!(application.analysis_results.result_count(), 0);
    assert_eq!(application.transient_analysis.end_display(), "1u");
    assert_eq!(application.schematic_editor.sheet().document(), &before);
}

#[test]
fn transient_invalid_input_keeps_the_dialog_open_and_reports_the_field() {
    for end in ["bad", "-1m", "0", "1/0"] {
        let mut application = transient_test_application();
        let _ = application.update(Message::SchematicEditor(
            schematic_editor::Message::MenuCommand("Transient"),
        ));
        let _ = application.update(Message::TransientAnalysis(
            crate::transient_analysis::Message::EndDisplayChanged(end.to_owned()),
        ));
        let _ = application.update(Message::TransientAnalysis(
            crate::transient_analysis::Message::Accepted,
        ));
        assert_eq!(application.active_window(), WindowKind::TransientAnalysis);
        assert!(!application.schematic_editor.has_run());
        assert!(
            application
                .schematic_editor
                .said()
                .unwrap_or_default()
                .contains("End display")
        );
    }
}

#[test]
fn transient_operating_point_starts_storage_charged() {
    let mut application = transient_test_application();
    let _ = application.update(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("Transient"),
    ));
    let _ = application.update(Message::TransientAnalysis(
        crate::transient_analysis::Message::EndDisplayChanged("1m".to_owned()),
    ));
    let _ = application.update(Message::TransientAnalysis(
        crate::transient_analysis::Message::Accepted,
    ));
    let curves = application.schematic_editor.last_curves();
    let capacitor = curves.iter().find(|curve| curve.name == "V(2)").unwrap();
    assert!(
        capacitor
            .points
            .iter()
            .all(|point| (point.dependent - 10.0).abs() < 1e-8)
    );
}

#[test]
fn transient_display_start_hides_early_samples_without_resetting_storage() {
    let mut application = transient_test_application();
    let _ = application.update(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("Transient"),
    ));
    for message in [
        crate::transient_analysis::Message::StartDisplayChanged("0.5m".to_owned()),
        crate::transient_analysis::Message::EndDisplayChanged("1m".to_owned()),
        crate::transient_analysis::Message::StartingPointSelected(
            crate::transient_analysis::StartingPoint::ZeroInitialValues,
        ),
        crate::transient_analysis::Message::Accepted,
    ] {
        let _ = application.update(Message::TransientAnalysis(message));
    }
    let curves = application.schematic_editor.last_curves();
    let capacitor = curves.iter().find(|curve| curve.name == "V(2)").unwrap();
    assert!(
        capacitor
            .points
            .iter()
            .all(|point| point.independent >= 0.5e-3 - 1e-12)
    );
    assert!(capacitor.points.first().unwrap().dependent > 3.0);
    let expected = 10.0 * (1.0 - (-1.0_f64).exp());
    assert!((capacitor.points.last().unwrap().dependent - expected).abs() < 0.01);
}

#[test]
fn transient_unsupported_options_report_their_names_without_running() {
    for (message, name) in [
        (
            crate::transient_analysis::Message::StartingPointSelected(
                crate::transient_analysis::StartingPoint::UseInitialConditions,
            ),
            "Use initial conditions",
        ),
        (
            crate::transient_analysis::Message::UseSwitchModelToggled(true),
            "Use switch model",
        ),
        (
            crate::transient_analysis::Message::DrawExcitationToggled(false),
            "excitation",
        ),
    ] {
        let mut application = transient_test_application();
        let _ = application.update(Message::SchematicEditor(
            schematic_editor::Message::MenuCommand("Transient"),
        ));
        let _ = application.update(Message::TransientAnalysis(message));
        let _ = application.update(Message::TransientAnalysis(
            crate::transient_analysis::Message::Accepted,
        ));
        assert_eq!(application.active_window(), WindowKind::TransientAnalysis);
        assert!(!application.schematic_editor.has_run());
        assert!(application.schematic_editor.said().unwrap().contains(name));
    }
}

#[test]
fn transient_escape_cancels_the_dialog_instead_of_only_cancelling_the_editor_tool() {
    let mut application = transient_test_application();
    let _ = application.update(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("Transient"),
    ));
    let _ = application.update(Message::KeyPressed(
        iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
        iced::keyboard::Modifiers::empty(),
    ));
    assert!(!application.dock.holds(WindowKind::TransientAnalysis));
    assert!(!application.schematic_editor.has_run());
}

#[test]
fn configured_analysis_results_appear_without_an_extra_editor_message() {
    let mut application = transient_test_application();
    let _ = application.update(Message::SchematicEditor(
        schematic_editor::Message::MenuRootPressed(0),
    ));
    assert!(application.schematic_editor.menu_is_open());
    let _ = application.update(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("CalculateNodalVoltages"),
    ));
    assert_eq!(application.active_window(), WindowKind::AnalysisResults);
    assert!(!application.schematic_editor.menu_is_open());
    let before = application.analysis_results.result_count();
    application.show_any_new_run();
    assert_eq!(application.analysis_results.result_count(), before);
}

#[test]
fn every_catalogued_window_builds_its_content() {
    let application = TiaraApplication::default();

    for kind in WindowKind::ALL {
        let _ = application.content_for(kind);
    }
}

#[test]
fn shell_messages_reach_the_dock_routes() {
    let mut application = TiaraApplication::default();
    let pane = application.dock.focused();

    application.handle(Message::DockFocused(pane));
    application.handle(Message::DockTabSelected(pane, 0));
    application.handle(Message::DockTabClosed(pane, 0));

    assert_eq!(application.active_window(), WindowKind::SchematicEditor);
}

#[test]
fn special_window_messages_reach_each_owned_window() {
    let mut application = TiaraApplication::default();

    application.handle(Message::AboutTina(
        crate::about_box::Message::DedicationEntered,
    ));
    application.handle(Message::ComponentExplorer(
        crate::component_explorer::Message::SearchChanged("R1".to_owned()),
    ));
    application.handle(Message::GlobalParameterEditor(
        crate::global_parameter_editor::Message::Shown,
    ));
    application.handle(Message::LtspiceImport(
        crate::ltspice_import::Message::FileNameChanged("example.asc".to_owned()),
    ));
    application.handle(Message::MacroProperties(
        crate::macro_properties::Message::NameChanged("macro".to_owned()),
    ));
    application.handle(Message::NetlistEditor(crate::netlist_editor::Message::New));
    application.handle(Message::NumericalFormat(
        crate::numerical_format::Message::DisplayedPrecisionChanged("6".to_owned()),
    ));
    application.handle(Message::SelectTinaFolder(
        crate::select_tina_folder::Message::IncludeExamplesChanged(true),
    ));

    assert_eq!(application.active_window(), WindowKind::SchematicEditor);
}

#[test]
fn first_window_group_routes_every_message() {
    let mut application = TiaraApplication::default();

    application.handle(Message::AcMultisineAnalysis(
        crate::ac_multisine_analysis::Message::AmplitudeChanged("1".to_owned()),
    ));
    application.handle(Message::AnalysisModeSelection(
        crate::analysis_mode_selection::Message::TemperatureStartChanged("20".to_owned()),
    ));
    application.handle(Message::AnalysisOptions(
        crate::analysis_options::Message::GlitchControlChanged("1".to_owned()),
    ));
    application.handle(Message::AnalysisParameters(
        crate::analysis_parameters::Message::DescriptionChanged("test".to_owned()),
    ));
    application.handle(Message::AnalysisResults(
        crate::analysis_results::Message::CommandSelected,
    ));
    application.handle(Message::BatchSimulation(
        crate::batch_simulation::Message::Cancel,
    ));
    application.handle(Message::BillOfMaterials(
        crate::bill_of_materials::Message::ClosePressed,
    ));
    application.handle(Message::BlockWizard(crate::block_wizard::Message::NoOp));
    application.handle(Message::ComponentBarEditor(
        crate::component_bar_editor::Message::NameChanged("item".to_owned()),
    ));
    application.handle(Message::Converters(
        crate::converters::Message::TextChanged(0, "1".to_owned()),
    ));
    application.handle(Message::DesignTool(
        crate::design_tool::Message::TitleChanged("design".to_owned()),
    ));
    application.handle(Message::DigitalSignalGenerator(
        crate::digital_signal_generator::Message::TextChanged(0, "1".to_owned()),
    ));

    assert_eq!(application.active_window(), WindowKind::SchematicEditor);
}

#[test]
fn second_window_group_routes_every_message() {
    let mut application = TiaraApplication::default();

    application.handle(Message::DrawingPreferences(
        crate::drawing_preferences::Message::Cancel,
    ));
    application.handle(Message::EquationEditor(
        crate::equation_editor::Message::New,
    ));
    application.handle(Message::ExamManager(
        crate::exam_manager::Message::TabSelected(0),
    ));
    application.handle(Message::FilterDesign(
        crate::filter_design::Message::TextChanged(0, "1".to_owned()),
    ));
    application.handle(Message::FindComponent(
        crate::find_component::Message::QueryChanged("R".to_owned()),
    ));
    application.handle(Message::FlowchartEditor(
        crate::flowchart_editor::Message::PageChosen(0),
    ));
    application.handle(Message::FootprintNameEditor(
        crate::footprint_name_editor::Message::RowSelected(0),
    ));
    application.handle(Message::FourierSeries(
        crate::fourier_series::Message::StartTimeChanged("0".to_owned()),
    ));
    application.handle(Message::FrequencySpectrum(
        crate::frequency_spectrum::Message::StartTimeChanged("0".to_owned()),
    ));
    application.handle(Message::FunctionGenerator(
        crate::function_generator::Message::ChannelChosen("A".to_owned()),
    ));
    application.handle(Message::InsertText(
        crate::insert_text::Message::BodyChanged("text".to_owned()),
    ));
    application.handle(Message::InteractiveMode(
        crate::interactive_mode::Message::SimulationTimeUnitChanged("ms".to_owned()),
    ));

    assert_eq!(application.active_window(), WindowKind::SchematicEditor);
}

#[test]
fn third_window_group_routes_every_message() {
    let mut application = TiaraApplication::default();

    application.handle(Message::Interpreter(
        crate::interpreter::Message::PasteText(Some("1 + 1".to_owned())),
    ));
    application.handle(Message::LogicAnalyzer(crate::logic_analyzer::Message::NoOp));
    application.handle(Message::LogicDesign(
        crate::logic_design::Message::VariableCountChanged("2".to_owned()),
    ));
    application.handle(Message::MacroWizard(
        crate::macro_wizard::Message::NameChanged("macro".to_owned()),
    ));
    application.handle(Message::MapFaultToHardware(
        crate::map_fault_to_hardware::Message::NoOp,
    ));
    application.handle(Message::Multimeter(crate::multimeter::Message::NoOp));
    application.handle(Message::NetworkAnalyzer(
        crate::signal_analyzer::Message::NoOp,
    ));
    application.handle(Message::Oscilloscope(
        crate::oscilloscope::Message::TriggerModeChosen("Auto".to_owned()),
    ));
    application.handle(Message::PcbComponentWizard(
        crate::pcb_component_wizard::Message::NoOp,
    ));
    application.handle(Message::PcbDesign(
        crate::pcb_design::Message::WidthChanged("100".to_owned()),
    ));
    application.handle(Message::PcbViewer(crate::pcb_viewer::Message::MenuSelected));
    application.handle(Message::ProtectCircuit(
        crate::protect_circuit::Message::NoOp,
    ));

    assert_eq!(application.active_window(), WindowKind::SchematicEditor);
}

#[test]
fn fourth_window_group_routes_every_message() {
    let mut application = TiaraApplication::default();

    application.handle(Message::PythonShell(
        crate::python_shell::Message::HideMarker,
    ));
    application.handle(Message::SchematicReconciliation(
        crate::schematic_reconciliation::Message::TextChanged(0, "R1".to_owned()),
    ));
    application.handle(Message::SchematicSymbolEditor(
        crate::schematic_symbol_editor::Message::Redraw,
    ));
    application.handle(Message::SerialMonitor(
        crate::serial_monitor::Message::SendTextChanged("data".to_owned()),
    ));
    application.handle(Message::SignalAnalyzer(
        crate::signal_analyzer::Message::NoOp,
    ));
    application.handle(Message::SpectrumAnalyzer(
        crate::signal_analyzer::Message::NoOp,
    ));
    application.handle(Message::SpiceCommandEditor(
        crate::spice_command_editor::Message::CommandChanged(0, ".OP".to_owned()),
    ));
    application.handle(Message::SpiceExport(
        crate::spice_export::Message::CancelPressed,
    ));
    application.handle(Message::SymbolTable(crate::symbol_table::Message::NoOp));
    application.handle(Message::TestAndMeasurementOptions(
        crate::test_and_measurement_options::Message::Cancel,
    ));
    application.handle(Message::TransientAnalysis(
        crate::transient_analysis::Message::StartDisplayChanged("0".to_owned()),
    ));
    application.handle(Message::XyRecorder(
        crate::xy_recorder::Message::TextChanged(0, "1".to_owned()),
    ));

    assert_eq!(application.active_window(), WindowKind::SchematicEditor);
}

#[test]
fn a_run_is_drawn_once_and_brings_its_window_forward() {
    let mut application = TiaraApplication::default();
    assert_eq!(application.analysis_results.result_count(), 0);

    // Stand in for a run having happened.
    application.schematic_editor.pretend_it_ran(
        tiara_core::simulator::table_of("time,V(1),V(2)\n0,10,5\n1,9,4\n").unwrap(),
    );
    application.show_any_new_run();

    assert!(application.analysis_results.result_count() > 0);
    assert_eq!(application.active_window(), WindowKind::AnalysisResults);

    // Asking again draws nothing more: a run is taken once.
    let before = application.analysis_results.result_count();
    application.show_any_new_run();
    assert_eq!(application.analysis_results.result_count(), before);
}

#[test]
fn a_message_that_started_no_run_draws_nothing() {
    let mut application = TiaraApplication::default();
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("mnERC"),
    ));
    assert_eq!(application.analysis_results.result_count(), 0);
}

#[test]
fn a_steady_state_run_asks_for_a_transient_when_that_is_the_method() {
    let mut application = TiaraApplication::default();
    application.schematic_editor.disconnect_simulator();
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("SteadyStateSolver"),
    ));
    // Transient is the method the dialog starts on, so it asked - and
    // there is no simulator here to answer.
    assert_eq!(
        application.schematic_editor.said(),
        Some("Cannot run: no simulator was found")
    );
}

#[test]
fn the_jacobian_methods_say_they_have_no_netlist_rather_than_running() {
    let mut application = TiaraApplication::default();
    let _ = application.steady_state_analysis.update(
        crate::steady_state_analysis::Message::SteadyStateMethodChanged(
            crate::steady_state_analysis::SteadyStateMethod::BroydenUpdateJacobian,
        ),
    );

    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("SteadyStateSolver"),
    ));
    let said = application.schematic_editor.said().unwrap();
    assert!(said.contains("Broyden update Jacobian"), "{said}");
    assert!(said.contains("no netlist"), "{said}");
}

#[test]
fn an_ac_transfer_is_run_over_what_its_dialog_holds() {
    let mut application = TiaraApplication::default();
    application.schematic_editor.disconnect_simulator();
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("ACTransferCharateristic"),
    ));
    // It got as far as asking; there is no simulator here to answer.
    assert_eq!(
        application.schematic_editor.said(),
        Some("Cannot run: no simulator was found")
    );
}

#[test]
fn a_dc_sweep_needs_a_source_on_the_sheet_and_says_so() {
    let mut application = TiaraApplication::default();
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("DCTransferCharacteristic"),
    ));
    assert_eq!(application.active_window(), WindowKind::DcTransferAnalysis);
    application.handle(Message::DcTransferAnalysis(
        crate::dc_transfer_analysis::Message::Accepted,
    ));
    assert_eq!(
        application.schematic_editor.said(),
        Some("Main sweep input must name one available voltage or current source")
    );
}

#[test]
fn a_dc_sweep_takes_the_sources_the_sheet_offers() {
    let mut application = TiaraApplication::default();
    let sheet = application.schematic_editor.sheet_mut();
    let source = sheet.place("V", tiara_core::schematic_document::Point::new(0, 0));
    sheet.rename(source, "V1".to_owned());

    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("DCTransferCharacteristic"),
    ));
    assert_eq!(application.dc_transfer_analysis.main().input, "V1");
    assert_eq!(application.active_window(), WindowKind::DcTransferAnalysis);
    assert!(!application.schematic_editor.has_run());
}

#[test]
fn the_five_interactive_commands_choose_a_mode_and_run_nothing() {
    // All five share one handler in the original, which stores the
    // menu item's Tag and nothing else.
    let mut application = TiaraApplication::default();
    for mode in crate::schematic_editor::InteractiveMode::ALL {
        application.handle(Message::SchematicEditor(
            schematic_editor::Message::MenuCommand(mode.command()),
        ));
        assert_eq!(
            application.schematic_editor.interactive_mode(),
            mode,
            "{} should choose its mode",
            mode.command()
        );
        assert_eq!(
            application.schematic_editor.said(),
            Some(format!("Interactive: {}", mode.caption()).as_str())
        );
    }
}

#[test]
fn interactive_start_runs_whichever_mode_is_chosen() {
    let mut application = TiaraApplication::default();
    application.schematic_editor.disconnect_simulator();
    // DC is the mode it starts on, and it asks for an operating point.
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("mnStartInteractive"),
    ));
    assert_eq!(
        application.schematic_editor.said(),
        Some("Cannot run: no simulator was found")
    );
}

#[test]
fn interactive_digital_names_the_missing_gates() {
    let mut application = TiaraApplication::default();
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("mnIntDigital"),
    ));
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("mnStartInteractive"),
    ));
    assert_eq!(
        application.schematic_editor.said(),
        Some("Cannot run: there are no gates on this sheet")
    );
}

#[test]
fn the_spice_editor_opens_on_the_netlist_of_the_sheet() {
    let mut application = TiaraApplication::default();
    let sheet = application.schematic_editor.sheet_mut();
    sheet.draw_wire(
        tiara_core::schematic_document::Point::new(0, 0),
        tiara_core::schematic_document::Point::new(4, 0),
        tiara_core::schematic_document::WireKind::Wire,
    );
    sheet.draw_wire(
        tiara_core::schematic_document::Point::new(0, 8),
        tiara_core::schematic_document::Point::new(4, 8),
        tiara_core::schematic_document::WireKind::Wire,
    );
    let resistor = sheet.place_pinned(
        "R",
        tiara_core::schematic_document::Point::new(0, 0),
        vec![
            tiara_core::schematic_document::Pin::new(
                "1",
                tiara_core::schematic_document::Point::new(0, 0),
            ),
            tiara_core::schematic_document::Pin::new(
                "2",
                tiara_core::schematic_document::Point::new(0, 8),
            ),
        ],
    );
    sheet.set_value(resistor, "1k");

    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("mnSPiceEditor"),
    ));

    assert_eq!(application.active_window(), WindowKind::NetlistEditor);
    let shown = application.netlist_editor.text();
    assert!(shown.contains("R1 1 2 1k"), "{shown}");
    assert!(shown.contains(".END"), "{shown}");
}

#[test]
fn a_netlist_someone_has_been_typing_into_is_not_overwritten() {
    let mut application = TiaraApplication::default();
    application.netlist_editor.show_netlist("V1 1 0 10");
    application.netlist_editor.mark_modified_for_test();

    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("mnSPiceEditor"),
    ));

    assert_eq!(application.netlist_editor.text(), "V1 1 0 10");
}

#[test]
fn application_opens_the_schematic_editor_without_a_window_switcher() {
    let application = TiaraApplication::default();

    assert_eq!(application.active_window(), WindowKind::SchematicEditor);
}

#[test]
fn the_editor_title_leads_with_the_document() {
    // The original titles the window `Noname - Schematic Editor` until the
    // circuit is saved; naming only the window loses which circuit is open.
    let application = TiaraApplication::default();

    assert_eq!(application.title(), "Noname - Schematic Editor");
}

#[test]
fn another_window_is_titled_by_the_resource_alone() {
    let mut application = TiaraApplication::default();

    application.handle(Message::ShowWindow(WindowKind::Oscilloscope));

    assert_eq!(application.active_window(), WindowKind::Oscilloscope);
    assert_eq!(application.title(), WindowKind::Oscilloscope.title());
}

#[test]
fn about_ok_closes_its_docked_surface_without_document_changes() {
    let mut application = TiaraApplication::default();
    application.handle(Message::ShowWindow(WindowKind::AboutTina));
    assert!(application.dock.holds(WindowKind::AboutTina));

    application.handle(Message::AboutTina(crate::about_box::Message::OkPressed));

    assert!(!application.dock.holds(WindowKind::AboutTina));
    assert_eq!(application.active_window(), WindowKind::SchematicEditor);
    assert!(application.schematic_editor.sheet().document().is_empty());
    assert!(!application.schematic_editor.state().can_undo);
}

#[test]
fn numerical_format_accept_closes_its_docked_surface() {
    // Scenario: NUMFMT-OK-001.
    let mut application = TiaraApplication::default();
    application.numerical_format.initialize_from_interpreter(
        crate::numerical_format::InterpreterNumericalSettings::default(),
        false,
    );
    application.handle(Message::ShowWindow(WindowKind::NumericalFormat));

    application.handle(Message::NumericalFormat(
        crate::numerical_format::Message::Accept,
    ));

    assert!(!application.dock.holds(WindowKind::NumericalFormat));
    assert_eq!(application.active_window(), WindowKind::SchematicEditor);
}

#[test]
fn numerical_format_cancel_closes_without_applying_edits() {
    // Scenario: NUMFMT-CANCEL-001.
    let initial = crate::numerical_format::InterpreterNumericalSettings::default();
    let mut application = TiaraApplication::default();
    application
        .numerical_format
        .initialize_from_interpreter(initial, false);
    application.handle(Message::ShowWindow(WindowKind::NumericalFormat));
    application.handle(Message::NumericalFormat(
        crate::numerical_format::Message::DisplayedPrecisionChanged(String::from("6")),
    ));

    application.handle(Message::NumericalFormat(
        crate::numerical_format::Message::Cancel,
    ));

    assert!(!application.dock.holds(WindowKind::NumericalFormat));
    assert_eq!(application.numerical_format.target(), Some(initial));
}

#[test]
fn numerical_format_rejected_accept_keeps_its_docked_surface_open() {
    // Scenario: NUMFMT-OK-001.
    let mut application = TiaraApplication::default();
    application.numerical_format.initialize_from_interpreter(
        crate::numerical_format::InterpreterNumericalSettings::default(),
        false,
    );
    application.handle(Message::ShowWindow(WindowKind::NumericalFormat));
    application.handle(Message::NumericalFormat(
        crate::numerical_format::Message::DisplayedPrecisionChanged(String::from("13")),
    ));

    application.handle(Message::NumericalFormat(
        crate::numerical_format::Message::Accept,
    ));

    assert!(application.dock.holds(WindowKind::NumericalFormat));
    assert_eq!(application.active_window(), WindowKind::NumericalFormat);
    assert_eq!(
        application.numerical_format.first_error(),
        Some("Displayed precision must not exceed 12.")
    );
}

#[test]
fn a_menu_command_that_names_a_window_opens_it() {
    let mut application = TiaraApplication::default();

    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("Oscilloscope"),
    ));

    assert_eq!(application.active_window(), WindowKind::Oscilloscope);
}

#[test]
fn a_menu_command_that_names_no_window_leaves_the_editor_showing() {
    let mut application = TiaraApplication::default();

    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("mnNew"),
    ));

    assert_eq!(application.active_window(), WindowKind::SchematicEditor);
}

#[test]
fn application_applies_a_signex_shape_custom_theme() {
    let mut application = TiaraApplication::default();
    let default_theme = CustomThemeFile::default();
    let custom_theme = CustomThemeFile {
        name: "TIARA Blue".to_owned(),
        tokens: crate::shared::theme::ThemeTokens {
            accent: crate::shared::theme::ThemeColor::rgb(0x11, 0x66, 0xCC),
            ..default_theme.tokens
        },
        ..default_theme
    };
    let json = serde_json::to_string(&custom_theme).expect("custom theme JSON");

    application
        .apply_theme_json(&json)
        .expect("applied custom theme");

    assert_eq!(application.theme, custom_theme);
}

#[test]
fn invalid_custom_theme_keeps_the_active_theme() {
    let mut application = TiaraApplication::default();
    let original_theme = application.theme.clone();

    assert!(application.apply_theme_json("{}").is_err());
    assert_eq!(application.theme, original_theme);
}

#[test]
fn a_shortcut_reaches_the_command_the_menu_shows_it_against() {
    let mut application = TiaraApplication::default();
    assert_eq!(application.active_window(), WindowKind::SchematicEditor);

    // Shift+Ctrl+D is what the menu shows beside Tools > Diagram Window.
    application.handle(Message::KeyPressed(
        iced::keyboard::Key::Character("d".into()),
        iced::keyboard::Modifiers::CTRL | iced::keyboard::Modifiers::SHIFT,
    ));

    assert_eq!(application.active_window(), WindowKind::AnalysisResults);
}

#[test]
fn a_key_press_that_names_no_command_changes_nothing() {
    let mut application = TiaraApplication::default();

    application.handle(Message::KeyPressed(
        iced::keyboard::Key::Character("q".into()),
        iced::keyboard::Modifiers::empty(),
    ));

    assert_eq!(application.active_window(), WindowKind::SchematicEditor);
}

#[test]
fn a_shortcut_whose_command_is_greyed_does_nothing() {
    // Ctrl+S is shown against Save, which an empty sheet greys.
    let mut application = TiaraApplication::default();

    application.handle(Message::KeyPressed(
        iced::keyboard::Key::Character("s".into()),
        iced::keyboard::Modifiers::CTRL,
    ));

    assert_eq!(application.active_window(), WindowKind::SchematicEditor);
}

#[test]
fn an_instrument_opens_beside_the_circuit_rather_than_over_it() {
    let mut application = TiaraApplication::default();
    application.handle(Message::ShowWindow(WindowKind::Oscilloscope));

    // The instrument has the keyboard, and the circuit is still docked.
    assert_eq!(application.active_window(), WindowKind::Oscilloscope);
    assert_eq!(application.dock.regions(), 2);
    assert!(application.dock.holds(WindowKind::SchematicEditor));
}

#[test]
fn instruments_after_the_first_share_the_region_beside_the_circuit() {
    let mut application = TiaraApplication::default();
    application.handle(Message::ShowWindow(WindowKind::Oscilloscope));
    application.handle(Message::ShowWindow(WindowKind::Multimeter));

    assert_eq!(application.dock.regions(), 2);
    assert_eq!(application.dock.docked().len(), 3);
}

#[test]
fn closing_an_instrument_leaves_the_circuit_with_the_keyboard() {
    let mut application = TiaraApplication::default();
    application.handle(Message::ShowWindow(WindowKind::Oscilloscope));

    let beside = *application
        .dock
        .panes()
        .iter()
        .map(|(pane, _)| pane)
        .find(|pane| **pane != application.dock.editors_region())
        .unwrap();
    application.handle(Message::DockTabClosed(beside, 0));

    assert_eq!(application.dock.regions(), 1);
    assert_eq!(application.active_window(), WindowKind::SchematicEditor);
}

#[test]
fn the_title_follows_whichever_region_has_the_keyboard() {
    let mut application = TiaraApplication::default();
    assert!(application.title().ends_with("Schematic Editor"));

    application.handle(Message::ShowWindow(WindowKind::Oscilloscope));
    assert_eq!(application.title(), WindowKind::Oscilloscope.title());

    application.handle(Message::ShowWindow(WindowKind::SchematicEditor));
    assert!(application.title().ends_with("Schematic Editor"));
}

#[test]
fn the_dock_draws_with_the_circuit_and_an_instrument_in_it() {
    // Builds the whole widget tree, which is what catches a layout the
    // pane grid will not take before anyone opens the window.
    let mut application = TiaraApplication::default();
    let _ = application.view();

    application.handle(Message::ShowWindow(WindowKind::Oscilloscope));
    application.handle(Message::ShowWindow(WindowKind::Multimeter));
    let _ = application.view();
}

#[test]
fn the_global_parameter_editor_opens_from_its_menu_command() {
    // It has had its logic ported for some time and could not be shown,
    // because its update wanted an expression evaluator the shell did
    // not have. It has one now.
    let mut application = TiaraApplication::default();
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("mnSetGlobalParameters"),
    ));

    assert_eq!(
        application.active_window(),
        WindowKind::GlobalParameterEditor
    );
    let _ = application.view();
}

#[test]
fn the_global_parameter_editor_works_its_expressions_out() {
    let mut application = TiaraApplication::default();
    application.handle(Message::GlobalParameterEditor(
        crate::global_parameter_editor::Message::Shown,
    ));
    // Nothing to work out yet, and nothing broke trying.
    let _ = application.view();
}

#[test]
fn the_ltspice_import_dialog_opens_from_its_menu_command() {
    let mut application = TiaraApplication::default();
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("mnLTSpiceImport"),
    ));

    assert_eq!(application.active_window(), WindowKind::LtspiceImport);
    let _ = application.view();
}

#[test]
fn a_circuit_the_import_read_reaches_the_editor() {
    let folder = std::env::temp_dir().join(format!("tiara-shell-import-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let source = folder.join("divider.asc");
    std::fs::write(
        &source,
        "Version 4
SYMBOL res 0 0 R0
SYMATTR InstName R1
",
    )
    .unwrap();

    let mut application = TiaraApplication::default();
    // What the dialog's own task does once the file has been read.
    {
        use crate::ltspice_import::LtspiceSchematicPort;
        let services = application.ltspice_import.services();
        let mut services = services.lock().unwrap();
        services.create_new_schematic().unwrap();
        services.import_ltspice_source(&source).unwrap();
    }

    // Any message from the dialog makes the shell look for what was read.
    application.handle(Message::LtspiceImport(
        crate::ltspice_import::Message::FileNameChanged(String::new()),
    ));

    assert_eq!(application.active_window(), WindowKind::SchematicEditor);
    assert_eq!(
        application
            .schematic_editor
            .sheet()
            .document()
            .parts()
            .len(),
        1
    );

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn every_repository_ltspice_example_reaches_the_editor() {
    use crate::ltspice_import::LtspiceSchematicPort;

    let examples = std::path::Path::new(env!("TIARA_EXAMPLES")).to_path_buf();
    let mut sources = walkdir::WalkDir::new(&examples)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .map(walkdir::DirEntry::into_path)
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("asc"))
        })
        .collect::<Vec<_>>();
    sources.sort();
    assert!(
        !sources.is_empty(),
        "{} has no LTspice examples",
        examples.display()
    );

    for source in sources {
        let mut application = TiaraApplication::default();
        {
            let services = application.ltspice_import.services();
            let mut services = services.lock().unwrap();
            services.create_new_schematic().unwrap();
            services
                .import_ltspice_source(&source)
                .unwrap_or_else(|error| panic!("{}: {error}", source.display()));
        }

        application.handle(Message::LtspiceImport(
            crate::ltspice_import::Message::FileNameChanged(String::new()),
        ));

        let document = application.schematic_editor.sheet().document();
        assert_eq!(
            application.active_window(),
            WindowKind::SchematicEditor,
            "{} did not reach the schematic editor",
            source.display()
        );
        assert!(
            !document.parts().is_empty() && !document.wires().is_empty(),
            "{} produced no usable circuit",
            source.display()
        );
        assert!(
            !document.is_modified(),
            "{} was marked as an unsaved edit",
            source.display()
        );
    }
}

#[test]
fn the_two_windows_the_original_will_not_open_still_open_here() {
    // Their commands are greyed in the original - one because its
    // handler is a stub, one because the original was never driven into
    // a macro - so neither was ever photographed. They were built from
    // their forms, and they open.
    let mut application = TiaraApplication::default();

    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("mnSPiceEditor"),
    ));
    assert_eq!(application.active_window(), WindowKind::NetlistEditor);
    let _ = application.view();

    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("mnEditMacroProperties"),
    ));
    assert_eq!(application.active_window(), WindowKind::MacroProperties);
    let _ = application.view();
}

#[test]
fn the_component_explorer_shows_the_circuits_and_their_parts() {
    let mut application = TiaraApplication::default();
    application
        .schematic_editor
        .sheet_mut()
        .place("R", tiara_core::schematic_document::Point::new(2, 2));

    let tree = application.circuit_tree();
    assert_eq!(tree.len(), 2, "one circuit and one part in it");
    assert_eq!(tree[0].depth, 0);
    assert_eq!(tree[1].depth, 1);
    assert!(tree[1].label.starts_with("R1 (R)"));
    assert!(tree[0].node.circuit_object.is_none());
    assert!(tree[1].node.circuit_object.is_some());
}

#[test]
fn choosing_a_part_in_the_explorer_picks_it_out_on_the_sheet() {
    let mut application = TiaraApplication::default();
    let id = application
        .schematic_editor
        .sheet_mut()
        .place("R", tiara_core::schematic_document::Point::new(2, 2));
    application.schematic_editor.sheet_mut().clear_selection();

    let tree = application.circuit_tree();
    application.handle(Message::ComponentExplorer(
        crate::component_explorer::Message::TreeSelectionChanged(Some(tree[1].node)),
    ));

    assert!(
        application
            .schematic_editor
            .sheet()
            .document()
            .is_selected(id)
    );
}

#[test]
fn the_component_explorer_opens_from_its_menu_command() {
    let mut application = TiaraApplication::default();
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("mnComponentExplorer"),
    ));

    assert_eq!(application.active_window(), WindowKind::ComponentExplorer);
    let _ = application.view();
}

#[test]
fn the_component_bar_editor_opens_from_its_menu_command() {
    let mut application = TiaraApplication::default();
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("mnComponentRackEditor"),
    ));

    assert_eq!(application.active_window(), WindowKind::ComponentBarEditor);
    let _ = application.view();
}

#[test]
fn the_new_macro_wizard_opens_from_its_menu_command() {
    let mut application = TiaraApplication::default();
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("mnMacroManager"),
    ));

    assert_eq!(application.active_window(), WindowKind::MacroWizard);
    let _ = application.view();
}

#[test]
fn alt_and_a_letter_opens_a_menu_from_the_shell() {
    let mut application = TiaraApplication::default();
    assert!(!application.schematic_editor.menu_is_open());

    application.handle(Message::KeyPressed(
        iced::keyboard::Key::Character("f".into()),
        iced::keyboard::Modifiers::ALT,
    ));
    assert!(application.schematic_editor.menu_is_open());
    let _ = application.view();
}

#[test]
fn a_letter_inside_an_open_menu_runs_its_command() {
    let mut application = TiaraApplication::default();
    application.handle(Message::KeyPressed(
        iced::keyboard::Key::Character("f".into()),
        iced::keyboard::Modifiers::ALT,
    ));
    // New, which starts a second circuit.
    application.handle(Message::KeyPressed(
        iced::keyboard::Key::Character("n".into()),
        iced::keyboard::Modifiers::empty(),
    ));

    assert!(!application.schematic_editor.menu_is_open());
    assert_eq!(application.schematic_editor.circuits().len(), 2);
}

#[test]
fn a_shortcut_still_works_while_no_menu_is_open() {
    // The menu takes the key only when one is open or Alt is held, so
    // the shortcuts the menu advertises are untouched.
    let mut application = TiaraApplication::default();
    application.handle(Message::KeyPressed(
        iced::keyboard::Key::Character("n".into()),
        iced::keyboard::Modifiers::CTRL,
    ));
    assert_eq!(application.schematic_editor.circuits().len(), 2);
}

#[test]
fn undo_and_redo_shortcuts_change_the_active_document() {
    let mut application = TiaraApplication::default();
    application.handle(Message::SchematicEditor(schematic_editor::Message::PickUp(
        "R",
    )));
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::SheetClicked(4, 6),
    ));
    assert_eq!(
        application
            .schematic_editor
            .sheet()
            .document()
            .parts()
            .len(),
        1
    );

    application.handle(Message::KeyPressed(
        iced::keyboard::Key::Character("z".into()),
        iced::keyboard::Modifiers::CTRL,
    ));

    assert!(application.schematic_editor.sheet().document().is_empty());
    assert!(application.schematic_editor.state().can_redo);

    application.handle(Message::KeyPressed(
        iced::keyboard::Key::Character("y".into()),
        iced::keyboard::Modifiers::CTRL,
    ));

    assert_eq!(
        application
            .schematic_editor
            .sheet()
            .document()
            .parts()
            .len(),
        1
    );
    assert!(!application.schematic_editor.state().can_redo);
}

#[test]
fn escape_cancels_active_placement_before_the_next_sheet_press() {
    let mut application = TiaraApplication::default();
    application.handle(Message::SchematicEditor(schematic_editor::Message::PickUp(
        "R",
    )));
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::SheetPressed(2, 2),
    ));
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::SheetReleased(2, 2),
    ));

    application.handle(Message::KeyPressed(
        iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
        iced::keyboard::Modifiers::empty(),
    ));
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::SheetPressed(8, 8),
    ));
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::SheetReleased(8, 8),
    ));

    assert_eq!(
        application
            .schematic_editor
            .sheet()
            .document()
            .parts()
            .len(),
        1
    );
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("mnUndo"),
    ));
    assert!(application.schematic_editor.sheet().document().is_empty());
}

#[test]
fn a_new_edit_clears_redo_without_touching_another_document() {
    let mut application = TiaraApplication::default();
    application.handle(Message::SchematicEditor(schematic_editor::Message::PickUp(
        "R",
    )));
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::SheetClicked(2, 2),
    ));
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::MenuCommand("mnNew"),
    ));
    application.handle(Message::SchematicEditor(schematic_editor::Message::PickUp(
        "C",
    )));
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::SheetClicked(6, 6),
    ));
    application.handle(Message::KeyPressed(
        iced::keyboard::Key::Character("z".into()),
        iced::keyboard::Modifiers::CTRL,
    ));
    assert!(application.schematic_editor.state().can_redo);

    application.handle(Message::SchematicEditor(schematic_editor::Message::PickUp(
        "L",
    )));
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::SheetClicked(8, 8),
    ));

    assert!(!application.schematic_editor.state().can_redo);
    application.handle(Message::SchematicEditor(
        schematic_editor::Message::SelectDocument(0),
    ));
    assert_eq!(
        application.schematic_editor.sheet().document().parts()[0].kind,
        "R"
    );
}

fn configure_select_tina_folder(application: &mut TiaraApplication) {
    application.handle(Message::ShowWindow(WindowKind::SelectTinaFolder));
    application.select_tina_folder.open_with_installations(
        vec![crate::select_tina_folder::Installation {
            display_name: "TINA 16".to_owned(),
            install_location: r"C:\TINA16".to_owned(),
            program_folder: "Tina16".to_owned(),
            settings_dir: Some(r"C:\TINA16\Settings".to_owned()),
            catalog_dir: Some(r"C:\TINA16\Catalog".to_owned()),
        }],
        crate::select_tina_folder::ImportDestination {
            folders: crate::select_tina_folder::TinaFolders {
                tina: std::path::PathBuf::from(r"C:\TIARA"),
                settings: std::path::PathBuf::from(r"C:\TIARA\Settings"),
                catalog: std::path::PathBuf::from(r"C:\TIARA\Catalog"),
            },
            temporary: std::path::PathBuf::from(r"C:\TIARA\Temp"),
            ini: std::path::PathBuf::from(r"C:\TIARA\TINA.INI"),
            catalog_database_subfolder: std::path::PathBuf::from("DATABASES"),
        },
    );
    application.handle(Message::SelectTinaFolder(
        crate::select_tina_folder::Message::InstallationSelected(0),
    ));
}

#[test]
fn select_tina_folder_cancel_and_escape_close_the_host_without_document_changes() {
    let mut application = TiaraApplication::default();
    configure_select_tina_folder(&mut application);
    assert!(application.dock.holds(WindowKind::SelectTinaFolder));

    application.handle(Message::SelectTinaFolder(
        crate::select_tina_folder::Message::CancelPressed,
    ));

    assert!(!application.dock.holds(WindowKind::SelectTinaFolder));
    assert!(application.schematic_editor.sheet().document().is_empty());

    configure_select_tina_folder(&mut application);
    application.handle(Message::KeyPressed(
        iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
        iced::keyboard::Modifiers::empty(),
    ));

    assert!(!application.dock.holds(WindowKind::SelectTinaFolder));
    assert_eq!(application.active_window(), WindowKind::SchematicEditor);
    assert!(application.schematic_editor.sheet().document().is_empty());
}

#[test]
fn select_tina_folder_enter_uses_the_enabled_go_route() {
    let mut application = TiaraApplication::default();
    configure_select_tina_folder(&mut application);
    assert!(application.select_tina_folder.can_import());

    application.handle(Message::KeyPressed(
        iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter),
        iced::keyboard::Modifiers::empty(),
    ));

    assert_eq!(
        application.select_tina_folder.status(),
        &crate::select_tina_folder::ImportStatus::Copying
    );
    assert!(application.dock.holds(WindowKind::SelectTinaFolder));
}
#[test]
fn menu_dismissal_pointer_events_reach_buttons_through_the_docked_application() {
    use crate::widget_test_host::WidgetTestHost;
    use iced::mouse::{Button, Event as MouseEvent};
    use iced::{Event, Point, Size};

    let mut application = super::TiaraApplication::default();
    let mut host = WidgetTestHost::new(Size::new(1000.0, 700.0));
    let mut click = |application: &mut super::TiaraApplication, at: Point| {
        for event in [
            MouseEvent::CursorMoved { position: at },
            MouseEvent::ButtonPressed(Button::Left),
            MouseEvent::ButtonReleased(Button::Left),
        ] {
            let messages = host.event(application.view(), Event::Mouse(event), at);
            for message in messages {
                let _ = application.update(message);
            }
        }
    };
    let root = Point::new(16.0, 45.0);
    click(&mut application, root);
    assert!(application.schematic_editor.menu_is_open());
    click(&mut application, root);
    assert!(!application.schematic_editor.menu_is_open());
    application
        .schematic_editor
        .update(crate::schematic_editor::Message::PickUp("R"));
    click(&mut application, root);
    assert!(application.schematic_editor.menu_is_open());
    click(&mut application, Point::new(700.0, 400.0));
    assert!(!application.schematic_editor.menu_is_open());
    assert!(application.schematic_editor.sheet().document().is_empty());
}
