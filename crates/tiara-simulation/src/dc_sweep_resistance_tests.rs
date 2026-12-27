use super::*;
use crate::analysis_request::{DcTransferSettings, SweepSettings};
use crate::schematic_document::{Pin, Point, Sheet, WireKind};
use crate::spice_netlist::{Analysis, for_spice_command_execution, node_at};
use tiara_circuit::global_parameters::{GlobalParameterRow, GlobalParameters};

fn divider(pot: bool) -> (Sheet, Netlist, String) {
    let mut sheet = Sheet::default();
    for y in [0, 8, 16] {
        sheet.draw_wire(Point::new(0, y), Point::new(4, y), WireKind::Wire);
    }
    let pin = |name, y| Pin::new(name, Point::new(0, y));
    let pair = |height| vec![pin("1", 0), pin("2", height)];
    sheet.set_global_parameters(GlobalParameters {
        rows: vec![GlobalParameterRow::new("Load", "1k", true)],
        ..GlobalParameters::default()
    });
    if pot {
        sheet.place_pinned_with_designator(
            "POT",
            Point::new(0, 0),
            vec![pin("1", 0), pin("2", 16), pin("3", 8)],
            "1k",
            Some("P"),
        );
    } else {
        sheet.place_pinned_with_value("R", Point::new(0, 0), pair(8), "250");
    }
    sheet.place_pinned_with_value("R", Point::new(4, 8), pair(8), "Load");
    sheet.place_pinned_with_value("V", Point::new(4, 0), pair(16), "10");
    sheet.place_pinned("GND", Point::new(0, 16), vec![pin("1", 0)]);
    let deck = for_spice_command_execution(sheet.document(), "Sweep test");
    let node = node_at(sheet.document(), Point::new(4, 8)).unwrap();
    (sheet, deck, format!("V({node})"))
}

fn axis(label: &str, from: f64, to: f64, step: f64) -> DcSweepRange {
    DcSweepRange {
        source: label.into(),
        from: from.to_string(),
        to: to.to_string(),
        step: step.to_string(),
    }
}

fn solve(deck: &Netlist) -> Result<Table, String> {
    match &deck.asking {
        Some(Analysis::OperatingPoint) => crate::dc_solver::operating_point(deck),
        Some(Analysis::DcSweep {
            source,
            from,
            to,
            step,
        }) => crate::dc_solver::dc_sweep(
            deck,
            source,
            from.parse().unwrap(),
            to.parse().unwrap(),
            step.parse().unwrap(),
        ),
        _ => panic!("Expected an operating point or ordinary source sweep"),
    }
    .map_err(|why| why.to_string())
}

fn run(sheet: &Sheet, deck: &Netlist, main: DcSweepRange, outer: Option<DcSweepRange>) -> Table {
    let request = Request {
        main,
        nested: outer.map(NestedSweep::Linear),
    };
    CommandRequest::from_schematic(request, sheet.document())
        .unwrap()
        .run(deck, solve)
        .unwrap()
}

fn check(table: &Table, column: &str, expected: impl Fn(f64) -> f64) {
    let index = table
        .columns
        .iter()
        .position(|name| name == column)
        .unwrap();
    for row in &table.rows {
        let wanted = expected(row[0]);
        assert!(
            (wanted - row[index]).abs() < 1e-8,
            "{column} {row:?} expected {wanted}"
        );
    }
}

#[test]
fn resistor_sweeps_either_axis_without_changing_the_sheet_or_deck() {
    let (sheet, deck, output) = divider(false);
    let before = deck.clone();
    let original = sheet.document().clone();
    let upper = axis("R1", 3000., 1000., -1000.);
    let supply = axis("V1", 2., 6., 2.);
    let single = run(&sheet, &deck, upper.clone(), None);
    assert_eq!(single.columns[0], "R1");
    assert_eq!(single.column("R1").unwrap(), [3000., 2000., 1000.]);
    check(&single, &output, |r| 10_000. / (1000. + r));
    let table = run(&sheet, &deck, supply.clone(), Some(upper.clone()));
    assert_eq!(table.column("V1").unwrap(), [2., 4., 6.]);
    for ohms in [3000, 2000, 1000] {
        check(&table, &format!("{output} [R1={ohms}]"), |v| {
            v * 1000. / (1000. + f64::from(ohms))
        });
    }
    let reversed = run(&sheet, &deck, upper, Some(supply));
    for volts in [2, 4, 6] {
        check(&reversed, &format!("{output} [V1={volts}]"), |r| {
            f64::from(volts) * 1000. / (1000. + r)
        });
    }
    assert_eq!(before, deck);
    assert_eq!(&original, sheet.document());
}

