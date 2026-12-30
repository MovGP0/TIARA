//! Distributed lines in editor decks. Expectations come from uniform line theory.
use tiara_simulation::editable_netlist::{AcTransfer, DcTransfer, compile};

#[path = "edited_lossy_line/switched.rs"]
mod switched;

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 2e-10, "{a} expected {b}");
}

#[test]
fn distortionless_line_preserves_differential_offset_and_adds_delay() {
    let source = "Matched cable\nO1 A 0 b ref copper\nVin in 0 DC 1 AC 1\nRs in a 50\nVref ref 0 3\nRl B ref 50\n.model Copper LTRA(r=5 l=250n\n+ g=2m c=100p len=1)\n.dc Vin 0 2 1\n.ac lin 2 50Meg 150Meg\n.end";
    let p = compile(source).unwrap();
    // R/L = G/C, Zc = sqrt(L/C) = 50 ohms. The matched load sees half
    // the drive, attenuated by exp(-R/Zc) and delayed by sqrt(LC) = 5 ns.
    let gain = 0.5 * (-0.1_f64).exp();
    let nodes = p.dc_nodal_voltages().unwrap();
    near(
        nodes.iter().find(|r| r.node == "b").unwrap().volts,
        3. + gain,
    );
    let DcTransfer::Results(t) = compile(source).unwrap().dc_transfer(None).unwrap() else {
        panic!()
    };
    let values = t.column("V(b)").unwrap();
    assert_eq!(values.len(), 3);
    for (v, want) in values
        .into_iter()
        .zip([3., 3. + gain, 2_f64.mul_add(gain, 3.)])
    {
        near(v, want);
    }
    for (f, phase) in [(50e6, -90.), (150e6, 90.)] {
        let ac = compile(source).unwrap().ac_nodal_voltages(f).unwrap();
        let out = ac.iter().find(|r| r.node == "b").unwrap();
        near(out.magnitude, gain);
        near(out.phase_degrees, phase);
    }
    let AcTransfer::Results { voltages, .. } = compile(source).unwrap().ac_transfer(None).unwrap()
    else {
        panic!()
    };
    let output = voltages.table.column("V(b)").unwrap();
    // TINA LIN counts intervals. Check the midpoint as well as both ends.
    assert_eq!(output.len(), 3);
    assert_eq!(
        voltages.table.column("frequency").unwrap(),
        [50e6, 100e6, 150e6]
    );
    for v in output {
        near(v, gain);
    }
}

#[test]
fn txl_length_override_is_local_and_survives_recompilation() {
    let source = "Shared cable\n.model Cable TXL(R=5 L=250n G=2m C=100p LENGTH=2)\nVin in 0 DC 1 AC 1\ny1 in 0 one 0 cable LEN = 1\nY2 in 0 two 0 CABLE\nR1 one 0 50\nR2 two 0 50\n.end";
    let p = compile(source).unwrap();
    let reduced = format!("Reduced\n{}\n.end", p.netlist.lines.join("\n"));
    for deck in [source, &reduced] {
        let nodes = compile(deck).unwrap().dc_nodal_voltages().unwrap();
        let ac = compile(deck).unwrap().ac_nodal_voltages(25e6).unwrap();
        for (node, len) in [("one", 1_f64), ("two", 2.)] {
            let gain = (-0.1 * len).exp();
            near(nodes.iter().find(|r| r.node == node).unwrap().volts, gain);
            let phasor = ac.iter().find(|r| r.node == node).unwrap();
            near(phasor.magnitude, gain);
            near(phasor.phase_degrees, -45. * len);
        }
    }
}

