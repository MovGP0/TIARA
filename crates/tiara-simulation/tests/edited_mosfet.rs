//! TIARA-klgf.37. Source fidelity, signed gain and charge for local MOS1 cards.
use tiara_simulation::editable_netlist::{AcTransfer, DcTransfer, compile};

#[test]
fn forward_binding_preserves_four_pins_and_continued_geometry() {
    let source = "µ test\r\nVD Out 0 2\r\nm1 OUT g s s foo w=10u L = 2u m=2\r\n+ ad=1p as=2p pd=3u ps=4u nrd=5 nrs=6 ic=1,\r\n+ -2,0\r\n.model FoO pMOS(level=1 VTO=-1 kp=40u\r\n+ gamma=.35 phi=.6 lambda=.03 ld=.2u\r\n+ CGSO=1n CGDO=2n CGBO=3n CBD=1p CBS=2p CJ=1m CJSW=1n\r\n+ PB=.8 FC=.5 MJ=.5 MJSW=.33 RS=1 RD=2 RSH=3 IS=10f JS=1n TOX=10n UO=600)\r\n.end";
    let p = compile(source).unwrap();
    let m = &p.elements[1];
    let pins: Vec<_> = m.nodes.iter().map(|n| &source[n.bytes.clone()]).collect();
    assert_eq!(pins, ["OUT", "g", "s", "s"]);
    assert_eq!(&source[m.model.as_ref().unwrap().bytes.clone()], "foo");
    let fields = p.netlist.lines[1].split_whitespace().collect::<Vec<_>>();
    assert_eq!(&fields[..6], ["m1", "Out", "g", "s", "s", "FoO"]);
    let width = fields[6]
        .strip_prefix("W=")
        .unwrap()
        .parse::<f64>()
        .unwrap();
    assert!((width - 1e-5).abs() < 1e-19);
    assert_eq!(&fields[7..9], ["L=2e-6", "M=2e0"]);
    assert!(p.netlist.lines[1].ends_with("IC=1e0,-2e0,0e0"));
    assert_eq!(p.models[0].family.text, "pMOS");
}

#[test]
fn malformed_decks_select_the_offending_physical_field() {
    for (device, model, field) in [
        ("M1 d g s foo", "NMOS", "M1"),
        ("M1 d g s b foo", "NJF", "foo"),
        ("J1 d g s foo", "PMOS", "foo"),
        ("M1 d g s b foo", "D", "foo"),
        ("M1 d g s b foo W=1u\n+ w=2u", "NMOS", "w"),
        ("M1 d g s b foo AD=-1p", "NMOS", "-1p"),
        ("M1 d g s b foo M=0", "NMOS", "0"),
        ("M1 d g s b foo W=0", "NMOS", "0"),
        ("M1 d g s b foo L=1u", "NMOS(LD=.5u)", "1u"),
        ("M1 d g s b foo XW=1u", "NMOS", "XW"),
        ("M1 d g s b foo IC=1,,2", "NMOS", ","),
        ("M1 d g s b foo IC=1,2,", "NMOS", ","),
        ("M1 d g s b foo IC=1,2,3,4", "NMOS", ","),
        ("M1 d g s b foo IC=1,2,\n+ bogus", "NMOS", "bogus"),
        ("M1 d g s b foo", "NMOS(LEVEL=4)", "4"),
        ("M1 d g s b foo", "NMOS(LAMBDA=-1m)", "-1m"),
        ("M1 d g s b foo", "NMOS(KP=3m\n+ kp=1m)", "kp"),
        ("M1 d g s b foo", "NMOS(PHI=0)", "0"),
        ("M1 d g s b foo", "NMOS(VTO=1\n+ TEMP=27)", "TEMP"),
    ] {
        let text = format!("µ source\n{device}\n.model Foo {model}\n.end");
        let err = compile(&text).unwrap_err();
        assert_eq!(&text[err.bytes], field, "{text} {}", err.message);
    }
}

#[test]
fn shared_model_checks_each_effective_length() {
    let source =
        "geometry\nM1 x g 0 0 n L=200u\nM2 y g 0 0 n\n+ L=110u\n.model n NMOS(LD=60u)\n.end";
    let e = compile(source).unwrap_err();
    assert_eq!(&source[e.bytes], "110u");
    assert!(e.message.contains("M2"));
}