#[test]
fn duplicate_resistor_labels_bind_the_correct_divider_leg_in_nested_sweeps() {
    let (mut sheet, _, output) = divider(false);
    let load = sheet.part_called("R2").unwrap();
    sheet.rename(load, "R1");
    let before = sheet.document().clone();
    let deck = for_spice_command_execution(sheet.document(), "Duplicate controls");
    let table = run(
        &sheet,
        &deck,
        axis("R1_2", 500., 1500., 500.),
        Some(axis("R1", 1000., 2000., 1000.)),
    );
    assert_eq!(table.column("R1_2").unwrap(), [500., 1000., 1500.]);
    for upper in [1000, 2000] {
        check(&table, &format!("{output} [R1={upper}]"), |lower| {
            10. * lower / (f64::from(upper) + lower)
        });
    }
    assert_eq!(sheet.document(), &before);
}

#[test]
fn resistor_and_global_parameter_rebind_each_case_in_both_orders() {
    let (sheet, deck, output) = divider(false);
    for (main, nested) in [("R1", "PARAM Load"), ("PARAM Load", "R1"), ("R1", "R2")] {
        let table = run(
            &sheet,
            &deck,
            axis(main, 500., 1500., 500.),
            Some(axis(nested, 1000., 2000., 1000.)),
        );
        assert_eq!(table.column(main).unwrap(), [500., 1000., 1500.]);
        for value in [1000, 2000] {
            check(&table, &format!("{output} [{nested}={value}]"), |inner| {
                let outer = f64::from(value);
                let load = if main == "R1" { outer } else { inner };
                10. * load / (outer + inner)
            });
        }
    }
}

#[test]
fn potentiometer_uses_pin_three_as_the_loaded_wiper_including_both_stops() {
    let (sheet, deck, output) = divider(true);
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    let before = deck.clone();
    for target in ["R1", "PARAM Load"] {
        let table = run(
            &sheet,
            &deck,
            axis("POT P1", 0., 100., 25.),
            Some(axis(target, 500., 1000., 500.)),
        );
        assert_eq!(table.column("POT P1").unwrap(), [0., 25., 50., 75., 100.]);
        for load in [500, 1000] {
            check(&table, &format!("{output} [{target}={load}]"), |percent| {
                let top = 10. * percent;
                let bottom = 1000. - top;
                let parallel = bottom * f64::from(load) / (bottom + f64::from(load));
                10. * parallel / (top + parallel)
            });
        }
    }
    assert_eq!(before, deck);
}

#[test]
fn nested_logarithmic_resistance_keeps_each_family_and_measured_coordinates() {
    let (sheet, deck, output) = divider(false);
    let request = Request {
        main: axis("R1", 500., 1500., 500.),
        nested: Some(NestedSweep::Logarithmic(LogarithmicRange {
            source: "R2".into(),
            from: "100".into(),
            to: "10000".into(),
            points: 3,
        })),
    };
    let command = CommandRequest::from_schematic(request, sheet.document()).unwrap();
    let mut families = 0;
    let table = command
        .run_measured(&deck, solve, |family| {
            assert_eq!(family.column("R1").unwrap(), [500., 1000., 1500.]);
            let column = family
                .columns
                .iter()
                .position(|name| *name == output)
                .unwrap();
            family.columns = vec!["R1".into(), "Vmeter".into()];
            for row in &mut family.rows {
                *row = vec![row[0], row[column]];
            }
            families += 1;
            Ok(())
        })
        .unwrap();
    assert_eq!(families, 3);
    for ohms in [100, 1000, 10000] {
        let load = f64::from(ohms);
        check(&table, &format!("Vmeter [R2={ohms}]"), |r| {
            10. * load / (r + load)
        });
    }
}

