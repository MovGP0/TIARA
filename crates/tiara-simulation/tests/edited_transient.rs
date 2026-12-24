use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};
use tiara_simulation::{
    analysis_request::{StartingPoint, TransientSettings},
    editable_netlist::{TransientRun, compile},
    simulator::Table,
};

fn run(text: &str, fields: Option<&TransientSettings>) -> Table {
    let TransientRun::Results(table) = compile(text)
        .and_then(|p| p.transient(fields))
        .unwrap_or_else(|e| panic!("{e:?}"))
    else {
        panic!("expected a transient")
    };
    table
}

const RC: &str = "RC\nVdrive In 0 PULSE(0 5 0 1n 1n 5m 10m)\nR1 IN Out 1k\nC1 OUT 0 1u\n";

#[test]
fn pulse_charges_during_hidden_window_then_discharges_with_signed_source_current() {
    let t = run(&format!("{RC}.tran 10u 7m 2m 1u\n.end"), None);
    assert_eq!(
        t.columns,
        [
            "time",
            "V(In)",
            "V(Out)",
            "I(Vdrive)",
            "Excitation V(Vdrive)"
        ]
    );
    assert_eq!(t.rows.len(), 501);
    for (n, row) in (0..=500).zip(&t.rows) {
        let s = f64::from(n).mul_add(1e-5, 0.002);
        let x = s / 1e-3;
        let v = if x <= 5. {
            5. * (1. - (-x).exp())
        } else {
            5. * (1. - (-5_f64).exp()) * (5. - x).exp()
        };
        assert!((row[0] - s).abs() < 1e-14);
        assert!((row[2] - v).abs() < 0.002, "{row:?} {v}");
        assert!((row[1] - row[4]).abs() < 1e-12);
        assert!((row[3] - (row[2] - row[1]) / 1000.).abs() < 1e-12);
    }
}

#[test]
fn saved_and_zero_storage_and_operating_point_are_independent() {
    let deck = "IC\nV1 a 0 5\nR1 a b 1k\nC1 b 0 1u IC=2\nL1 c 0 1m IC=1m\nR2 c 0 1k\n";
    for (option, start, coil) in [("UIC", 2., -1.), ("SKIPBP", 2., -1.), ("", 5., 0.)] {
        let t = run(&format!("{deck}.tran 1u 20u {option}\n.end"), None);
        assert!((t.rows[0][2] - start).abs() < 1e-10);
        assert!((t.rows[0][3] - coil).abs() < 1e-10);
    }
    let text = format!("{deck}.end");
    let fields = TransientSettings {
        starting_point: StartingPoint::ZeroInitialValues,
        ..Default::default()
    };
    let t = run(&text, Some(&fields));
    assert!(t.rows[0][2].abs() < 1e-10);
    assert!(t.rows[0][3].abs() < 1e-10);
}

const JUNCTION: &str = "Detector\nVsrc In 0 DC 0 PWL(0 0 1p -5 1u -5)\nR1 In Out 1k\nD1 Out 0 det\n.model Det D(CJO=10p VJ=1 M=0.5)\n";

#[test]
fn named_junction_charge_matches_integrated_nonlinear_capacitance() {
    let t = run(&format!("{JUNCTION}.tran 20p 20n 0 10p\n.end"), None);
    let root = 6_f64.sqrt();
    for row in &t.rows {
        // Integral of C(v) dv / ((-5-v)/R), with u = sqrt(1-v).
        let u = (1. - row[2]).sqrt();
        let elapsed =
            1e-8 / root * (((root + u) / (root - u)).ln() - ((root + 1.) / (root - 1.)).ln());
        assert!((elapsed - row[0]).abs() < 5e-11, "{row:?} -> {elapsed}");
    }
}

#[test]
fn bias_and_source_jumps_preserve_charge_including_series_resistance() {
    let t = run(
        "Jump\nV1 a 0 DC -1 PULSE(-1 -2 1n 0 0 10n 30n)\nR1 a b 1k\nD1 b 0 DM\n.model DM D(CJO=1n RS=100 M=0)\n.tran 1n 5n\n.end",
        None,
    );
    assert!((t.rows[0][2] + 1.).abs() < 1e-7);
    let edge = &t.rows[1];
    assert!((edge[1] + 2.).abs() < 1e-12);
    assert!((edge[2] + 1. + 100. / 1100.).abs() < 1e-7, "{edge:?}");
    assert!((edge[3] - 1. / 1100.).abs() < 1e-10);
    assert!(t.rows[2][2] < edge[2]);
}

