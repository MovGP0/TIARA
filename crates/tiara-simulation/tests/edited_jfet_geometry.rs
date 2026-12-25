//! TIARA-klgf.55. Distinguish drawn junction area from parallel devices.
use tiara_simulation::editable_netlist::{DcTransfer, Diagnostic, TransientRun, compile};

const BOTH: [(&str, f64); 2] = [("NJF", 1.), ("PJF", -1.)];
const CASES: [(&str, f64, f64); 4] = [
    ("W=10u L=5u NF=3", 6., 1.),
    ("W=10u L=5u M=3", 2., 3.),
    ("W=10u L=5u NF=3 M=2", 6., 2.),
    ("W=10u L=5u NF=3 AREA=4 M=2", 4., 2.),
];

fn near(got: f64, want: f64) {
    assert!((got / want - 1.).abs() < 1e-9, "{got:e} vs {want:e}");
}

#[test]
fn editor_emits_effective_area_and_preserves_multiplier_and_saved_bias() -> Result<(), Diagnostic> {
    for (fields, area) in [
        ("w=10u\n+ l=5u Nf=3", "6e0"),
        ("W=10u L=5u", "2e0"),
        ("4 W=10u L=5u NF=3", "4e0"),
        ("AREA=4 W=1e300 L=1e-300 NF=3", "4e0"),
        ("W=1e308 L=1e308 NF=1k", "1e3"),
    ] {
        let deck = format!(
            "Geometry\nJ1 d g 0 local {fields} M=2 TEMP=27 IC=2,-1\n.model local NJF\n.end"
        );
        let p = compile(&deck)?;
        assert_eq!(
            p.netlist.lines[0],
            format!("J1 d g 0 local AREA={area} M=2e0 TEMP=2.7e1 IC=2e0,-1e0")
        );
    }
    Ok(())
}

#[test]
fn invalid_geometry_selects_the_source_even_when_area_takes_precedence() {
    for (fields, token) in [
        ("W=1u", "1u"),
        ("L=3n", "3n"),
        ("NF=2", "2"),
        ("W=0 L=1u", "0"),
        ("W=1u L=-2n", "-2n"),
        ("W=NaN L=2u", "NaN"),
        ("AREA=2 W=-1 L=2", "-1"),
        ("W=1u L=1u NF=0", "0"),
        ("W=1u L=1u NF=1.5", "1.5"),
        ("W=1u L=1u NF=1001", "1001"),
        ("W=1u L=1u\n+ NF=3 nf=2", "nf"),
        ("W=1e300 L=1e-100", "1e300"),
        ("W=1e-300 L=1e100", "1e-300"),
    ] {
        let deck = format!("µ\nJ1 d g 0 amp {fields}\n.model amp NJF\n.end");
        let err = compile(&deck).unwrap_err();
        assert_eq!(&deck[err.bytes], token, "{fields}: {}", err.message);
    }
    let deck = "Limit\nJ1 d g 0 amp W=10u L=1u\n.model amp NJF(RS=2p)\n.end";
    let err = compile(deck).unwrap_err();
    assert_eq!(&deck[err.bytes], "10u");
}

