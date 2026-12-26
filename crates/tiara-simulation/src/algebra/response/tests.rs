use super::{Netlist, dc, step};

fn deck(lines: &[&str]) -> Netlist {
    Netlist {
        lines: lines.iter().map(|line| (*line).to_owned()).collect(),
        ..Netlist::default()
    }
}

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-10, "{actual} vs {expected}");
}

#[test]
fn ac_result_keeps_each_phasor_and_superposes_voltage_and_current() {
    let text = "Driven\nV1 in 0 DC 6 AC 3 90\nR1 in out 2k\nI1 0 out AC 2m -30\nC1 out 0 1u\nV2 bias 0 7\n.END";
    for substitute in [false, true] {
        let program = crate::editable_netlist::compile(text).unwrap();
        let result = program.symbolic_ac("out", None, substitute).unwrap();
        let drives = result.drives;
        close(drives[0].magnitude, 3.);
        close(drives[0].degrees, 90.);
        close(drives[1].magnitude, 0.002);
        close(drives[1].degrees, -30.);
        close(drives[2].magnitude, 0.);
        let formula = result.formula;
        assert_eq!(formula.written().contains("R1"), !substitute);
        assert_eq!(formula.written().contains("C1"), !substitute);
        // Check real and imaginary excitation components separately on the real s axis.
        for component in [f64::sin, f64::cos] {
            let voltage = 3. * component(90_f64.to_radians());
            let current = 0.002 * component((-30_f64).to_radians());
            let values = [
                ("V1".into(), voltage),
                ("I1".into(), current),
                ("R1".into(), 2000.),
                ("C1".into(), 1e-6),
                ("s".into(), 500.),
            ]
            .into();
            close(
                formula.at(&values),
                2000_f64.mul_add(current, voltage) / (2000_f64 * 1e-6).mul_add(500., 1.),
            );
        }
    }
}

#[test]
fn ac_transfer_selects_the_requested_unit_drive_regardless_of_card_order() {
    let text = "Filter\nV1 in 0 6\nR1 in out 2k\nI1 out 0 1m\nC1 out 0 1u\n.END";
    let transfer = |input| {
        crate::editable_netlist::compile(text)
            .unwrap()
            .symbolic_ac("out", input, true)
    };
    let values = [("s".into(), 500.)].into();
    close(transfer(Some("V1")).unwrap().formula.at(&values), 0.5);
    close(transfer(Some("i1")).unwrap().formula.at(&values), -1000.);
    assert!(transfer(Some("R1")).is_err());
    close(transfer(None).unwrap().drives[0].magnitude, 6.);
}

#[test]
fn ac_response_preserves_tiny_coefficients_and_explicitly_quiet_sources() {
    let text = "Tiny\nV1 in 0 5\nR1 in out 1\nC1 out 0 1e-18\n.AC LIN 2 10 20\n.END";
    let result = crate::editable_netlist::compile(text)
        .unwrap()
        .symbolic_ac("out", None, true)
        .unwrap();
    close(result.drives[0].magnitude, 0.);
    close(
        result
            .formula
            .at(&[("s".into(), 1e18), ("V1".into(), 2.)].into()),
        1.,
    );
}

#[test]
fn symbolic_example_divider_has_a_positive_denominator() {
    let network = deck(&["V1 1 0 10", "R1 1 2 1k", "R2 2 0 1k"]);
    assert_eq!(
        dc(&network, "2", false).unwrap().formula.written(),
        "(R2·V1) / (R1 + R2)"
    );
    assert_eq!(
        dc(&network, "2", true).unwrap().formula.above.written(),
        "0.5·V1"
    );
}