#[test]
fn mixed_lines_keep_both_ports_and_only_dissipative_lines_emit_noise() {
    let text = "Mixed\nV1 in 0 DC 10 AC 1\nR1 in a 50\nT1 a 0 mid 0 Z0=50 TD=1n\nO1 mid 0 b 0 cable\nR2 b 0 30\n.model cable LTRA(R=1 G=.01 L=1u C=1p LEN=10)\n.tran 1n 4n\n.noise V(b) V1 LIN 2 1 10\n.end";
    let p = compile(text).unwrap();
    let nodes = p.dc_nodal_voltages().unwrap();
    // At DC the ideal line is shorted. The second line has Zc=10 and gamma*l=1.
    let t = 1_f64.tanh();
    let zin = 10. * (3. + t) / 3_f64.mul_add(t, 1.);
    let input = 10. * zin / (50. + zin);
    let output = input / (1_f64.cosh() + 1_f64.sinh() / 3.);
    for (node, want) in [("a", input), ("mid", input), ("b", output)] {
        near(nodes.iter().find(|r| r.node == node).unwrap().volts, want);
    }
    for value in run_transient(text).column("V(b)").unwrap() {
        near(value, output);
    }
    let lossless = text.replace("R=1 G=.01 ", "");
    for (deck, emits) in [(text, true), (lossless.as_str(), false)] {
        let run = compile(deck).unwrap().noise().unwrap();
        assert!(!run.columns.iter().any(|name| name.starts_with("T1 ")));
        let col = run
            .columns
            .iter()
            .position(|name| name == "O1 thermal [V/√Hz]");
        assert_eq!(col.is_some(), emits);
        if let Some(i) = col {
            assert!(run.rows.iter().all(|row| row[i].is_some_and(|d| d > 0.)));
        }
    }
}

#[test]
fn invalid_line_parameters_point_to_the_offending_token() {
    for (card, model, field) in [
        ("O1 a 0 b 0 missing", "LTRA(R=1 LEN=1)", "missing"),
        ("O1 a 0 b 0 Cable", "TXL(R=1 LENGTH=1)", "Cable"),
        ("Y1 a 0 b 0 Cable", "LTRA(R=1 LEN=1)", "Cable"),
        ("O1 a 0 b 0 cable", "LTRA(R=1 LEN=0)", "0"),
        ("O1 a 0 b 0 cable", "LTRA(R=1\n+ G=-2m LEN=1)", "-2m"),
        ("O1 a 0 b 0 cable", "LTRA(R=0 LEN=1)", "cable"),
        ("O1 a 0 b 0 cable", "LTRA(R=2)", "LTRA"),
        ("Y1 a 0 b 0 cable LEN=-1", "TXL(R=1 LENGTH=1)", "-1"),
        ("Y1 a ref b 0 cable", "TXL(R=1 LENGTH=1)", "ref"),
        (
            "O1 a 0 b 0 cable\no1 x 0 y 0 cable",
            "LTRA(R=1 LEN=1)",
            "o1",
        ),
    ] {
        let text = format!("µ source\n{card}\n.model cable {model}\n.end");
        let e = compile(&text).unwrap_err();
        assert_eq!(&text[e.bytes], field, "{text} {}", e.message);
    }
}

#[test]
fn dc_model_axis_rebinds_only_instances_using_the_default_length() {
    for (family, key, extra) in [
        ("LTRA", "LEN", ""),
        (
            "TXL",
            "LENGTH",
            "Y2 a 0 fixed 0 cable LEN=4\nR2 fixed 0 50\n",
        ),
    ] {
        let name = if family == "TXL" { "Y1" } else { "O1" };
        let deck = format!(
            "Model sweep\nV1 a 0 1\n{name} a 0 b 0 cable\nR1 b 0 50\n{extra}.model cable {family}(R=10 {key}=3)\n.dc {family} cable({key}) 1 3 1\n.end"
        );
        let DcTransfer::Results(t) = compile(&deck).unwrap().dc_transfer(None).unwrap() else {
            panic!()
        };
        let output = t.column("V(b)").unwrap();
        assert_eq!(output.len(), 3);
        for (v, len) in output.into_iter().zip([1., 2., 3.]) {
            near(v, 50. / 10_f64.mul_add(len, 50.));
        }
        if family == "TXL" {
            for v in t.column("V(fixed)").unwrap() {
                near(v, 50. / 90.);
            }
        }
    }
}