#[test]
fn potentiometer_uses_the_total_of_each_recompiled_parameter_case() {
    let (mut sheet, _, output) = divider(true);
    let pot = sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.kind == "POT")
        .unwrap()
        .id;
    sheet.set_value(pot, "2*Load");
    let deck = for_spice_command_execution(sheet.document(), "Parameterized potentiometer");
    let table = run(
        &sheet,
        &deck,
        axis("POT P1", 75., 25., -25.),
        Some(axis("PARAM Load", 1000., 2000., 1000.)),
    );
    assert_eq!(table.column("POT P1").unwrap(), [75., 50., 25.]);
    // Both track and load scale with Load. The ratio Vout/Vin should thus
    // depend only on the wiper setting and be identical in both families.
    for load in [1000, 2000] {
        check(
            &table,
            &format!("{output} [PARAM Load={load}]"),
            |percent| {
                let top = percent / 50.;
                let bottom = 2. - top;
                let lower = bottom / (1. + bottom);
                10. * lower / (lower + top)
            },
        );
    }
}

#[test]
fn invalid_generated_pot_cards_stop_before_the_first_solve() {
    let (sheet, deck, _) = divider(true);
    let request = CommandRequest::from_schematic(
        Request {
            main: axis("POT P1", 0., 100., 25.),
            nested: None,
        },
        sheet.document(),
    )
    .unwrap();
    for replacement in [
        "RP1_B nowhere 0 1k",
        "RP1_B n 0 1k extra",
        "RP1_B n 0 -500",
        "* deleted",
    ] {
        let mut damaged = deck.clone();
        let card = damaged
            .lines
            .iter_mut()
            .find(|s| s.starts_with("RP1_B "))
            .unwrap();
        *card = replacement.to_owned();
        let error = request
            .run(&damaged, |_| panic!("invalid wiper"))
            .unwrap_err();
        assert!(error.contains("RP1_B"), "{error}");
    }
}

#[test]
fn invalid_resistive_controls_stop_before_solving() {
    let (sheet, mut deck, _) = divider(false);
    for main in [
        axis("R1", -1., 1., 1.),
        axis("R1", 1., 0., -1.),
        axis("R3", 1., 2., 1.),
        axis("POT P1", 0., 100., 50.),
    ] {
        assert!(
            CommandRequest::from_schematic(Request { main, nested: None }, sheet.document())
                .is_err()
        );
    }
    let request = CommandRequest::from_schematic(
        Request {
            main: axis("R1", 1., 2., 1.),
            nested: None,
        },
        sheet.document(),
    )
    .unwrap();
    deck.lines.push("r1 a b 200".into());
    let failure = request.run(&deck, |_| panic!("ambiguous")).unwrap_err();
    assert!(failure.contains("ambiguous"), "{failure}");
    deck.lines
        .retain(|line| !line.to_lowercase().starts_with("r1 "));
    assert!(
        request
            .run(&deck, |_| panic!("missing"))
            .unwrap_err()
            .contains("missing")
    );
}

#[test]
fn invalid_pot_positions_and_nested_selection_are_refused_in_both_entry_points() {
    let (sheet, _, _) = divider(true);
    for (from, to, outer) in [(-1., 100., false), (0., 101., false), (0., 100., true)] {
        let pot = axis("POT P1", from, to, 1.);
        let request = if outer {
            Request {
                main: axis("V1", 1., 2., 1.),
                nested: Some(NestedSweep::Linear(pot)),
            }
        } else {
            Request {
                main: pot,
                nested: None,
            }
        };
        assert!(CommandRequest::from_schematic(request, sheet.document()).is_err());
        let pot = SweepSettings {
            input: "POT P1".into(),
            start: from.to_string(),
            end: to.to_string(),
            ..SweepSettings::default()
        };
        let settings = if outer {
            DcTransferSettings {
                main: SweepSettings {
                    input: "V1".into(),
                    ..SweepSettings::default()
                },
                nested: pot,
                ..DcTransferSettings::default()
            }
        } else {
            DcTransferSettings {
                main: pot,
                ..DcTransferSettings::default()
            }
        };
        assert!(settings.request(&["V1".into(), "POT P1".into()]).is_err());
    }
}

#[test]
fn spice_directive_does_not_inherit_the_dialog_resistor_selector() {
    let (sheet, deck, _) = divider(false);
    let parsed = tiara_circuit::spice_commands::dc::parse("R1 1 3 1").unwrap();
    let failure = CommandRequest::from_spice(parsed)
        .unwrap()
        .bind_document(sheet.document(), &deck)
        .unwrap_err();
    assert!(
        failure.contains("independent voltage or current source"),
        "{failure}"
    );
}