#[test]
fn mirrored_stages_keep_channel_and_shot_noise_separate_from_flicker() -> Result<(), Diagnostic> {
    for (family, sign) in BOTH {
        for (fields, area, copies) in CASES {
            for exponent in [1., 1.5] {
                let deck = format!(
                    "Amplifier\nVdd rail 0 {}\nVg gate 0 {}\nRload rail out 1k\nJ1 out gate 0 amp {fields}\n.model amp {family}(BETA=100u VTO=-2 CGD=1p PB=1 IS=100p KF=1e-15 AF={exponent})\n.options GMIN=0\n.noise V(out) Vg DEC 1 1 100Meg\n.end",
                    5. * sign,
                    -sign
                );
                let scale = area * copies;
                // Saturation at 1 V overdrive. Both channel and reverse
                // gate-drain leakage flow through the load.
                let bias = scale.mul_add(-1e3 * (1e-4 + 1e-10), 5.);
                let dc = compile(&deck)?.dc_nodal_voltages()?;
                let Some(out) = dc.iter().find(|r| r.node == "out") else {
                    panic!("missing drain")
                };
                near(out.volts, sign * bias);
                let noise = compile(&deck)?.noise()?;
                assert_eq!(noise.columns[7], "J1 flicker [V/√Hz]");
                let cgd = 1e-12 * scale / (2. + bias).sqrt();
                let channel = 4. * 1.380_649e-23 * 300.15 * (2. / 3.) * 2e-4 * scale;
                let shot = 2. * 1.602_176_634e-19 * 1e-10 * scale;
                for row in noise.rows {
                    let Some(hz) = row[0] else {
                        panic!("missing frequency")
                    };
                    let y = 1e-3_f64.hypot(std::f64::consts::TAU * hz * cgd);
                    // Each independent copy contributes KF * Id^AF / f.
                    // Fingers contribute to Id before raising it to AF.
                    let flicker = copies * 1e-15 * (area * 1e-4).powf(exponent) / hz;
                    for (i, power) in [(6, channel), (7, flicker), (9, shot)] {
                        let Some(v) = row[i] else {
                            panic!("missing noise contribution")
                        };
                        near((v * y).powi(2), power);
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn saved_gate_charge_follows_total_junction_area() -> Result<(), Diagnostic> {
    for (family, sign) in BOTH {
        for (fields, area, copies) in CASES {
            let deck = format!(
                "Gate\nVd d 0 {}\nVg g 0 DC 0 PWL(0 0 1n {} 4n {})\nJ1 d g 0 amp {fields} IC={},0\n.model amp {family}(CGS=2p CGD=2p PB=1 IS=1e-20)\n.options GMIN=0\n.tran 1n 4n UIC\n.end",
                5. * sign,
                -sign,
                -sign,
                5. * sign
            );
            let TransientRun::Results(t) = compile(&deck)?.transient(None)? else {
                panic!("missing transient")
            };
            let Some(current) = t.column("I(Vg)") else {
                panic!("missing gate current")
            };
            // Integrate C(V)=C0/sqrt(1-V) for VGS from 0 to -1 and VGD
            // from -5 to -6. The ideal source current has opposite sign.
            let delta = 1. - 2_f64.sqrt() + 6_f64.sqrt() - 7_f64.sqrt();
            near(current[1] * 1e-9, -sign * 4e-12 * area * copies * delta);
        }
    }
    Ok(())
}

#[test]
fn both_lead_drops_and_reverse_gate_currents_follow_geometry() -> Result<(), Diagnostic> {
    for (family, sign) in BOTH {
        for (fields, area, copies) in CASES {
            // Choose external biases for VGS=-1 and VDS=3 internally.
            let scale = area * copies;
            let leak = 1e-9 * scale;
            let drain = 1e-4_f64.mul_add(scale, leak);
            let source = (-1e-4_f64).mul_add(scale, leak);
            let d = drain.mul_add(120. / scale, 3.);
            let s = source * 60. / scale;
            let deck = format!(
                "Leads\nVd d 0 {}\nVg g 0 {}\nVs s 0 {}\nJ1 d g s amp {fields} TEMP=27\n.model amp {family}(VTO=-2 BETA=100u RD=120 RS=60 IS=1n)\n.options GMIN=0\n.dc TEMP 0 50 50\n.end",
                sign * d,
                -sign,
                sign * s
            );
            let DcTransfer::Results(t) = compile(&deck)?.dc_transfer(None)? else {
                panic!("missing sweep")
            };
            for row in t.rows {
                near(row[4], -sign * drain);
                near(row[5], sign * 2. * leak);
                near(row[6], -sign * source);
            }
        }
    }
    Ok(())
}