fn run_transient(deck: &str) -> tiara_simulation::simulator::Table {
    let tiara_simulation::editable_netlist::TransientRun::Results(table) = compile(deck)
        .and_then(|p| p.transient(None))
        .unwrap_or_else(|e| panic!("{e:?}"))
    else {
        panic!()
    };
    table
}

#[test]
fn loaded_line_delivers_both_sides_of_a_pulse_and_an_attenuated_echo() {
    for line in [
        "O1 a 0 b 0 cab\n.model cab LTRA(R=5 L=250n G=2m C=100p LEN=1)",
        "Y1 a 0 b 0 cab LEN=1\n.model cab TXL(R=5 L=250n G=2m C=100p LENGTH=3)",
    ] {
        for load in ["Rload b 0 50", "* open"] {
            let text = format!(
                "Echo\nVin in 0 DC 0 PULSE(0 1 1n 0 0 3n 40n)\nRs in a 50\n{line}\n{load}\n.tran .5n 16n 0 .45n\n.end"
            );
            let wave = run_transient(&text);
            let input = wave.column("V(a)").unwrap();
            let output = wave.column("V(b)").unwrap();
            assert_eq!(output.len(), 33);
            let gain = (-0.1_f64).exp();
            let reflection = if load.starts_with('*') { 1. } else { 0. };
            for (i, (a, b)) in input.into_iter().zip(output).enumerate() {
                let pulse = |start: usize| {
                    if (start..start + 6).contains(&i) {
                        0.5
                    } else {
                        0.
                    }
                };
                near(a, (reflection * gain * gain).mul_add(pulse(22), pulse(2)));
                near(b, (1. + reflection) * gain * pulse(12));
            }
        }
    }
}

#[test]
fn mixed_lines_propagate_a_step_through_both_delays_with_dc_prehistory() {
    let source = "Cascade\nVin in 0 DC 1 PWL(0 1 1n 2 20n 2)\nRs in a 50\nT1 a 0 x 0 Z0=50 TD=1n\nO1 x 0 y 0 c1\nY1 y 0 b 0 c2\n.model c1 LTRA(R=5 L=250n G=2m C=100p LEN=.4)\n.model c2 TXL(R=5 L=250n G=2m C=100p LENGTH=.6)\nRload b 0 50\n.tran .5n 9n 0 .4n\n.end";
    let wave = run_transient(source);
    let output = wave.column("V(b)").unwrap();
    assert_eq!(output.len(), 19);
    for (v, k) in output.into_iter().zip(0..=18) {
        // 1 ns of ideal delay and 5 ns of distributed delay.
        near(
            v,
            (-0.1_f64).exp() * 0.25_f64.mul_add(f64::from((k - 12).clamp(0, 2)), 0.5),
        );
    }
}

#[test]
fn adaptive_distortionless_line_stops_at_hidden_arrivals() {
    let text = "Arrival\nVin in 0 PULSE(0 1 1n 0 0 20n 40n)\nRs in a 50\nO1 a 0 b 0 cab\n.model cab LTRA(R=5 L=250n G=2m C=100p LEN=.7222)\n.tran 0 10n\n.end";
    let wave = run_transient(text);
    let gain = (-0.07222_f64).exp();
    for (label, time, prior, expected) in [
        ("V(b)", 4.611e-9, 0., gain),
        ("V(a)", 8.222e-9, 0.5, 0.5 * gain.mul_add(gain, 1.)),
    ] {
        let v = wave.column(label).unwrap();
        let k = wave
            .rows
            .iter()
            .position(|row| (row[0] - time).abs() < 1e-21)
            .unwrap();
        assert!(k > 0);
        near(v[k - 1], prior);
        near(v[k], expected);
    }
}

