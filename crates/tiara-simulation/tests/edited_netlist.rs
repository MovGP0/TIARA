use tiara_simulation::{dc_solver, editable_netlist::compile};

#[test]
fn authored_coupling_and_analysis_locations_survive_case_binding_and_continuations() {
    let text = concat!(
        "Coupled coils Ω 😀\r\n",
        "kPair lDRIVE, ; first winding\r\n+ lSense .25\r",
        "Isrc 0 Primary AC 1\n",
        "Ldrive PRIMARY 0 1m\n",
        "LSENSE Secondary 0 4m\n",
        "Rload SECONDARY 0 2k\n",
        ".aC LIN 2\r\n+ 10 100\n.end",
    );
    let p = compile(text).unwrap();
    let [card] = p.coupling_cards.as_slice() else {
        panic!("one authored coupling")
    };
    assert_eq!(card.reference.text, "kPair");
    assert_eq!(&text[card.reference.bytes.clone()], "kPair");
    assert_eq!(
        &text[card.bytes.clone()],
        "kPair lDRIVE, ; first winding\r\n+ lSense .25"
    );
    assert_eq!(&text[card.coefficient.clone()], ".25");
    assert_eq!(card.windings.len(), 2);
    for (name, written) in card.windings.iter().zip(["lDRIVE", "lSense"]) {
        assert_eq!(name.text, written);
        assert_eq!(&text[name.bytes.clone()], written);
    }
    assert_eq!(p.netlist.lines[1], "Ldrive Primary 0 1e-3");
    assert_eq!(p.netlist.lines[3], "Rload Secondary 0 2e3");
    assert_eq!(p.netlist.lines[4], "kPair Ldrive LSENSE 2.5e-1");
    let ac = &p.analyses.locations[0];
    assert_eq!(ac.keyword, ".aC");
    assert_eq!(&text[ac.bytes.clone()], ".aC LIN 2\r\n+ 10 100");
    assert_eq!(
        ac.arguments
            .iter()
            .map(|r| &text[r.clone()])
            .collect::<Vec<_>>(),
        ["LIN", "2", "10", "100"]
    );
    for bad in ["Lunknown", "lDRIVE"] {
        let changed = text.replace("lSense .25", &format!("{bad} .25"));
        let problem = compile(&changed).unwrap_err();
        let start = changed.rfind(bad).unwrap();
        assert_eq!(problem.bytes, start..start + bad.len());
    }
}

#[test]
fn noise_binding_points_to_the_physical_terminal_or_drive_in_a_continued_selector() {
    let source = "Noise Ω 😀\nV1 Vghost 0 1\nR1 Vghost 0 1k\n";
    for (probe, expected) in [
        ("V(Vghost,\r\n+ missing) V1", "missing"),
        ("V (\r+ missing , 0 ) V1", "missing"),
        ("V ( Vghost , 0 )\n+ Vghost LIN 3 10 20", "Vghost"),
        ("V(Vghost,0)Vghost LIN 3 10 20", "Vghost"),
    ] {
        let text = format!("{source}.noise {probe}\n.end");
        let problem = compile(&text).unwrap_err();
        let start = text.rfind(expected).unwrap();
        assert_eq!(problem.bytes, start..start + expected.len(), "{probe}");
    }
}

#[test]
fn forward_model_binding_retains_spelling_and_uses_explicit_parameters_in_both_dc_paths() {
    let text = "Rectifier\nV1 in 0 1\nR1 IN OUT 1k\nd1 Out 0 local\n.model Local d(Is = 2p, N=1.2\n+ rs=4 Cjo=0.1pF)\n.end";
    let p = compile(text).unwrap();
    let model = &p.models[0];
    assert_eq!(&text[model.name.bytes.clone()], "Local");
    assert_eq!(model.family.text, "d");
    assert_eq!(model.parameters.len(), 4);
    let is = &model.parameters[0];
    assert_eq!(&text[is.name.bytes.clone()], "Is");
    assert!((is.value - 2e-12).abs() < 1e-25);
    assert_eq!(&text[model.parameters[3].bytes.clone()], "0.1pF");
    let diode = &p.elements[2];
    assert_eq!(diode.reference.text, "d1");
    assert_eq!(&text[diode.nodes[0].bytes.clone()], "Out");
    assert_eq!(diode.model.as_ref().unwrap().text, "local");
    assert_eq!(p.netlist.lines[2], "d1 OUT 0 Local");
    assert!(p.netlist.lines[3].starts_with(".MODEL Local D("));
    let bias = dc_solver::operating_point(&p.netlist).unwrap();
    let mut unbound = p.netlist.clone();
    unbound.lines[3] = ".MODEL Other D(IS=2p)".into();
    assert!(dc_solver::operating_point(&unbound).is_err());
    let rows = p.dc_nodal_voltages().unwrap();
    let v = rows.iter().find(|r| r.node == "OUT").unwrap().volts;
    let current = (1. - v) / 1000.;
    let junction = (-4.0_f64).mul_add(current, v);
    let expected = junction.mul_add(1e-12, 2e-12 * (junction / (1.2 * VT)).exp_m1());
    assert!((current - expected).abs() < 1e-12);
    assert!((bias.column("V(OUT)").unwrap()[0] - v).abs() < 1e-12);
    assert!((bias.column("I(V1)").unwrap()[0] + expected).abs() < 1e-12);
}

