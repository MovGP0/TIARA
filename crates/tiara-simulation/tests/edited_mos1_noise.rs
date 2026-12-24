//! Compare the complete editor sweep to an independent nodal solution.
use tiara_simulation::editable_netlist::{Diagnostic, compile};
const K4: f64 = 4. * 1.380_649e-23 * 300.15;

fn near(value: Option<f64>, expected: f64) {
    // Drop the tiny body saturation currents and numerical conductance
    // in the hand calculation. Each changes the result by less than 10 ppb.
    let Some(actual) = value else {
        panic!("missing spectrum value")
    };
    assert!(
        (actual / expected - 1.).abs() < 1e-8,
        "{actual:e} vs {expected:e}"
    );
}

#[test]
fn source_degenerated_mosfet_noise_tracks_the_load_pole() -> Result<(), Diagnostic> {
    for (family, sign) in [("NMOS", ""), ("PMOS", "-")] {
        let text = format!(
            "Source-degenerated MOS1 amplifier\nVdd rail 0 {sign}5\nVg g 0 {sign}1.91 AC 1\nRload rail out 2k\nCload out 0 10n\nM1 out g 0 0 amp W=20u L=1u\n.model amp {family}(LEVEL=1 KP=100u VTO={sign}0.7 PHI=0.64 GAMMA=0.4 RS=170 RD=200)\n.op\n.noise V(out) Vg DEC 20 1 1Meg\n.end"
        );
        let p = compile(&text)?.noise()?;
        assert_eq!(
            &p.columns[5..],
            [
                "Rload thermal [V/√Hz]",
                "M1 channel [V/√Hz]",
                "M1 body-source [V/√Hz]",
                "M1 body-drain [V/√Hz]",
                "M1 drain resistance [V/√Hz]",
                "M1 source resistance [V/√Hz]"
            ]
        );
        assert_eq!(p.rows.len(), 121);
        // 1 mA through 170 ohms sets VSB=0.17, threshold=0.74, U=1.
        // The channel is saturated. Both gate and bulk control the
        // signal returned through the source resistance.
        let gm = 0.002_f64;
        let g = gm * (1. + 0.4 / 1.8);
        let feedback = g.mul_add(170., 1.);
        for row in p.rows {
            let omega = std::f64::consts::TAU * row[0].unwrap();
            let z = 1. / 0.0005_f64.hypot(omega * 1e-8);
            let gain = gm * z / feedback;
            let load = z * (K4 / 2000.).sqrt();
            let channel = z * (K4 * gm * 2. / 3.).sqrt() / feedback;
            let source = z * g * (K4 * 170.).sqrt() / feedback;
            let output = load.hypot(channel).hypot(source);
            near(row[1], output);
            near(row[2], output / gain);
            near(row[4], gain);
            near(row[5], load);
            near(row[6], channel);
            assert!(row[7].unwrap() > 0. && row[8].unwrap() > 0.);
            // With lambda=0 the intrinsic drain voltage does not control
            // channel current. Only numerical shunts couple RD to OUT.
            assert!(row[9].unwrap() < 1e-8 * output);
            near(row[10], source);
        }
    }
    Ok(())
}

#[test]
fn unsupported_mos_flicker_is_located_instead_of_dropped() {
    let deck = "Model\nV1 x 0 1\nM1 x x 0 0 part\n.model part NMOS(KF=1e-24)\n.noise V(x) V1 lin 1 1 1\n.end";
    let e = compile(deck).and_then(|p| p.noise()).unwrap_err();
    assert_eq!(&deck[e.bytes], "KF");
}