#[test]
fn dispersive_front_preserves_separate_return_and_bias() {
    // At DC only the 10 ohm series resistance contributes. At the front,
    // a matched 50 ohm divider launches 0.5 V attenuated by exp(-R/2Z).
    let source = r"Dispersive cable
Vin in 0 DC 1 PULSE(1 2 1n 0 0 10n 20n)
Rs in a 50
O1 a 0 b ref copper
Vref ref 0 3
Rl b ref 50
.model copper LTRA(R=10 L=250n C=100p LEN=1)
.tran .5n 8n 0 .25n
.end";
    let initial = 3. + 50. / 110.;
    let front = 0.5 * (-0.1_f64).exp();
    for deck in [source.to_string(), source.replace(".5n 8n 0 .25n", "0 8n")] {
        let t = run_transient(&deck);
        let v = t.column("V(b)").unwrap();
        let k = t
            .rows
            .iter()
            .position(|row| (row[0] - 6e-9).abs() < 1e-22)
            .unwrap();
        for &value in &v[..k] {
            near(value, initial);
        }
        near(v[k], initial + front);
        near(t.column("I(Vin)").unwrap()[0], -1. / 110.);
        for current in t.column("I(Vref)").unwrap() {
            near(current, 0.);
        }
    }
}

#[test]
fn capacitive_load_holds_charge_at_the_dispersive_front() {
    let source = "Charge\nVin in 0 1\nRs in a 50\nY1 a 0 b 0 cab LEN=1\n.model cab TXL(G=4m L=250n C=100p LENGTH=2)\nC1 b 0 10p\n.tran .5n 6n 0 .05n UIC\n.end";
    let t = run_transient(source);
    let b = t.column("V(b)").unwrap();
    for &value in &b[..=10] {
        near(value, 0.);
    }
    assert!(b[11] > 0. && b[12] > b[11]);
    near(t.column("I(Vin)").unwrap()[0], -1. / 100.);
}

#[test]
fn diode_series_drop_at_the_dispersive_front_preserves_junction_charge() {
    // At 6 ns, the matched 1 V step reaches the far end. The junction
    // stays at zero bias. Only the 25 ohm series resistor can change
    // voltage, driven by exp(-0.1) V through the 50 ohm wave impedance.
    let expected = (-0.1_f64).exp() * 25. / (50. + 25.);
    for line in [
        "O1 a 0 b 0 cab\n.model cab LTRA(R=10 L=250n C=100p LEN=1)",
        "Y1 a 0 b 0 cab LEN=1\n.model cab TXL(R=10 L=250n C=100p LENGTH=1)",
    ] {
        for grid in [".5n 6.5n", "0 6.5n"] {
            let text = format!(
                "Junction\nVin in 0 PULSE(0 1 1n 0 0 10n 20n)\nRs in a 50\n{line}\nD1 b 0 pn\n.model pn D(IS=1p CJO=100p RS=25)\n.tran {grid} 0 .1n\n.end"
            );
            let t = run_transient(&text);
            let b = t.column("V(b)").unwrap();
            let k = t
                .rows
                .iter()
                .position(|row| (row[0] - 6e-9).abs() < 1e-22)
                .unwrap();
            for &value in &b[..k] {
                near(value, 0.);
            }
            near(b[k], expected);
            assert!(b[k + 1] > b[k]);
        }
    }
}