#[test]
fn model_syntax_and_unknown_models_are_located_at_the_source() {
    for (model, token) in [
        ("", "Local"),
        (".model Local NMF", "NMF"),
        (".model Local D\n.model LOCAL D", "LOCAL"),
        (".model Local D(IS=2p is=5p)", "is"),
        (".model Local D(unknown=4)", "unknown"),
        (".model Local D(Is=3e+)", "3e+"),
        (".model Local D(Is=0)", "0"),
        (".model Local D(N=1", "("),
        (".model Local D(Rs=-2)", "-2"),
        (".model Local D(N=1,)", ","),
        (".model Local D(N=)", ")"),
        (".model Local D N", "N"),
        (".model Local D() garbage", "garbage"),
        (".include ../missing.model", ".include"),
    ] {
        let text = format!("T\nD1 a 0 Local\n{model}\n.end");
        let err = compile(&text).unwrap_err();
        assert_eq!(&text[err.bytes], token, "{model}");
    }
    for model in ["D", "D N=1 IS=2p", "d (N=1,Is=2p)"] {
        compile(&format!("T\n.model Local {model}\nD1 a 0 Local\n.end")).unwrap();
    }
}

#[test]
fn source_and_control_cards_resolve_against_all_devices_including_later_ones() {
    let text = "T\n.noise V(out,0) VIN\n.dc vin 0 10 1 Iload LIST 1m 2m\n.AC DEC 3 10 10k\nvIn In 0 DC 3 AC 1 90\nILoad Out 0 1m\nG1 Out 0 in 0 -2m\nR1 OUT 0 1k2\nC1 Out 0 1nF\nl1 in b 3mH\n.end";
    let p = compile(text).unwrap();
    assert!(p.netlist.asking.is_none());
    assert_eq!(p.analyses.locations.len(), 3);
    assert_eq!(p.elements[2].nodes.len(), 4);
    assert_eq!(p.netlist.lines[2], "G1 Out 0 In 0 -2e-3");
    assert_eq!(p.netlist.lines[3], "R1 Out 0 1.2e4");
    assert_eq!(p.netlist.lines[4], "C1 Out 0 1e-9");
    assert_eq!(p.netlist.lines[5], "l1 In b 3e-3");
}

#[test]
fn malformed_or_unbound_devices_and_analyses_never_produce_a_program() {
    for (card, token) in [
        ("vref A 0 4", "vref"),
        ("R0 A", "R0"),
        ("R1 bad! 0 10", "bad!"),
        ("R1 a 0 1k2k", "1k2k"),
        ("C1 x 0 -1p", "-1p"),
        ("L1 x 0 0", "0"),
        ("R1 x 0 1 2", "2"),
        ("Q1 a b 0 NPN", "NPN"),
        ("X1 a b HIDDEN", "X1"),
        ("V2 a 0 5 -2", "-2"),
        ("I1 a 0 DC 1 2", "2"),
        ("V2 a 0 DC", "DC"),
        ("V2 a 0 PWL(0 1 1e3k2 0)", "1e3k2"),
        ("V2 a 0 PULSE(0 1", "PULSE"),
        (".dc Missing 0 2 1", "Missing"),
        (".dc Vref 0 2 1 VREF 0 2 1", ".dc"),
        (".dc PARAM p 0 1 1", ".dc"),
        (".noise V(B) Vref", "V(B)"),
        (".noise V(A) I2", "I2"),
        (".lib other", ".lib"),
    ] {
        let text = format!("T\nVref A 0 1\n{card}\n.end");
        let err = compile(&text).unwrap_err();
        assert_eq!(&text[err.bytes], token, "{card}");
    }
    assert!(compile("Empty\n.op\n.end").is_err());
}

