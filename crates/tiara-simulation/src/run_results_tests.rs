use super::{append_transient_excitation, described, series_called, series_of};
use crate::simulator::{Table, table_of};
use crate::spice_netlist::{Netlist, TransientInitialState};

fn a_run() -> Table {
    table_of("time,V(1),V(2)\n0,10,5\n1e-3,9,4\n2e-3,8,3\n").unwrap()
}

#[test]
fn every_column_after_the_first_is_a_curve_over_it() {
    let found = series_of(&a_run());
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].name, "V(1)");
    assert_eq!(found[1].name, "V(2)");
}

#[test]
fn the_first_column_is_what_the_others_are_measured_against() {
    let found = series_of(&a_run());
    assert_eq!(found[0].axes.horizontal, "time");
    assert_eq!(found[0].axes.vertical, "V(1)");

    let points = &found[0].points;
    assert_eq!(points.len(), 3);
    assert!((points[0].independent - 0.0).abs() < f64::EPSILON);
    assert!((points[0].dependent - 10.0).abs() < f64::EPSILON);
    assert!((points[2].dependent - 8.0).abs() < f64::EPSILON);
}

#[test]
fn a_curve_can_be_had_by_name() {
    let table = a_run();
    assert_eq!(series_called(&table, "V(2)").unwrap().points.len(), 3);
    assert_eq!(series_called(&table, "V(9)"), None);
}

#[test]
fn a_table_of_one_column_has_nothing_measured_over_it() {
    let table = table_of("time\n0\n1\n").unwrap();
    assert!(series_of(&table).is_empty());
    assert_eq!(described(&table), "nothing was measured");
}

#[test]
fn a_table_of_nothing_at_all_gives_no_curves() {
    assert!(series_of(&Table::default()).is_empty());
}

#[test]
fn a_point_the_engine_could_not_write_leaves_a_gap() {
    // A cell that is not a number reads as NaN, and a curve does not
    // carry a point at nowhere.
    let table = table_of("time,V(1)\n0,10\n1,nonsense\n2,8\n").unwrap();
    let found = series_of(&table);
    assert_eq!(found[0].points.len(), 2);
}

#[test]
fn a_run_describes_itself_in_a_line() {
    assert_eq!(described(&a_run()), "2 curves over 3 points");
    assert_eq!(
        described(&table_of("time,V(1)\n0,1\n").unwrap()),
        "1 curve at 1 point"
    );
    assert_eq!(
        described(&table_of("time,V(1)\n0,1\n1,2\n").unwrap()),
        "1 curve over 2 points"
    );
    assert_eq!(
        described(&table_of("f,a,b\n0,1,2\n").unwrap()),
        "2 curves at 1 point"
    );
}

#[test]
fn a_frequency_sweep_reads_the_same_way_as_a_transient() {
    // Nothing here knows or cares which analysis it was: the first
    // column is the sweep, whatever it is called.
    let table = table_of("frequency,V(out)\n1,0.5\n10,0.4\n").unwrap();
    let found = series_of(&table);
    assert_eq!(found[0].axes.horizontal, "frequency");
    assert_eq!(found[0].points.len(), 2);
}

#[test]
fn hidden_excitations_still_drive_the_solve_and_need_no_external_columns() {
    let deck = Netlist {
        lines: vec![
            "I_Hidden 0 out PWL(0 1m 2u 3m)".into(),
            "R1 out 0 1k".into(),
            "V_Visible drive 0 PWL(0 0 2u 4)".into(),
        ],
        hidden_excitations: ["I_Hidden".to_owned()].into(),
        ..Netlist::default()
    };
    let result = crate::dc_solver::transient(&deck, 1e-6, 2e-6).unwrap();
    assert!((result.column("V(out)").unwrap()[2] - 3.0).abs() < 1e-10);
    for initial in [Some(TransientInitialState::Zero), None] {
        let mut table = result.clone();
        append_transient_excitation(&deck, &mut table, initial).unwrap();
        assert_eq!(table.columns.len(), result.columns.len() + 1);
        assert_eq!(table.columns.last().unwrap(), "Excitation V(V_Visible)");
        assert!((table.rows[2].last().unwrap() - 4.0).abs() < 1e-10);
    }
}

#[test]
fn transient_excitation_samples_current_at_its_dc_bias_then_its_pwl_values() {
    let deck = Netlist {
        lines: vec![
            "I1 0 out DC 2m PWL(0 0 2u 6m)".into(),
            "Vbias bias 0 DC 3 AC 2".into(),
        ],
        ..Netlist::default()
    };
    for (initial, first) in [
        (TransientInitialState::OperatingPoint, 2e-3),
        (TransientInitialState::Zero, 0.0),
    ] {
        let mut table = table_of("time,V(out)\n0,2\n1e-6,3\n2e-6,6").unwrap();
        append_transient_excitation(&deck, &mut table, Some(initial)).unwrap();
        assert_eq!(table.columns, ["time", "V(out)", "Excitation I(I1)"]);
        let samples = table.column("Excitation I(I1)").unwrap();
        for (sample, expected) in samples.into_iter().zip([first, 6e-3 / 2.0, 6e-3]) {
            assert!((sample - expected).abs() < 1e-15);
        }
    }
}

#[test]
fn external_transient_excitation_uses_terminal_differences_and_source_currents() {
    let deck = Netlist {
        lines: vec![
            "VDrive p n PULSE(0 2 0 1u 1u 2u 8u)".into(),
            "IDrive 0 out SIN(0 6m 1k)".into(),
        ],
        ..Netlist::default()
    };
    let mut table = table_of("time,V(P),V(N),I(IDRIVE)\n0,2,2,0\n1e-6,4,2,3e-3").unwrap();
    let original = table.clone();
    append_transient_excitation(&deck, &mut table, None).unwrap();
    assert_eq!(
        &table.columns[4..],
        ["Excitation V(VDrive)", "Excitation I(IDrive)"]
    );
    for (reported, projected) in original.rows.iter().zip(&table.rows) {
        assert_eq!(&projected[..4], reported);
        assert_eq!(&projected[4..], [reported[1] - reported[2], reported[3]]);
    }

    let mut missing = table_of("time,V(P),V(N)\n0,2,2").unwrap();
    let original = missing.clone();
    let error = append_transient_excitation(&deck, &mut missing, None).unwrap_err();
    assert!(error.contains("I(IDrive)"), "{error}");
    assert_eq!(missing, original);
}