#[test]
fn driven_divider_keeps_both_sources_and_uses_dc_storage_laws() {
    let network = deck(&[
        "V1 in 0 6",
        "R1 in out 2k",
        "R2 out ret 1k",
        "L1 ret 0 10m",
        "C1 out 0 1u",
        "I1 0 out 3m",
    ]);
    let expected = (6.0 / 2000.0 + 0.003) / (1.0 / 2000.0 + 1.0 / 1000.0);
    for substitute in [false, true] {
        let result = dc(&network, "out", substitute).unwrap();
        close(result.volts, expected);
        let text = result.formula.written();
        assert_eq!(text.contains("R1"), !substitute);
        assert!(text.contains("V1") && text.contains("I1"));
        assert!(!text.contains("C1") && !text.contains("L1"));
        let values = [
            ("V1".into(), 12.0),
            ("I1".into(), 0.0),
            ("R1".into(), 2000.0),
            ("R2".into(), 1000.0),
        ]
        .into();
        close(result.formula.at(&values), 12.0 / 3.0);
    }
}

#[test]
fn current_only_circuits_obey_polarity_and_charge_a_capacitor() {
    let current = deck(&["I1 out 0 2m", "R1 out 0 3k"]);
    close(dc(&current, "out", true).unwrap().volts, -6.0);
    let charging = deck(&["I1 0 out 2m", "C1 out 0 1u"]);
    assert!(dc(&charging, "out", false).is_err());
    let terms = step(&charging, "out").unwrap();
    close(
        terms.iter().map(|term| term.at(0.001)).sum(),
        0.002 * 0.001 / 1e-6,
    );
}

#[test]
fn step_response_preserves_amplitude_and_sub_nanosecond_coefficients() {
    for (r, c) in [(1e3, 1e-6), (5.0, 1e-14)] {
        let network = deck(&[
            "V1 in 0 9",
            &format!("R1 in out {r}"),
            &format!("C1 out 0 {c}"),
        ]);
        let terms = step(&network, "out").unwrap();
        for t in [0.0, r * c, 3.0 * r * c] {
            close(
                terms.iter().map(|term| term.at(t)).sum(),
                9.0 * (1.0 - (-t / (r * c)).exp()),
            );
        }
    }
}

#[test]
fn series_rlc_covers_undamped_critical_and_real_roots() {
    for r in [0.0, 2.0, 2.5] {
        let network = deck(&[
            "V1 a 0 1",
            &format!("R1 a b {r}"),
            "L1 b out 1",
            "C1 out 0 1",
        ]);
        let terms = step(&network, "out").unwrap();
        for t in [0.0_f64, 0.25, 1.0, 2.0] {
            let expected = if r == 0.0 {
                1.0 - t.cos()
            } else if r < 2.5 {
                (1.0 + t).mul_add(-(-t).exp(), 1.0)
            } else {
                1.0 + 4.0_f64.mul_add(-(-0.5 * t).exp(), (-2.0 * t).exp()) / 3.0
            };
            close(terms.iter().map(|term| term.at(t)).sum(), expected);
        }
    }
}

#[test]
fn symbolic_refusals_do_not_replace_unsupported_parts_by_zero() {
    let diode = deck(&["V1 a 0 1", "D1 a 0 diode"]);
    assert!(
        dc(&diode, "a", false)
            .unwrap_err()
            .to_string()
            .contains("D1")
    );
    assert!(step(&diode, "a").unwrap_err().to_string().contains("D1"));
    assert!(
        step(
            &deck(&["V1 a 0 PULSE(0 1 0 1n 1n 1u 2u)", "R1 a 0 1k"]),
            "a"
        )
        .is_err()
    );
    assert!(step(&deck(&["V1 a 0 1", "R1 a b 1k", "C1 b 0 1u IC=1"]), "b").is_err());
    let third = deck(&[
        "V1 a 0 1",
        "R1 a b 1k",
        "C1 b 0 1u",
        "R2 b c 1k",
        "C2 c 0 1u",
        "R3 c d 1k",
        "C3 d 0 1u",
    ]);
    assert!(
        step(&third, "d")
            .unwrap_err()
            .to_string()
            .contains("second order")
    );
}