#[test]
fn waveforms_must_also_pass_the_solver_reader() {
    for input in [
        "PULSE(0 1 0 2n 2n 5n 10n)",
        "SIN(1,2,1k)",
        "PWL (0 1\n+ 1u 2)",
    ] {
        let text = format!("T\nV1 In 0 {input}\nR1 In 0 1k\n.tran 1n 1u\n.end");
        let p = compile(&text).unwrap();
        dc_solver::operating_point(&p.netlist).unwrap();
    }
    for bad in ["SIN(0 1 -2)", "PULSE(0 1 0 1n 1n 10n 1n)", "PWL(0 1 1u)"] {
        assert!(compile(&format!("T\nV1 In 0 {bad}\n.end")).is_err());
    }
}

#[test]
fn unicode_continuation_points_to_the_edited_divider_and_solver_obeys_kcl() {
    let text =
        "Divider \u{1f600}\r\n* \u{3a9} note\nV1 1 0 DC 10\rR1 1 2 1k\nR2 2 0\r\n+ 3k\n.OP\n.END\n";
    let p = compile(text).unwrap();
    assert_eq!(p.elements[2].arguments[0], 57..59);
    assert_eq!(&text[p.elements[2].arguments[0].clone()], "3k");
    assert_eq!(
        p.netlist.asking,
        Some(tiara_circuit::spice_netlist::Analysis::OperatingPoint)
    );
    let table = dc_solver::operating_point(&p.netlist).unwrap();
    let current: f64 = 10. / (1000. + 3000.);
    let voltage = table.column("V(2)").unwrap()[0];
    assert!(current.mul_add(-3000., voltage).abs() < 1e-12);
    assert!((table.column("I(V1)").unwrap()[0] + current).abs() < 1e-12);
    let invalid = text.replace("3k", "3e");
    let err = compile(&invalid).unwrap_err();
    assert_eq!(err.bytes, 57..59);
    assert_eq!(invalid[..err.bytes.start].encode_utf16().count(), 54);
    assert_eq!(invalid[..err.bytes.end].encode_utf16().count(), 56);
}

#[test]
fn edited_nodal_dc_preserves_labels_and_uses_the_bias_even_with_other_analyses() {
    let text = "Bridge\nVbias Top 0 DC 12 AC 2\nVneg return 0 -3\nR1 TOP mid 1k\nR2 MID return 2k\nR3 Top 007 1k\nR4 007 return 1k\nR5 007 MID 4k\n.ac DEC 2 10 1k\n.dc Vbias 0 1 .1\n.end";
    let rows = compile(text).unwrap().dc_nodal_voltages().unwrap();
    assert_eq!(rows.len(), 4);
    let at = |name: &str| rows.iter().find(|r| r.node == name).unwrap().volts;
    let (a, b) = (at("mid"), at("007"));
    assert!((at("Top") - 12.).abs() < 1e-12 && (at("return") + 3.).abs() < 1e-12);
    assert!(((a - 12.) / 1000. + (a + 3.) / 2000. + (a - b) / 4000.).abs() < 1e-12);
    assert!(((b - 12.) / 1000. + (b + 3.) / 1000. + (b - a) / 4000.).abs() < 1e-12);
}

#[test]
fn no_partial_dc_voltages_for_invalid_circuits_or_missing_model_support() {
    for cards in [
        "R1 x y 1k",
        "V9 a 0 1\nV3 a 0 2",
        "Ionly a 0 1m",
        "V1 node 0 1\nR1 x y 1k",
    ] {
        let text = format!("T\n{cards}\n.end");
        let err = compile(&text).unwrap().dc_nodal_voltages().unwrap_err();
        assert!(!err.message.is_empty());
    }
    let text = "T\nV1 a 0 1\nD7 a 0 Local\n.model Local D(Is=3n IBV=1m)\n.end";
    let error = compile(text).unwrap().dc_nodal_voltages().unwrap_err();
    assert_eq!(&text[error.bytes], "IBV");
    assert!(error.message.contains("IBV"));
    let text = "T\nV1 a 0 -3m\n.model unused D(Is=3n)\n.end";
    let rows = compile(text).unwrap().dc_nodal_voltages().unwrap();
    assert_eq!(rows[0].node, "a");
    assert!((rows[0].volts + 0.003).abs() < 1e-14);
}