fn close(got: f64, want: f64, tol: f64) {
    assert!((got - want).abs() <= tol, "{got:e} expected {want:e}");
}

#[test]
fn signed_drain_sweeps_use_multiplier_and_effective_length() {
    for (geometry, ld, multiplier) in [
        ("W=20u L=2u M=2", "", 2.),
        ("W=40u L=2u", "LEVEL=1", 1.),
        ("W=20u L=2.2u M=2", "LD=.1u", 2.),
    ] {
        let text = format!(
            "NMOS\nM1 D G 0 0 NM {geometry}\nVG g 0 DC 2 AC 1\nVD d 0 5\n.MODEL NM NMOS (VTO=1 KP=100u LAMBDA=0.02 {ld})\n.DC VG 1 3 1 VD 4 5 1\n.END"
        );
        let DcTransfer::Results(t) = compile(&text).unwrap().dc_transfer(None).unwrap() else {
            panic!()
        };
        assert_eq!(t.rows.len(), 3);
        for row in &t.rows {
            let square = (row[0] - 1.).powi(2);
            for (group, drain) in row[1..].as_chunks::<4>().0.iter().zip([4., 5.]) {
                let current = 0.001 * square * 0.02_f64.mul_add(drain, 1.);
                let leakage = drain.mul_add(1e-12, multiplier * 1e-14);
                close(group[2], 0., 1e-15);
                close(group[3], -current - leakage, 1e-14);
            }
        }
    }
}

#[test]
fn pmos_uses_signed_vto_and_retains_bulk_even_when_tied_to_source() {
    let text = "PMOS\nM1 d g s S PM W=10u L=1u\nVS S 0 3\nVG G 0 1\nVD D 0 0\n.model PM PMOS(LEVEL=1 VTO=-0.8 KP=40u)\n.dc VD 0 2.5 2.5\n.end";
    let DcTransfer::Results(t) = compile(text).unwrap().dc_transfer(None).unwrap() else {
        panic!()
    };
    let i = t.columns.iter().position(|v| v == "I(VD)").unwrap();
    let source = t.columns.iter().position(|v| v == "I(VS)").unwrap();
    assert_eq!(t.rows.len(), 2);
    for row in &t.rows {
        let v = 3. - row[0];
        let drop = v.min(1.2);
        let channel = 4e-4 * drop * (-0.5_f64).mul_add(drop, 1.2);
        close(row[i], v.mul_add(1e-12, channel + 1e-14), 1e-14);
        close(row[source], -row[i], 1e-14);
    }
}

fn amplifier(analysis: &str) -> String {
    format!(
        "MOSFET common source\nVdd Supply 0 DC 5\nRd Supply Out 1k\nCload Out 0 10p\nM1 out gate 0 0 Amp W=100u L=100u\nVg Gate 0 DC 2 AC 1\n.model Amp NMOS(LEVEL=1 VTO=1 KP=1m)\n{analysis}\n.end"
    )
}

#[test]
fn common_source_gain_follows_the_load_admittance() {
    use tiara_spice::Complex64 as C;
    let text = amplifier(".ac lin 3 1meg 3meg");
    let deck = compile(&text).unwrap();
    let dc = deck.dc_nodal_voltages().unwrap();
    let g = 1e-3 + 1e-12;
    close(
        dc.iter().find(|r| r.node == "Out").unwrap().volts,
        (5e-3 - 0.5e-3 - 1e-14) / g,
        1e-11,
    );
    let response = |hz: f64| C::from(-1e-3) / C::new(g, std::f64::consts::TAU * hz * 10e-12);
    let nodes = compile(&text).unwrap().ac_nodal_voltages(1e7).unwrap();
    let output = nodes.iter().find(|r| r.node == "Out").unwrap();
    close(output.magnitude, response(1e7).norm(), 1e-10);
    close(output.phase_degrees, response(1e7).arg().to_degrees(), 1e-9);
    let AcTransfer::Results {
        voltages,
        currents: Some(currents),
    } = compile(&text).unwrap().ac_transfer(None).unwrap()
    else {
        panic!()
    };
    for (table, label, scale) in [
        (&voltages.table, "V(Out)", 1.),
        (&currents.table, "I(Vdd)", 1e-3),
    ] {
        let i = table.columns.iter().position(|v| v == label).unwrap();
        assert!(table.rows.len() >= 3);
        for row in &table.rows {
            let value = response(row[0]) * scale;
            close(row[i], value.norm(), 1e-11);
            close(row[i + 1], value.arg().to_degrees(), 1e-8);
        }
    }
}

