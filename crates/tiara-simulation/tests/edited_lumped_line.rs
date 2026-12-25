//! Zero-delay distributed lines in editor transients, checked against circuit laws.
use tiara_simulation::{
    editable_netlist::{TransientRun, compile},
    simulator::Table,
};

fn run(deck: &str) -> Table {
    let TransientRun::Results(t) = compile(deck)
        .and_then(|p| p.transient(None))
        .unwrap_or_else(|e| panic!("{e:?}"))
    else {
        panic!("expected a transient")
    };
    t
}
fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() < tol, "{a} expected {b}");
}
fn col(t: &Table, name: &str) -> Vec<f64> {
    t.column(name)
        .unwrap_or_else(|| panic!("{name} in {:?}", t.columns))
}
// R=1 G=.01 over 10 m: Zc=10, gamma*l=1, loaded by 30 ohms.
fn static_gains() -> (f64, f64) {
    let t = 1_f64.tanh();
    let zin = 10. * (3. + t) / 3_f64.mul_add(t, 1.);
    let input = zin / (50. + zin);
    (zin, input / (1_f64.cosh() + 1_f64.sinh() / 3.))
}

#[test]
fn static_rg_follows_a_delayed_pulse_instantly_with_a_separate_return() {
    let (zin, output) = static_gains();
    let input = zin / (50. + zin);
    for (line, reference, load) in [
        (
            "O1 a 0 b ref cab\n.model cab LTRA(R=1 G=.01 LEN=10)",
            3.,
            "Vref ref 0 3\nRl b ref 30",
        ),
        (
            "Y1 a 0 b 0 cab LEN=10\n.model cab TXL(R=1 G=.01 LENGTH=2)",
            0.,
            "Rl b 0 30",
        ),
    ] {
        let t = run(&format!(
            "Static\nVin in 0 DC 0 PULSE(0 1 1n 0 0 3n 40n)\nRs in a 50\n{line}\n{load}\n.tran .5n 8n 0 .45n\n.end"
        ));
        let (a, b) = (col(&t, "V(a)"), col(&t, "V(b)"));
        assert_eq!(a.len(), 17);
        for i in 0..17 {
            // No delay and no storage: every sample is the resistive divider.
            let pulse = if (2..8).contains(&i) { 1. } else { 0. };
            near(a[i], input * pulse, 2e-10);
            near(b[i], output.mul_add(pulse, reference), 2e-10);
        }
    }
}

#[test]
fn ideal_wave_line_reflects_from_a_static_rg_load_after_its_round_trip() {
    let (zin, output) = static_gains();
    let input = zin / (50. + zin);
    let gamma = (zin - 50.) / (zin + 50.);
    let t = run(
        "Mixed\nVin in 0 PULSE(0 1 1n 0 0 1u 2u)\nRs in a 50\nO1 mid 0 b 0 cab\nT1 a 0 mid 0 Z0=50 TD=1n\nRl b 0 30\n.model cab LTRA(R=1 G=.01 LEN=10)\n.tran .5n 6n 0 .45n\n.end",
    );
    let (a, mid, b) = (col(&t, "V(a)"), col(&t, "V(mid)"), col(&t, "V(b)"));
    assert_eq!(a.len(), 13);
    // Matched source: the reflection returns at 3 ns and is absorbed.
    near(1_f64.midpoint(gamma), input, 1e-12);
    for i in 0..13 {
        let want_a = match i {
            0..2 => 0.,
            2..6 => 0.5,
            _ => 1_f64.midpoint(gamma),
        };
        let arrived = if i >= 4 { 1_f64.midpoint(gamma) } else { 0. };
        near(a[i], want_a, 2e-10);
        near(mid[i], arrived, 2e-10);
        near(b[i], arrived * output / input, 2e-10);
    }
}

#[test]
fn series_rl_line_carries_bias_flux_into_a_step_response() {
    for line in [
        "O1 a 0 b 0 cab\n.model cab LTRA(R=10 L=1u LEN=1)",
        "Y1 a 0 b 0 cab LEN=.5\n.model cab TXL(R=20 L=2u LENGTH=3)",
    ] {
        let t = run(&format!(
            "Series\nVin a 0 DC 1 PULSE(1 2 1n 0 0 1u 2u)\n{line}\nRl b 0 40\n.tran .05n 60n 0 .05n\n.end"
        ));
        let (b, i) = (col(&t, "V(b)"), col(&t, "I(Vin)"));
        for (k, row) in t.rows.iter().enumerate() {
            // tau = 1u / 50 = 20 ns; the bias current 1/50 A sets the start.
            let elapsed = (row[0] - 1e-9).max(0.);
            near(b[k], 0.8f64.mul_add(-(-elapsed / 20e-9).exp(), 1.6), 1e-3);
            if row[0] < 1e-9 {
                near(b[k], 0.8, 2e-10);
            }
            near(i[k], -b[k] / 40., 1e-12);
        }
    }
}