#[test]
fn sparse_dc_and_ac_preserve_divider_voltages_above_the_dense_limit() {
    use std::fmt::Write as _;
    // Two nodes and one voltage-source branch per divider.
    let count = tiara_spice::MAX_DENSE_UNKNOWNS / 3 + 1;
    let mut text = String::from("Large\n");
    for i in 0..count {
        writeln!(
            text,
            "V{i} a{i} 0 DC 6 AC 3\nRa{i} a{i} b{i} 1k\nRb{i} b{i} 0 2k"
        )
        .unwrap();
    }
    text.push_str(".END\n");
    let dc = compile(&text).unwrap().dc_nodal_voltages().unwrap();
    let ac = compile(&text).unwrap().ac_nodal_voltages(1000.).unwrap();
    assert_eq!(dc.len(), 2 * count);
    assert_eq!(ac.len(), 2 * count);
    for node in dc {
        let expected = if node.node.starts_with('a') { 6. } else { 4. };
        assert!((node.volts - expected).abs() < 1e-10);
    }
    for node in ac {
        let expected = if node.node.starts_with('a') { 3. } else { 2. };
        assert!((node.magnitude - expected).abs() < 1e-10);
    }
}

#[test]
fn sparse_limit_locates_the_first_excess_voltage_branch() {
    use std::fmt::Write as _;
    let last = tiara_spice::MAX_SPARSE_UNKNOWNS / 2;
    let mut text = String::from("Large\n");
    for i in 0..=last {
        writeln!(text, "V{i} n{i} 0 5").unwrap();
    }
    text.push_str(".END\n");
    let error = compile(&text).unwrap().dc_nodal_voltages().unwrap_err();
    assert_eq!(&text[error.bytes], format!("V{last}"));
    assert_eq!(
        error.message,
        tiara_spice::Error::TooLarge(2 * (last + 1)).to_string()
    );
}

const VT: f64 = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;

#[test]
fn each_diode_uses_its_own_model_including_shared_and_forward_references() {
    let text = "Bias\nI1 0 FastA 1m\nD1 fasta 0 fast\nI2 0 b 1m\nD2 b 0 SLOW\n.model slow D(Is=1p N=2 RS=10)\nI3 0 c 2m\nD3 c 0 FAST\n.model Fast D(IS=2n N=1 RS=4 TT=2n CJO=30p VJ=.8 M=.4)\n.end";
    let rows = compile(text).unwrap().dc_nodal_voltages().unwrap();
    assert_eq!(rows.len(), 3);
    for (node, i, is, n, rs) in [
        ("FastA", 1e-3_f64, 2e-9, 1., 4.),
        ("b", 1e-3, 1e-12, 2., 10.),
        ("c", 2e-3, 2e-9, 1., 4.),
    ] {
        let v = rows.iter().find(|r| r.node == node).unwrap().volts;
        // Invert the diode law after removing the parallel minimum conductance.
        let conduction = i.mul_add(-rs, v).mul_add(-1e-12, i);
        let expected = (n * VT).mul_add((conduction / is).ln_1p(), i * rs);
        assert!((v - expected).abs() < 1e-10, "{node}: {v} vs {expected}");
    }
}

#[test]
fn reverse_bias_and_controlled_source_use_the_named_breakdown_voltage() {
    let text = "Clamp\nV1 drive 0 1\nG1 clamp 0 DRIVE 0 1m\nD1 clamp 0 Z\n.model Z D(BV=5.1 IBV=1m IS=1p RS=5)\n.end";
    let rows = compile(text).unwrap().dc_nodal_voltages().unwrap();
    let v = rows.iter().find(|r| r.node == "clamp").unwrap().volts;
    assert!(1e-3_f64.mul_add(5., v + 5.1).abs() < 1e-7, "{v}");
}

