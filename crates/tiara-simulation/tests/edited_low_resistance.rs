//! Check the edited deck against Ohm’s law across resistance scales.
use tiara_simulation::editable_netlist::{
    AcTransfer, DcTransfer, Diagnostic, Program, TransientRun, compile,
};

const SOURCE: &str = "V1 in 0 DC 5 AC 5 30";
const CASES: [(f64, bool); 4] = [(1., false), (1., true), (1e18, false), (1e18, true)];

// Swapped order puts R2 first and the source last, so node order changes.
fn deck(scale: f64, swapped: bool) -> (String, f64, f64) {
    let (r1, r2) = (3e-15 * scale, 2e-15 * scale);
    let (a, b) = (format!("R1 in out {r1:e}"), format!("R2 out 0 {r2:e}"));
    let body = if swapped {
        format!("{b}\n{a}\n{SOURCE}")
    } else {
        format!("{SOURCE}\n{a}\n{b}")
    };
    (format!("Divider\n{body}\n.dc V1 LIST 5 10\n.end"), r1, r2)
}

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() <= 1e-9 * expected.abs()
}

#[test]
fn bias_and_phasor_follow_the_divider_ratio_in_both_card_orders() {
    for (scale, swapped) in CASES {
        let (text, r1, r2) = deck(scale, swapped);
        let ratio = r2 / (r1 + r2);
        let dc = compile(&text)
            .and_then(Program::dc_nodal_voltages)
            .unwrap_or_else(|e| panic!("{text}: {e:?}"));
        assert_eq!(dc.len(), 2);
        for (node, volts) in [("in", 5.), ("out", 5. * ratio)] {
            let got = dc
                .iter()
                .find(|r| r.node == node)
                .unwrap_or_else(|| panic!("{node}"));
            assert!(close(got.volts, volts), "{text}: V({node})={}", got.volts);
        }
        // A resistive network keeps the source angle at every node.
        let ac = compile(&text)
            .and_then(|p| p.ac_nodal_voltages(100.))
            .unwrap_or_else(|e| panic!("{text}: {e:?}"));
        assert_eq!(ac.len(), 2);
        for (node, magnitude) in [("in", 5.), ("out", 5. * ratio)] {
            let got = ac
                .iter()
                .find(|r| r.node == node)
                .unwrap_or_else(|| panic!("{node}"));
            assert!(
                close(got.magnitude, magnitude),
                "{text}: |V({node})|={}",
                got.magnitude
            );
            assert!(
                (got.phase_degrees - 30.).abs() < 1e-9,
                "{text}: {}",
                got.phase_degrees
            );
        }
    }
}

#[test]
fn transfer_reports_divider_voltage_and_ohm_law_supply_current() {
    for (scale, swapped) in CASES {
        let (text, r1, r2) = deck(scale, swapped);
        let DcTransfer::Results(table) = compile(&text)
            .and_then(|p| p.dc_transfer(None))
            .unwrap_or_else(|e| panic!("{text}: {e:?}"))
        else {
            panic!("{text}: expected the authored sweep")
        };
        let col = |name: &str| {
            table
                .columns
                .iter()
                .position(|c| c == name)
                .unwrap_or_else(|| panic!("{text}: missing {name} in {:?}", table.columns))
        };
        let (vin, vout, supply) = (col("V(in)"), col("V(out)"), col("I(V1)"));
        assert_eq!(table.rows.len(), 2);
        for (row, v) in table.rows.iter().zip([5., 10.]) {
            assert_eq!(row.len(), table.columns.len());
            assert!(close(row[0], v));
            assert!(close(row[vin], v), "{text}: {row:?}");
            assert!(close(row[vout], v * r2 / (r1 + r2)), "{text}: {row:?}");
            // SPICE reports current into the positive terminal: the source delivers it.
            assert!(close(row[supply], -v / (r1 + r2)), "{text}: {row:?}");
        }
    }
}

#[test]
fn conflicting_parallel_sources_stay_singular_at_both_magnitudes() {
    for scale in [1., 1e18] {
        let r = 2e-15 * scale;
        let text = format!("Clash\n{SOURCE}\nV2 in 0 DC 3\nR1 in 0 {r:e}\n.dc V1 LIST 5 10\n.end");
        let program = || compile(&text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
        assert!(program().dc_nodal_voltages().is_err(), "{text}");
        assert!(program().ac_nodal_voltages(1e3).is_err(), "{text}");
        assert!(program().dc_transfer(None).is_err(), "{text}");
    }
}

#[test]
fn small_series_drop_keeps_the_ac_supply_current() -> Result<(), Diagnostic> {
    let text = "Lead\nV1 x 0 AC 1 30\nR1 x y 100f\nR2 y 0 10k\n.ac LIN 2 10 100\n.end";
    let AcTransfer::Results {
        currents: Some(current),
        ..
    } = compile(text)?.ac_transfer(None)?
    else {
        panic!("no supply current")
    };
    for row in current.table.rows {
        assert!(close(row[1], 1. / (1e4 + 1e-13)));
        assert!(close(row[2], -150.));
    }
    Ok(())
}

#[test]
fn resistor_sweep_crosses_the_threshold_in_both_directions() -> Result<(), Diagnostic> {
    for (list, values) in [
        ("3f 1n 1k", [3e-15, 1e-9, 1e3]),
        ("1k 1n 3f", [1e3, 1e-9, 3e-15]),
    ] {
        let text = format!("Lead\nV1 x 0 5\nR1 x y 1k\nR2 y 0 2f\n.dc R1 LIST {list}\n.end");
        let DcTransfer::Results(table) = compile(&text)?.dc_transfer(None)? else {
            panic!("missing sweep")
        };
        assert_eq!(table.rows.len(), values.len());
        let load = table.column("V(y)").unwrap();
        let supply = table.column("I(V1)").unwrap();
        for (i, ohms) in values.into_iter().enumerate() {
            let amps = 5. / (ohms + 2e-15);
            assert!(close(load[i], amps * 2e-15), "{i}: {}", load[i]);
            assert!(close(supply[i], -amps));
        }
    }
    Ok(())
}

#[test]
fn tiny_resistors_work_with_local_models_and_noise() -> Result<(), Diagnostic> {
    let text = "Model\nV1 a 0 1\nD7 a 0 Local\n.model Local D(Is=3n)\nRtiny a 0 1f\n.end";
    let bias = compile(text)?.dc_nodal_voltages()?;
    assert!(close(bias[0].volts, 1.));
    let text = "Noise\nI1 0 x DC 0 AC 1\nR1 x 0 1f\n.noise V(x) I1 LIN 1 1k 1k\n.end";
    let result = compile(text)?.noise()?;
    let row = &result.rows[0];
    assert!(close(
        row[1].unwrap(),
        (4.0_f64 * 1.380_649e-23 * 300.15 * 1e-15).sqrt()
    ));
    assert!(close(row[4].unwrap(), 1e-15));
    Ok(())
}

#[test]
fn stationary_transient_preserves_bias_and_supply_current() -> Result<(), Diagnostic> {
    let (text, r1, r2) = deck(1., false);
    let text = text.replace(".dc V1 LIST 5 10", ".tran 1u 4u");
    let TransientRun::Results(table) = compile(&text)?.transient(None)? else {
        panic!("no transient")
    };
    assert_eq!(table.rows.len(), 5);
    for v in table.column("V(out)").unwrap() {
        assert!(close(v, 5. * r2 / (r1 + r2)));
    }
    for i in table.column("I(V1)").unwrap() {
        assert!(close(i, -5. / (r1 + r2)));
    }
    Ok(())
}