#[test]
fn body_effect_and_reverse_mode_use_the_conducting_end() {
    for (d, s) in [("out", "0"), ("0", "out")] {
        let text = format!(
            "Body\nVdd v 0 5\nR v out 1k\nM1 {d} g {s} body n\nVG g 0 2.2\nVB body 0 -0.8\n.model n NMOS(VTO=1 GAMMA=.5 PHI=.64 KP=1m)\n.op\n.end"
        );
        let rows = compile(&text).unwrap().dc_nodal_voltages().unwrap();
        // PHI - VBS = 1.44. The threshold rises by 0.5 * (1.2 - 0.8).
        let want = (5e-3 - 0.5e-3 - 0.8e-12 - 1e-14) / (1e-3 + 1e-12);
        close(
            rows.iter().find(|r| r.node == "out").unwrap().volts,
            want,
            1e-11,
        );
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
fn ramp_settles_to_the_square_law_operating_point() {
    let deck = amplifier(".tran 1n 51n 0 10p").replace("DC 2 AC 1", "DC 1 PWL(0 1 1n 2 51n 2)");
    let table = run(&deck);
    let col = table.columns.iter().position(|v| v == "V(Out)").unwrap();
    let g: f64 = 1e-3 + 1e-12;
    let tau = 10e-12 / g;
    let ratio = 1e-9 / tau;
    let ramp = 1. - 2. / ratio - 2. * (-ratio).exp_m1() / ratio.powi(2);
    let initial = (5e-3 - 1e-14) / g;
    close(table.rows[0][col], initial, 1e-10);
    for row in &table.rows[1..] {
        let fraction = (1. - ramp).mul_add(-((1e-9 - row[0]) / tau).exp(), 1.);
        close(row[col], (-0.5e-3 / g).mul_add(fraction, initial), 2.5e-4);
    }
    assert_eq!(table.rows.len(), 52);
}

#[test]
fn initial_condition_order_and_mirrored_charge() {
    for (family, sign) in [("NMOS", 1.), ("PMOS", -1.)] {
        // Only the gate to bulk branch stores charge. With VGS=2, VBS=0
        // and a different VDS=3, UIC must seed the gate at 2 V.
        let deck = format!(
            "Saved\nRg gate 0 1k\nM1 0 gate 0 0 n L=100u IC={},{}\n.model n {family}(CGBO=1e-8)\n.tran 1n 4n UIC\n.end",
            3. * sign,
            2. * sign
        );
        let t = run(&deck);
        assert_eq!(t.columns[1], "V(gate)");
        for (row, want) in t.rows.iter().zip([2., 1., 0.5, 0.25, 0.125]) {
            close(row[1], sign * want, 1e-11);
        }
        let dc = run(&deck.replace(" UIC", ""));
        close(dc.rows[0][1], 0., 1e-14);
    }
}

#[test]
fn gate_overlap_matches_an_rc_network_on_a_jump_and_variable_steps() {
    use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};
    use tiara_simulation::analysis_request::TransientSettings;
    let deck = "Jump\nV1 a 0 DC 0 PULSE(0 1 1n 0 0 50n 100n)\nRg a g 1k\nM1 0 g 0 0 amp W=10u M=2\n.model amp NMOS(CGSO=5e-8)\n";
    let fixed = run(&format!("{deck}.tran 1n 10n\n.end"));
    close(fixed.rows[1][1], 1., 1e-12);
    close(fixed.rows[1][2], 0., 1e-12);
    for pair in fixed.rows[1..].windows(2) {
        close(pair[1][2], 1_f64.midpoint(pair[0][2]), 1e-12);
    }
    let adaptive = run(&format!("{deck}.tran 0 10n 2n 1n\n.end"));
    for pair in adaptive.rows.windows(2) {
        let dv = pair[1][2] - pair[0][2];
        let dt = pair[1][0] - pair[0][0];
        close(dv * 1e-12 / dt, (1. - pair[1][2]) / 1e3, 1e-12);
    }
    for method in [
        TransientIntegrationMethod::Trapezoidal,
        TransientIntegrationMethod::Gear,
    ] {
        let fields = TransientSettings {
            end_display: "10n".into(),
            integration: Some(TransientIntegration { method, order: 2 }),
            ..Default::default()
        };
        let tiara_simulation::editable_netlist::TransientRun::Results(table) =
            compile(&format!("{deck}.end"))
                .unwrap()
                .transient(Some(&fields))
                .unwrap()
        else {
            panic!()
        };
        close(table.rows.last().unwrap()[2], 1. - (-9_f64).exp(), 2e-6);
    }
}

#[test]
fn mixed_models_preserve_internal_series_drops_and_device_order() {
    let deck = "Mixed\nVin a 0 DC 0 PULSE(0 0.1 1n 0 0 15n 30n)\nRg a g 1k\nVD d 0 3\nM1 d g 0 0 amp\nJ1 0 g 0 j\nD1 g 0 clip\n.model amp NMOS(VTO=1 RD=20 RS=10 CGSO=1n CGDO=2n TOX=10n)\n.model j NJF(CGS=1p)\n.model clip D(CJO=1p)\n.tran 1n 8n\n.end";
    let t = run(deck);
    assert_eq!(t.rows, run(deck).rows);
    assert!(t.columns.iter().all(|c| !c.contains('#')));
    let col = t.columns.iter().position(|v| v == "V(g)").unwrap();
    close(t.rows[0][col], t.rows[1][col], 1e-11);
    assert!(t.rows[2][col] > t.rows[1][col] && t.rows[2][col] < 0.1);
}

// TIARA-klgf.31.7.7.6.14. A one-volt overdrive puts the channel
// boundary at |VDS| = 1 V. No fixed gate overlap unless requested.
fn meyer_drain(family: &str, sign: f64, end: f64, rise: &str, report: &str) -> String {
    let start = 3. * sign;
    format!(
        "Meyer\nVG g 0 {}\nVD d 0 DC {start} PULSE({start} {} 1n {rise} 0 1u 2u)\nMedge d g 0 0 m W=100u L=100u\n.model m {family}(VTO={sign} KP=20u TOX=10n)\n.tran {report} 40n 0 1n\n.end",
        2. * sign,
        end * sign
    )
}

#[test]
fn ideal_drain_steps_check_gate_storage_on_both_sides_and_select_the_device() {
    for (family, sign) in [("NMOS", 1.), ("PMOS", -1.)] {
        for report in ["1n", "0"] {
            let free = meyer_drain(family, sign, 2., "0", report);
            let table = run(&free);
            let gate = table.columns.iter().position(|v| v == "I(VG)").unwrap();
            assert!(table.rows.iter().all(|row| row[gate].abs() < 1e-14));
            // Entering triode activates Cgd. Explicit overlap is active
            // even when both endpoint biases stay in saturation.
            for deck in [
                meyer_drain(family, sign, 0.5, "0", report),
                free.replace("TOX=", "CGDO=1n TOX="),
            ] {
                let Err(error) = compile(&deck).unwrap().transient(None) else {
                    panic!("accepted a charge jump in {deck}");
                };
                assert_eq!(&deck[error.bytes], "Medge");
                assert!(error.message.contains("finite rise"), "{}", error.message);
            }
        }
    }
}

#[test]
fn finite_drain_ramp_integrates_the_signed_meyer_gate_charge() {
    // At fixed VGS the gate current comes only from Cgd. This vanishes
    // above 1 V. Its integral from 0 to 1 V is 2 Cox / 3 times the
    // integral of 1 - (2 - v)^(-2), giving Cox / 3 coulombs.
    let oxide = 3.9 * 8.854_187_818_8e-12 * (100e-6 * 100e-6) / 10e-9;
    for (family, sign) in [("NMOS", 1.), ("PMOS", -1.)] {
        let table = run(&meyer_drain(family, sign, 0., "30n", "1n"));
        let gate = table.columns.iter().position(|v| v == "I(VG)").unwrap();
        let charge = table
            .rows
            .windows(2)
            .map(|w| w[1][gate] * (w[1][0] - w[0][0]))
            .sum::<f64>();
        close(charge, -sign * oxide / 3., 0.004 * oxide / 3.);
    }
}

#[test]
fn adaptive_meyer_ramp_compares_charge_over_the_whole_trial() {
    let oxide = 3.9 * 8.854_187_818_8e-12 * (100e-6 * 100e-6) / 10e-9;
    for (family, sign) in [("NMOS", 1.), ("PMOS", -1.)] {
        let text = meyer_drain(family, sign, 0., "30n", "0");
        let table = run(&text);
        let gate = table.columns.iter().position(|v| v == "I(VG)").unwrap();
        let charge = table
            .rows
            .windows(2)
            .map(|w| w[1][gate] * (w[1][0] - w[0][0]))
            .sum::<f64>();
        close(charge, -sign * oxide / 3., 1e-5 * oxide / 3.);
        // Reverse the gate source and split its rail into two sources.
        // The extra 1k load draws steady current only from the lower rail.
        let split = text.replace(
            &format!("VG g 0 {}", 2. * sign),
            &format!("VG mid g {}\nVB mid 0 {sign}\nRmid mid 0 1k", -sign),
        );
        let other = run(&split);
        let upper = other.columns.iter().position(|v| v == "I(VG)").unwrap();
        let lower = other.columns.iter().position(|v| v == "I(VB)").unwrap();
        let mut reversed = 0.;
        for w in other.rows.windows(2) {
            let row = &w[1];
            close(row[upper] + row[lower], -sign / 1e3, 1e-12);
            reversed = row[upper].mul_add(row[0] - w[0][0], reversed);
        }
        close(reversed, -charge, 1e-5 * oxide / 3.);
    }
}

// TIARA-klgf.31.7.7.6.16
#[test]
fn trapezoidal_gate_current_tracks_the_new_slope_after_a_drain_ramp() {
    use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};
    use tiara_simulation::analysis_request::TransientSettings;
    use tiara_simulation::editable_netlist::TransientRun;
    let settings = TransientSettings {
        end_display: "40n".into(),
        max_step: Some("1n".into()),
        integration: Some(TransientIntegration {
            method: TransientIntegrationMethod::Trapezoidal,
            order: 2,
        }),
        ..Default::default()
    };
    let oxide = 3.9 * 8.854_187_818_8e-12 * (100e-6 * 100e-6) / 10e-9;
    for (family, sign) in [("NMOS", 1.), ("PMOS", -1.)] {
        let deck = meyer_drain(family, sign, 0., "30n", "0").replace(".tran 0 40n 0 1n", "");
        for options in ["", ".options trtol=7"] {
            let text = deck.replace(".end", &format!("{options}\n.end"));
            let TransientRun::Results(table) =
                compile(&text).unwrap().transient(Some(&settings)).unwrap()
            else {
                panic!()
            };
            let gate = table.columns.iter().position(|v| v == "I(VG)").unwrap();
            let drain = table.columns.iter().position(|v| v == "V(d)").unwrap();
            for row in &table.rows {
                let v = sign * row[drain];
                if row[0] > 31.01e-9 || v >= 1. {
                    close(row[gate], 0., 1e-10);
                } else if v > 1e-6 {
                    let c = (2. / 3.) * oxide * (1. - (2. - v).powi(-2));
                    close(row[gate], -sign * c * 1e8, 1e-10);
                }
            }
        }
    }
}

// TIARA-klgf.31.7.7.6.17
#[test]
fn hidden_mosfet_source_steps_have_the_same_constraints_as_reported_steps() {
    for (family, sign) in [("NMOS", 1.), ("PMOS", -1.)] {
        for delay in ["1.25n", "1.5n", "1.75n"] {
            let deck = |end| {
                meyer_drain(family, sign, end, "0", "1n")
                    .replace("1n 0 0 1u", &format!("{delay} 0 0 1u"))
            };
            let incompatible = deck(0.);
            let Err(error) = compile(&incompatible).unwrap().transient(None) else {
                panic!("missed the charge step at {delay}");
            };
            assert_eq!(&incompatible[error.bytes], "Medge");
            let table = run(&deck(2.));
            let drain = table.columns.iter().position(|v| v == "V(d)").unwrap();
            close(table.rows[1][drain], 3. * sign, 1e-12);
            close(table.rows[2][drain], 2. * sign, 1e-12);
        }
    }
}