#[test]
fn report_just_after_a_launch_keeps_the_far_gate_at_bias_until_arrival() {
    // Decimal source delay and the grid product round differently.
    // The JFET cannot see the launch before the 5 ns flight time.
    for delay in [3, 6, 7] {
        let stop = delay + 5;
        for options in ["", ".options TRTOL=7\n"] {
            let deck = format!(
                "Launch\nVin in 0 DC -1 PULSE(-1 -0.5 {delay}n 0 0 10n 20n)\nRg in a 50\nO1 a 0 g 0 cab\n.model cab LTRA(R=50 L=250n C=100p LEN=1)\nVdd vdd 0 10\nRload vdd d 1k\nRbias s 0 100\nJ1 d g s amp\n.model amp NJF(RD=20 RS=5 CGS=100p CGD=50p)\n{options}.tran .5n {stop}n 0 .1n\n.end"
            );
            let wave = run_transient(&deck);
            let gate = wave.column("V(g)").unwrap();
            let (&front, before) = gate.split_last().unwrap();
            for &v in before {
                near(v, gate[0]);
            }
            let load = 1. / 1020. + 1. / 105.;
            near(
                front - gate[0],
                0.5 * (-0.5_f64).exp() / 50_f64.mul_add(load, 1.),
            );
        }
    }
}

#[test]
fn gate_charge_holds_behind_both_jfet_series_resistances_at_first_arrival() {
    // At 6 ns, the intrinsic nodes move together. The external pins see
    // different fractions of this step through their own series paths.
    let load = 1. / 1020. + 1. / 105.;
    let delta = 0.5 * (-0.5_f64).exp() / 50_f64.mul_add(load, 1.);
    for (model, sign) in [("NJF", 1.), ("PJF", -1.)] {
        for line in [
            "O1 a 0 g 0 cab\n.model cab LTRA(R=50 L=250n C=100p LEN=1)",
            "Y1 a 0 g 0 cab LEN=1\n.model cab TXL(R=50 L=250n C=100p LENGTH=1)",
        ] {
            for grid in [
                ".5n 7n 0 .1n",
                "0 7n 0 .1n",
                ".5n 7n 0 .1n\n.options TRTOL=7",
            ] {
                let text = format!(
                    "JFET gate driven through a lossy cable\nVin in 0 DC {0} PULSE({0} {1} 1n 0 0 10n 20n)\nRg in a 50\n{line}\nVdd vdd 0 {2}\nRload vdd d 1k\nRbias s 0 100\nJ1 d g s amp\n.model amp {model}(VTO=-2 BETA=100u RD=20 RS=5 CGS=100p CGD=50p)\n.tran {grid}\n.end",
                    -sign,
                    -0.5 * sign,
                    10. * sign
                );
                let t = run_transient(&text);
                let k = t
                    .rows
                    .iter()
                    .position(|row| (row[0] - 6e-9).abs() < 1e-22)
                    .unwrap();
                // After arrival the reverse-biased gate continues charging.
                let gate = t.column("V(g)").unwrap();
                assert!(sign * (gate.last().unwrap() - gate[k]) > 0.);
                for (column, factor) in
                    [("V(g)", 1.), ("V(d)", 1000. / 1020.), ("V(s)", 100. / 105.)]
                {
                    let v = t.column(column).unwrap();
                    for &before in &v[..k] {
                        near(before, v[0]);
                    }
                    near(v[k] - v[0], sign * delta * factor);
                }
            }
        }
    }
}

#[test]
fn switch_transition_launches_a_delayed_front() {
    let source = "Switch\nVin in 0 1\nVgate g 0 PWL(0 0 2n 2 10n 2)\nS1 in a g 0 key\n.model key SW(VT=1 VH=0 RON=50 ROFF=1Meg)\nO1 a 0 b 0 cab\n.model cab LTRA(R=10 L=250n C=100p LEN=1)\nRl b 0 50\n.tran .5n 7n 0 .125n\n.end";
    let t = run_transient(source);
    let b = t.column("V(b)").unwrap();
    near(b[11], 50. / 1_000_060.);
    assert!(b[13] > 0.4);
}

