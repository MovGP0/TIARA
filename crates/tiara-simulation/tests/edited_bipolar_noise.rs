//! Direct two-node solution of the amplifier in both bias regimes.
use tiara_simulation::editable_netlist::{Diagnostic, compile};
use tiara_spice::Complex64 as C;

const Q: f64 = 1.602_176_634e-19;
const KT: f64 = 1.380_649e-23 * 300.15;
const VT: f64 = KT / Q;

fn near(value: Option<f64>, want: f64) {
    let Some(actual) = value else {
        panic!("missing noise contribution")
    };
    assert!((actual / want - 1.).abs() < 1e-8, "{actual:e} vs {want:e}");
}

#[test]
fn common_emitter_and_saturated_device_match_complex_nodal_solution() -> Result<(), Diagnostic> {
    let f = 1e10_f64;
    let base = VT * f.ln();
    for collector in [2., 0.] {
        let r = f * (-collector / VT).exp();
        let forward = 1e-14 * (f - 1.);
        let reverse = 1e-14 * (r - 1.);
        let input = 1e3_f64.mul_add(
            1e-12_f64.mul_add(base + base - collector, forward / 100. + reverse / 2.),
            base,
        );
        let supply = 2e3_f64.mul_add(
            1.5_f64.mul_add(-reverse, 1e-12_f64.mul_add(collector - base, forward)),
            collector,
        );
        let gf = 1e-14 * f / VT;
        let gr = 1e-14 * r / VT;
        for (family, sign) in [("NPN", 1.), ("PNP", -1.)] {
            let deck = format!(
                "Amplifier\nVin in 0 {} AC 1\nVcc rail 0 {}\nRin in b 1k\nRload rail c 2k\nQ1 c b 0 amp\n.model amp {family}(IS=10f BF=100 BR=2 CJE=1n CJC=500p MJE=0 MJC=0)\n.op\n.noise V(c) Vin DEC 10 1 10Meg\n.end",
                sign * input,
                sign * supply
            );
            let bias = compile(&deck)?.dc_nodal_voltages()?;
            let node = |key| bias.iter().find(|n| n.node == key).unwrap().volts;
            assert!(sign.mul_add(-collector, node("c")).abs() < 1e-10);
            assert!(sign.mul_add(-base, node("b")).abs() < 1e-10);
            let run = compile(&deck)?.noise()?;
            assert_eq!(run.rows.len(), 71);
            assert_eq!(
                &run.columns[5..],
                [
                    "Rin thermal [V/√Hz]",
                    "Rload thermal [V/√Hz]",
                    "Q1 collector-emitter [V/√Hz]",
                    "Q1 base-emitter [V/√Hz]",
                    "Q1 base-collector [V/√Hz]",
                ]
            );
            for row in run.rows {
                let w = std::f64::consts::TAU * row[0].unwrap();
                // Invert the B,C admittance matrix. The BC source has
                // opposite signs on the two RHS entries at every frequency.
                let ybc = C::new(gr / 2. + 1e-12, w * 5e-10);
                let bb = C::new(1e-3 + gf / 100. + 1e-12, w * 1e-9) + ybc;
                let cb = (gf - gr) - ybc;
                let cc = (5e-4 + gr) + ybc;
                let det = bb * cc + ybc * cb;
                let zb = -cb / det;
                let zc = bb / det;
                let gain = zb.norm() * 1e-3;
                let powers = [
                    4. * KT * 1e-3 * zb.norm_sqr(),
                    4. * KT * 5e-4 * zc.norm_sqr(),
                    2. * Q * 1e-14 * (f + r) * zc.norm_sqr(),
                    2. * Q * 1e-16 * (f + 1.) * zb.norm_sqr(),
                    2. * Q * 5e-15 * (r + 1.) * (zc - zb).norm_sqr(),
                ];
                let total = powers.iter().sum::<f64>().sqrt();
                near(row[1], total);
                near(row[2], total / gain);
                near(row[4], gain);
                for (term, power) in row[5..].iter().zip(powers) {
                    near(*term, power.sqrt());
                }
            }
        }
    }
    Ok(())
}

#[test]
fn instance_area_scales_intrinsic_shot_and_series_sources_together() -> Result<(), Diagnostic> {
    let deck = |devices: &str| {
        format!(
            "Area\nVcc rail 0 3\nVin b 0 0.6\nRload rail out 1k\n{devices}\n.model np NPN(IS=10f RB=100 RC=20 RE=80 BF=120 VAF=50)\n.noise V(out) Vin LIN 1 1 1\n.end"
        )
    };
    let parallel = compile(&deck(
        "Q1 out b 0 np\nQ2 out b 0 np\nQ3 out b 0 np\nQ4 out b 0 np",
    ))?
    .noise()?;
    let scaled = compile(&deck("Q1 out b 0 np AREA=2 M=2"))?.noise()?;
    assert_eq!(
        &scaled.columns[9..],
        [
            "Q1 collector resistance [V/√Hz]",
            "Q1 base resistance [V/√Hz]",
            "Q1 emitter resistance [V/√Hz]"
        ]
    );
    // A single explicitly scaled model has the same numerical shunts.
    let equivalent =
        deck("Q1 out b 0 np").replace("IS=10f RB=100 RC=20 RE=80", "IS=40f RB=25 RC=5 RE=20");
    let explicit = compile(&equivalent)?.noise()?;
    let p = &parallel.rows[0];
    let s = &scaled.rows[0];
    for i in [1, 2, 4, 5] {
        near(s[i], p[i].unwrap());
    }
    for i in 6..12 {
        near(s[i], explicit.rows[0][i].unwrap());
        let total = (0..4).map(|k| p[i + 6 * k].unwrap().powi(2)).sum::<f64>();
        // Four instances add three extra 1 pS shunts per junction. Bound
        // their effect on each source relative to the output spectrum.
        assert!((s[i].unwrap() - total.sqrt()).abs() < 2e-8 * s[1].unwrap());
    }
    Ok(())
}

#[test]
fn ambiguous_carrier_rates_are_reported_on_the_transistor() {
    for (fields, reason) in [
        ("NF=1.1", "NF"),
        ("NR=2", "NR"),
        ("ISE=1p NE=1.2", "NE"),
        ("ISC=1p NC=2", "NC"),
        ("IKF=1m", "IKF"),
        ("IKR=1m", "IKR"),
        ("RB=50 RBM=20 IRB=1m", "RBM"),
        ("RB=50 RBM=20 VAF=100", "RBM"),
        ("TF=1n PTF=10", "PTF"),
    ] {
        let deck = format!(
            "µ bias\nVcc c 0 1\nVin b 0 0.4\nQbad c b 0 np\n.model np NPN({fields})\n.noise V(c) Vin LIN 1 1 1\n.end"
        );
        let err = compile(&deck).and_then(|p| p.noise()).unwrap_err();
        assert_eq!(&deck[err.bytes], "Qbad");
        assert!(err.message.contains(reason), "{}", err.message);
    }
}
