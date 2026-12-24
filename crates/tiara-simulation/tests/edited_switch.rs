//! Source diagnostics and independent circuit checks for S and W.
use tiara_simulation::editable_netlist::compile;

#[test]
fn forward_models_and_branch_names_keep_card_and_source_spelling() {
    let source = "µ deck\r\nS1 A b gate ref amp on\r\nw1 a B vSeNsE drv\r\n+ off\r\nVsense x 0 0\r\n.model Amp SW(VT=2.5 VH=.5 RON=1 ROFF=1meg)\r\n.model DRV CSW(it=1m IH=.2m)\r\n.end";
    let p = compile(source).unwrap();
    assert_eq!(p.netlist.lines[0], "S1 A b gate ref Amp ON");
    assert_eq!(p.netlist.lines[1], "w1 A b Vsense DRV OFF");
    assert_eq!(p.elements[0].nodes.len(), 4);
    let w = &p.elements[1];
    assert_eq!(w.nodes.len(), 2);
    assert_eq!(&source[w.arguments[0].clone()], "vSeNsE");
    assert_eq!(&source[w.model.as_ref().unwrap().bytes.clone()], "drv");
}

#[test]
fn malformed_switches_keep_physical_diagnostic_spans() {
    for (device, model, field) in [
        ("S1 a 0 x y", "SW", "S1"),
        ("W1 a 0 Vx", "CSW", "W1"),
        ("S1 a 0 x 0 invalid", "SW", "invalid"),
        ("W1 a 0 R1 m", "CSW", "R1"),
        ("W1 a 0 missing m", "CSW", "missing"),
        ("W1 a 0 vx m", "SW", "m"),
        ("S1 a 0 b 0 m", "CSW", "m"),
        ("S1 a 0 x 0 m enabled", "SW", "enabled"),
        ("W1 a 0 vx m on\n+ off", "CSW", "off"),
        ("S1 a 0 x 0 m", "SW(IT=1m)", "IT"),
        ("W1 a 0 vx m", "CSW(VH=1)", "VH"),
        ("S1 a 0 x 0 m", "SW(VH=-1)", "-1"),
        ("S1 a 0 x 0 m", "SW(RON=0)", "0"),
        ("W1 a 0 vx m", "CSW(ROFF=-1)", "-1"),
        ("W1 a 0 vx m", "CSW(IT=1m\n+ it=2m)", "it"),
    ] {
        let text = format!("µ source\n{device}\nR1 a 0 1k\nVx x 0 0\n.model m {model}\n.end");
        let err = compile(&text).unwrap_err();
        assert_eq!(&text[err.bytes], field, "{text} {}", err.message);
    }
}

fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual:e} expected {expected:e}"
    );
}

fn divider(supply: f64, on: bool) -> f64 {
    let switch = if on { 1. } else { 1e6 };
    supply * switch / (999. + switch)
}

#[test]
fn nested_sweeps_restart_memory_and_preserve_signed_sensors() {
    use tiara_simulation::editable_netlist::DcTransfer;
    for (card, control, sweep) in [
        (
            "S1 Out 0 c ref M\n.model m SW(VT=2.5 VH=.5 RON=1 ROFF=1meg)",
            "Vctrl c ref 0\nVref ref 0 1",
            "Vctrl",
        ),
        (
            "W1 Out 0 vs M\n.model m CSW(IT=2.5 IH=.5 RON=1 ROFF=1meg)",
            "Ictrl 0 c 0\nVs c 0 0",
            "Ictrl",
        ),
    ] {
        for (range, states) in [
            ("2.5 4 .5", [false, false, true, true]),
            ("4 1 -1", [true, true, true, false]),
        ] {
            let text = format!(
                "switch\nVdd in 0 10\nRload in Out 999\n{card}\n{control}\n.dc {sweep} {range} Vdd LIST 10 5\n.end"
            );
            let DcTransfer::Results(t) = compile(&text).unwrap().dc_transfer(None).unwrap() else {
                panic!()
            };
            assert_eq!(t.rows.len(), states.len());
            for (row, on) in t.rows.iter().zip(states) {
                for v in [10., 5.] {
                    let label = format!("V(Out) [Vdd={v}]");
                    let col = t.columns.iter().position(|name| name == &label).unwrap();
                    close(row[col], divider(v, on), 1e-10);
                }
            }
        }
    }
}

#[test]
fn current_switch_ac_uses_bias_and_ignores_sensor_phasor() {
    use tiara_simulation::editable_netlist::AcTransfer;
    let text = "Sense\nVdd in 0 DC 10 AC 1\nRload in Out 999\nW1 Out 0 VS m\nIin 0 x DC -2m AC 10\nVs x 0 0\n.model m CSW(IT=1m IH=.2m RON=1 ROFF=1meg)\n.ac lin 2 1k 10k\n.end";
    for (deck, on) in [(text.to_owned(), false), (text.replace("-2m", "2m"), true)] {
        let nodes = compile(&deck).unwrap().dc_nodal_voltages().unwrap();
        close(
            nodes.iter().find(|r| r.node == "Out").unwrap().volts,
            divider(10., on),
            1e-10,
        );
        let AcTransfer::Results {
            voltages,
            currents: Some(currents),
        } = compile(&deck).unwrap().ac_transfer(None).unwrap()
        else {
            panic!()
        };
        for (table, label, want) in [
            (&voltages.table, "V(Out)", divider(1., on)),
            (&currents.table, "I(Vs)", 10.),
        ] {
            let col = table.columns.iter().position(|n| n == label).unwrap();
            for row in &table.rows {
                close(row[col], want, 1e-10);
            }
        }
    }
}