#[test]
fn shunt_gc_line_joins_its_ports_and_discharges_from_bias_charge() {
    for line in [
        "O1 a 0 b 0 cab\n.model cab LTRA(G=.01 C=100p LEN=1)",
        "Y1 a 0 b 0 cab LEN=2\n.model cab TXL(G=5m C=50p LENGTH=1)",
    ] {
        let t = run(&format!(
            "Shunt\nVin in 0 DC 1 PULSE(1 0 1n 0 0 1u 2u)\nRs in a 50\n{line}\nRl b 0 50\n.tran .01n 10n 0 .01n\n.end"
        ));
        let (vin, a, b, i) = (
            col(&t, "V(in)"),
            col(&t, "V(a)"),
            col(&t, "V(b)"),
            col(&t, "I(Vin)"),
        );
        for (k, row) in t.rows.iter().enumerate() {
            // 50 || 50 || 100 = 20 ohms with 100 pF: tau = 2 ns from 0.4 V.
            let elapsed = (row[0] - 1e-9).max(0.);
            near(a[k], 0.4 * (-elapsed / 2e-9).exp(), 1e-3);
            near(a[k], b[k], 2e-10);
            near(i[k], (a[k] - vin[k]) / 50., 1e-12);
        }
        near(a[0], 0.4, 2e-10);
    }
}

// The two independent paths have equal gain and pole. L/R = 50u/50
// and C/G = 125n/0.125. Only the series path uses a 3 V return.
const PAIR: &str = r"Two paths with a 1 us time constant
Vin in 0 1
Vref ref 0 3
Oseries in 0 vrl ref series
Rload vrl ref 40
Rfeed in tap 10
Yshunt tap 0 vgc 0 shunt LEN=2
Rout vgc 0 50
.model series LTRA(R=5 L=25u LEN=2)
.model shunt TXL(G=2.5m C=62.5n LENGTH=1)
.tran 10n 4u 0 1n UIC
.end";

#[test]
fn adaptive_and_gear_histories_preserve_both_time_constants() {
    use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};
    use tiara_simulation::analysis_request::{StartingPoint, TransientSettings};
    let deck = PAIR.replace(".tran 10n 4u 0 1n UIC", "");
    let mut traces = vec![run(&PAIR.replace("10n 4u 0 1n", "0 4u 0 2u"))];
    for method in [
        TransientIntegrationMethod::Trapezoidal,
        TransientIntegrationMethod::Gear,
    ] {
        let settings = TransientSettings {
            end_display: "4u".into(),
            starting_point: StartingPoint::ZeroInitialValues,
            integration: Some(TransientIntegration { method, order: 2 }),
            ..Default::default()
        };
        let TransientRun::Results(t) = compile(&deck).unwrap().transient(Some(&settings)).unwrap()
        else {
            panic!()
        };
        traces.push(t);
    }
    for t in traces {
        assert!(t.rows.len() > 10);
        let rl = col(&t, "V(vrl)");
        let gc = col(&t, "V(vgc)");
        let reference = col(&t, "I(Vref)");
        for (i, row) in t.rows.iter().enumerate() {
            let expected = -0.8 * (-row[0] / 1e-6).exp_m1();
            near(gc[i], expected, 9e-4);
            near(rl[i] - 3., gc[i], 1e-9);
            near(reference[i], 0., 1e-11);
        }
    }
}

#[test]
fn shunt_voltage_jump_rejects_a_conflicting_drive_at_the_far_port() {
    let deck = "Conflict\nVin b 0 PULSE(0 1 1n 0 0 4n 8n)\nO1 a 0 b 0 cab\n.model cab LTRA(C=1n LEN=1)\n.tran 1n 3n\n.end";
    let error = compile(deck).unwrap().transient(None).unwrap_err();
    assert!(error.message.contains("O1"), "{error:?}");
}

#[test]
fn a_ramp_ending_at_a_corner_leaves_no_alternating_current_or_voltage() {
    use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};
    use tiara_simulation::analysis_request::TransientSettings;
    for (parts, observable, slope) in [
        (
            "V1 a 0 PWL(0 0 1u 1 4u 1)\nO1 a 0 b 0 cab\n.model cab LTRA(C=1n LEN=1)",
            "I(V1)",
            -1e-3,
        ),
        (
            "I1 0 a PWL(0 0 1u 1 4u 1)\nO1 a 0 b 0 cab\nV1 b 0 0\n.model cab LTRA(L=1u LEN=1)",
            "V(a)",
            1.,
        ),
    ] {
        for method in [
            TransientIntegrationMethod::Trapezoidal,
            TransientIntegrationMethod::Gear,
        ] {
            let settings = TransientSettings {
                end_display: "4u".into(),
                integration: Some(TransientIntegration { method, order: 2 }),
                ..Default::default()
            };
            let text = format!("Ramp\n{parts}\n.end");
            let TransientRun::Results(trace) =
                compile(&text).unwrap().transient(Some(&settings)).unwrap()
            else {
                panic!()
            };
            let samples = col(&trace, observable);
            assert_eq!(samples.len(), 1001);
            // The reported corner is the left limit. dV/dt or dI/dt
            // vanishes throughout the following constant segment.
            for (i, &value) in samples.iter().enumerate().skip(1) {
                near(value, if i <= 250 { slope } else { 0. }, 1e-10);
            }
        }
    }
}