#[test]
fn adaptive_junction_steps_and_higher_order_dialog_methods_use_the_draft() {
    let deck = JUNCTION.replace("M=0.5", "M=0");
    let adaptive = run(&format!("{deck}.tran 0 12n 2n 1n UIC\n.end"), None);
    assert!(adaptive.rows.len() > 10);
    assert!(adaptive.rows[0][0] >= 2e-9);
    assert!((adaptive.rows.last().unwrap()[0] - 12e-9).abs() < 1e-20);
    let text = format!("{deck}.end");
    assert!(matches!(
        compile(&text).unwrap().transient(None),
        Ok(TransientRun::Settings)
    ));
    for method in [
        TransientIntegrationMethod::Trapezoidal,
        TransientIntegrationMethod::Gear,
    ] {
        let fields = TransientSettings {
            end_display: "12n".into(),
            draw_excitation: false,
            integration: Some(TransientIntegration { method, order: 2 }),
            ..Default::default()
        };
        let t = run(&text, Some(&fields));
        assert_eq!(t.rows.len(), 1001);
        assert_eq!(t.columns.len(), 4);
        for table in [&t, &adaptive] {
            let last = table.rows.last().unwrap();
            assert!(
                (5_f64.mul_add(1. - (-1.2_f64).exp(), last[2])).abs() < 0.007,
                "{method:?} {last:?}"
            );
        }
    }
}

#[test]
fn unavailable_and_conflicting_requests_do_not_publish_traces() {
    let fields = TransientSettings::default();
    let text = format!("{RC}.tran 1n 5n\n.end");
    assert!(compile(&text).unwrap().transient(Some(&fields)).is_err());
    for (deck, token) in [
        ("R1 a 0 1k\n.tran 1p 1s", ".tran"),
        ("D1 a 0 Dlocal\n.model Dlocal D(IBV=1m)\n.tran 1n 5n", "IBV"),
        ("C1 a 0 1u IC=2\nC2 a 0 1u IC=1\n.tran 1n 5n UIC", ".tran"),
    ] {
        let text = format!("Bad\n{deck}\n.end");
        let d = compile(&text).and_then(|p| p.transient(None)).unwrap_err();
        assert!(text[d.bytes.clone()].starts_with(token), "{d:?}");
    }
}

#[test]
fn forward_transit_time_and_parallel_capacitor_obey_kcl_at_each_backward_euler_step() {
    let t = run(
        "Forward\nVg a 0 PWL(0 0 1n 1 1u 1)\nR1 a b 1k\nC1 b 0 10p\nD1 b 0 local\n.model local D(IS=1p TT=10n)\n.tran 1n 50n 0 1n\n.end",
        None,
    );
    let mut previous = 0.;
    let vt = 1.380_622_6e-23 * 300.15 / 1.602_191_8e-19;
    for r in &t.rows {
        let v = r[2];
        let diode = v.mul_add(1e-12, 1e-12 * (v / vt).exp_m1());
        let charge = 1e-8_f64.mul_add(diode, 1e-11 * v);
        let residual = (r[1] - v) / 1000. - diode - (charge - previous) / 1e-9;
        assert!(residual.abs() < 1e-9, "{r:?} {residual}");
        previous = charge;
    }
}

#[test]
fn repeated_adaptive_increments_land_on_the_last_pair_of_samples() {
    let t = run(
        "Clock\nV1 a 0 1\nR1 a 0 1k\n.tran 0 12.8n 0 100p\n.end",
        None,
    );
    // No local error. Each of the 128 full trials publishes two half steps.
    assert_eq!(t.rows.len(), 257);
    for (i, row) in (0..=256).zip(&t.rows) {
        let want = f64::from(i) * 50e-12;
        assert!((row[0] - want).abs() < 1e-22);
    }
}
