//! Distributed lines in editor decks. Expectations come from uniform line theory.
use tiara_simulation::editable_netlist::{AcTransfer, DcTransfer, compile};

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
fn mixed_lines_keep_both_ports_and_locate_unsupported_analyses() {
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
    for e in [
        compile(text).unwrap().transient(None).unwrap_err(),
        compile(text).unwrap().noise().unwrap_err(),
    ] {
        assert_eq!(&text[e.bytes], "O1", "{}", e.message);
    }
    let lossless = text.replace("R=1 G=.01 ", "");
    compile(&lossless).unwrap().noise().unwrap();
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