#[test]
fn ac_nodal_uses_the_chosen_frequency_and_the_original_node_spelling() {
    let text = "RC\nV1 In 0 DC 3 AC 2 90\nR1 IN Out 1k\nC1 OUT 0 159.15494309189535n\n.ac dec 2 10 100\n.end";
    let rows = compile(text).unwrap().ac_nodal_voltages(1000.).unwrap();
    assert_eq!(rows.len(), 2);
    let at = |name: &str| rows.iter().find(|r| r.node == name).unwrap();
    assert!((at("In").magnitude - 2.).abs() < 1e-12);
    assert!((at("In").phase_degrees - 90.).abs() < 1e-10);
    // At the corner frequency 2j/(1+j) = 1+j.
    assert!((at("Out").magnitude - 2_f64.sqrt()).abs() < 1e-12);
    assert!((at("Out").phase_degrees - 45.).abs() < 1e-10);
}

#[test]
fn ac_nodal_superposes_both_source_kinds_and_keeps_ac_only_networks() {
    for (drive, magnitude, angle) in [
        ("0 b AC 1m", 1., 0.),
        ("b 0 AC 1m", 0., 0.),
        ("0 b AC 1m 90", 0.5_f64.sqrt(), 45.),
    ] {
        let text = format!("Drives\nI1 {drive}\nV1 a 0 AC 1\nR1 a b 1k\nR2 b 0 1k\n.end");
        let rows = compile(&text).unwrap().ac_nodal_voltages(1234.).unwrap();
        let b = rows.iter().find(|r| r.node == "b").unwrap();
        assert!((b.magnitude - magnitude).abs() < 1e-12);
        assert!((b.phase_degrees - angle).abs() < 1e-10);
    }
    let text = "Divider\nV1 a 0 2\nC1 a b 1n\nC2 b 0 3n\n.end";
    let rows = compile(text).unwrap().ac_nodal_voltages(1e6).unwrap();
    assert!((rows.iter().find(|r| r.node == "b").unwrap().magnitude - 0.5).abs() < 1e-12);
}

#[test]
fn edited_diode_ac_uses_bias_series_resistance_and_charge() {
    for current in [1e-3_f64, 2e-3] {
        let text = format!(
            "Bias\nI1 0 k DC {current} AC 1m\nD1 K 0 dm\n.model DM D(IS=1e-14 N=1 RS=10 CJO=1p M=0.5 VJ=1)\n.end"
        );
        let rows = compile(&text).unwrap().ac_nodal_voltages(1e6).unwrap();
        let vj = VT * (current / 1e-14).ln_1p();
        let g = (vj.mul_add(-1e-12, current) + 1e-14) / VT + 1e-12;
        let c = 1e-12 * 2_f64.sqrt() * (0.5 + vj);
        let b = std::f64::consts::TAU * 1e6 * c;
        let denom = g.mul_add(g, b * b);
        let real = 10. + g / denom;
        let imag = -b / denom;
        assert!(real.hypot(imag).mul_add(-1e-3, rows[0].magnitude).abs() < 1e-11);
        assert!((rows[0].phase_degrees - imag.atan2(real).to_degrees()).abs() < 1e-9);
    }
}

#[test]
fn ac_errors_reject_the_whole_draft() {
    for hz in [0., -1., f64::NAN, f64::INFINITY] {
        assert!(
            compile("T\nV1 a 0 AC 1\n.end")
                .unwrap()
                .ac_nodal_voltages(hz)
                .is_err()
        );
    }
    for cards in [
        "V1 a 0 AC 2\nR1 x y 1k",
        "D1 a 0 Local\n.model Local D(IBV=1m)",
        "V1 a 0 1\nV2 a 0 2",
    ] {
        let text = format!("T\n{cards}\n.end");
        assert!(compile(&text).unwrap().ac_nodal_voltages(1e3).is_err());
    }
}

#[test]
fn storage_assignment_keeps_signed_values_and_original_diagnostic_ranges() {
    let p = compile("Storage\nC1 a 0 1u Ic=-2.5\nL1 b 0 1m\n+ IC = 3m\n.end").unwrap();
    assert!(p.netlist.lines[0].ends_with(" IC=-2.5e0"));
    assert!(p.netlist.lines[1].ends_with(" IC=3e-3"));
    for (device, token) in [
        ("R1 a 0 5 IC=0", "IC=0"),
        ("C1 a 0 1u ic=3e+", "3e+"),
        ("L1 a 0 1m IC=3m IC=2m", "IC"),
        ("C1 a 0 1u IC=", "IC="),
        ("C1 a 0 1u R=5", "R"),
    ] {
        let text = format!("Storage\n{device}\n.end");
        let d = compile(&text).unwrap_err();
        assert_eq!(&text[d.bytes], token);
    }
}