#[test]
fn ideal_and_dispersive_delays_add_on_both_reporting_grids() {
    // At DC gamma*l = sqrt(RG) = 0.1 and Zdc = sqrt(R/G) = 100.
    // The ideal line is a short. At high frequency both impedances are 50.
    let ch = 0.1_f64.cosh();
    let sh = 0.1_f64.sinh();
    let vb = 1. / 2.5_f64.mul_add(sh, 2. * ch);
    let ia = vb * (sh / 100. + ch / 50.);
    let front = 0.5 * (-0.125_f64).exp();
    for line in [
        "O1 x 0 b 0 cab\n.model cab LTRA(R=10 L=250n G=1m C=100p LEN=1)",
        "Y1 x 0 b 0 cab LEN=1\n.model cab TXL(R=10 L=250n G=1m C=100p LENGTH=3)",
    ] {
        for grid in [".5n 9n", "0 9n"] {
            let text = format!(
                "Cascade\nVin in 0 DC 1 PULSE(1 2 1n 0 0 10n 20n)\nRs in a 50\nT1 a 0 x 0 Z0=50 TD=1n\n{line}\nRl b 0 50\n.tran {grid}\n.end"
            );
            let t = run_transient(&text);
            let b = t.column("V(b)").unwrap();
            let k = t
                .rows
                .iter()
                .position(|row| (row[0] - 7e-9).abs() < 1e-22)
                .unwrap();
            for &value in &b[..k] {
                near(value, vb);
            }
            near(b[k], vb + front);
            near(t.column("I(Vin)").unwrap()[0], -ia);
        }
    }
}

#[test]
fn report_samples_the_rounded_front_without_advancing_the_source() {
    // Decimal arithmetic: 1 ps + 3 * sqrt(250 pH * 0.1 pF) = 16 ps.
    // In binary the sum can round just above the 16 ps report.
    let base = "Rounded\nVin in 0 PULSE(0 1 1p 0 0 120p 200p)\nRs in a 50\nO1 a 0 b 0 cab\n.model cab LTRA(R=10 L=250p C=.1p LEN=3)\nRl b 0 50\n.tran 1p 18p\n.end";
    let front = 0.5 * (-0.3_f64).exp();
    for options in ["", ".options TRTOL=7\n"] {
        let deck = base.replace(".tran", &format!("{options}.tran"));
        let wave = run_transient(&deck);
        let b = wave.column("V(b)").unwrap();
        near(b[15], 0.);
        near(b[16], front);
        assert!(b[17] > 0.);
        let shifted = run_transient(&deck.replace("1p 0 0", "1.000000001p 0 0"));
        near(shifted.column("V(b)").unwrap()[16], 0.);
        // A distinct following edge within the same rounding window
        // prevents treating this report as an isolated step.
        let pulse = run_transient(&deck.replace("120p", "8e-27"));
        near(pulse.column("V(b)").unwrap()[16], 0.);
    }
}

#[test]
fn report_just_after_arrival_respects_an_intervening_source_or_second_front() {
    // The 12th report is one representable time after the first front.
    // The marker jumps at the report itself. A pulse four source-time
    // ulps wide also has its second arrival at exactly this report.
    let base = "Adjacent\nVin in 0 PULSE(0 1 1n 0 0 10n 20n)\nRs in a 50\nO1 a 0 b 0 cab\n.model cab LTRA(R=50 L=250n C=100p LEN=1)\nRl b 0 50\n.tran .5n 6.5n 0 .1n\n.end";
    let front = 0.5 * (-0.5_f64).exp();
    for options in ["", ".options TRTOL=7\n"] {
        let deck = base.replace(".tran", &format!("{options}.tran"));
        let marked = deck.replace(
            ".tran",
            "Vm m 0 PULSE(0 1 6.000000000000001e-9 0 0 1n 20n)\n.tran",
        );
        let table = run_transient(&marked);
        near(table.column("V(m)").unwrap()[12], 1.);
        near(table.column("V(b)").unwrap()[12], front);
        let short = run_transient(&deck.replace("10n", "8.271806125530277e-25"));
        near(short.column("V(b)").unwrap()[12], 0.);
    }
}