fn run(deck: &str) -> tiara_simulation::simulator::Table {
    let tiara_simulation::editable_netlist::TransientRun::Results(t) = compile(deck)
        .and_then(|p| p.transient(None))
        .unwrap_or_else(|e| panic!("{e:?}"))
    else {
        panic!()
    };
    t
}

#[test]
fn current_sensor_keeps_its_branch_after_companion_expansion_and_pulse_edges() {
    let deck = "Jump\nVdd in 0 10\nRload in Out 999\nC1 unused 0 1n\nR1 unused 0 1k\nW1 Out 0 VS m\nIin 0 x DC 0 PULSE(0 2m 1u 0 0 2u 6u)\nVs x 0 0\nD1 unused 0 dx\n.model dx D\n.model m CSW(IT=1m IH=.2m RON=1 ROFF=1meg)\n.tran 1u 5u\n.end";
    let t = run(deck);
    let col = t.columns.iter().position(|n| n == "V(Out)").unwrap();
    let sense = t.columns.iter().position(|n| n == "I(Vs)").unwrap();
    assert_eq!(t.rows.len(), 6);
    for (row, on) in t.rows.iter().zip([false, true, true, false, false, false]) {
        close(row[col], divider(10., on), 1e-10);
        close(row[sense], if on { 2e-3 } else { 0. }, 1e-12);
    }
}

#[test]
fn ramp_crossing_does_not_charge_through_the_new_topology_early() {
    // 1 V/us ramp turns on at 1.5 us, halfway through the second
    // output interval. The charging RC time constant is 1 us.
    let deck = "Ramp\nVin in 0 1\nVgate gate 0 PWL(0 0 3u 3)\nS1 in Out gate 0 amp\nC1 Out 0 1n\n.model amp SW(VT=1.5 RON=1k ROFF=1T)\n.tran 1u 3u UIC\n.end";
    let t = run(deck);
    let col = t.columns.iter().position(|n| n == "V(Out)").unwrap();
    close(t.rows[1][col], 0., 2e-8);
    close(t.rows[2][col], 1. / 3., 2e-6);
    let fine = run(&deck.replace("3u UIC", "3u 1u 1n UIC"));
    close(fine.rows.last().unwrap()[col], 1. - (-1.5_f64).exp(), 2e-4);
}

#[test]
fn feedback_diagnostic_selects_the_cycling_switch() {
    let text = "Chatter\nV1 rail 0 1\nR1 rail out 1k\nSbad out 0 out 0 s\n.model s SW(VT=.5 RON=1 ROFF=1meg)\n.end";
    let e = compile(text).unwrap().dc_nodal_voltages().unwrap_err();
    assert_eq!(&text[e.bytes], "Sbad");
}

#[test]
fn adaptive_rc_control_switches_near_log_two_time_constants() {
    let text = "RC control\nVin in 0 1\nRc in gate 1k\nCgate gate 0 1n\nVdd rail 0 10\nRload rail Out 999\nS1 Out 0 gate 0 m\n.model m SW(VT=.5 RON=1 ROFF=1meg)\n.tran 0 2u 0 10n UIC\n.end";
    let t = run(text);
    let col = t.columns.iter().position(|v| v == "V(Out)").unwrap();
    let control = t.columns.iter().position(|v| v == "V(gate)").unwrap();
    let first = t.rows.iter().position(|r| r[col] < 1.).unwrap();
    let crossing = 1e-6 * std::f64::consts::LN_2;
    close(t.rows[first][0], crossing, 1e-8);
    assert!(t.rows[first - 1][control] <= 0.5);
    assert!(t.rows[first][control] > 0.5);
    for (index, row) in t.rows.iter().enumerate() {
        close(row[col], divider(10., index >= first), 1e-9);
    }
}

#[test]
fn hidden_waveform_breakpoints_commit_both_edges_before_the_next_sample() {
    let text = "Latch\nVdd rail 0 10\nRload rail Out 999\nS1 Out 0 gate 0 amp\nVgate gate 0 PWL(0 0 1u 4 2u 2.5 3u 2.5 4u 1 5u 2.5 6u 2.5)\n.model amp SW(VT=2.5 VH=.5 RON=1 ROFF=1meg)\n.tran 3u 9u\n.end";
    let t = run(text);
    let col = t.columns.iter().position(|v| v == "V(Out)").unwrap();
    assert_eq!(t.rows.len(), 4);
    for (row, on) in t.rows.iter().zip([false, true, false, false]) {
        close(row[col], divider(10., on), 1e-9);
    }
}
