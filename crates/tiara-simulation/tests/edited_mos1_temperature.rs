//! Local and swept temperatures in edited four-terminal Level 1 devices.
use tiara_simulation::editable_netlist::{DcTransfer, Diagnostic, TransientRun, compile};

const KQ: f64 = 1.380_649e-23 / 1.602_176_634e-19;
const PAIR: &str = "Level 1 MOSFET temperature
VD d 0 2
VG g 0 1.8
VS s 0 0
VB b 0 -.5
M1 d g s b pair W=20u L=5u M=2 AD=2p AS=1p DTEMP=10
M2 d g s b pair W=20u L=5u M=2 AD=2p AS=1p TEMP=27 DTEMP=100
.model pair NMOS(LEVEL=1 VTO=.8 KP=50u GAMMA=.5 PHI=.64 LAMBDA=.02
+ TNOM=27 JS=100u IS=10f)
.dc TEMP -33 67 50 NMOS pair(KP) LIST 50u 100u 50u
.end";
fn near(a: f64, b: f64) {
    assert!(
        (a - b).abs() <= 2e-8 * b.abs().max(1e-10),
        "{a:e} expected {b:e}"
    );
}

fn terminals(t: f64, s: f64, kp: f64) -> [f64; 4] {
    let gap = |x: f64| 1.16 - 7.02e-4 * x * x / (x + 1108.);
    let r = t / 300.15;
    let shift = (s * 0.5).mul_add(gap(300.15) - gap(t), 0.8);
    let phi = (3. * KQ * t).mul_add(-r.ln(), r.mul_add(0.64 - gap(300.15), gap(t)));
    let threshold = 0.5_f64.mul_add(phi - 0.64 + (phi + 0.5).sqrt() - 0.8, shift);
    let channel = 4. * kp * 1.04 * (1.8 - threshold).powi(2) / r.powf(1.5);
    let js = 1e-4 * ((gap(300.15) / 300.15 - gap(t) / t) / KQ).exp();
    let bulk = |v: f64, area: f64| (2. * area * js).mul_add((v / (KQ * t)).exp_m1(), v * 1e-12);
    let bd = bulk(-2.5, 2e-12);
    let bs = bulk(-0.5, 1e-12);
    [channel - bd, 0., -channel - bs, bd + bs].map(|i| s * i)
}

#[test]
fn both_polarities_and_axis_orders_recompute_each_point() -> Result<(), Diagnostic> {
    for s in [1., -1.] {
        let deck = if s > 0. {
            PAIR.to_string()
        } else {
            PAIR.replace("NMOS", "PMOS")
                .replace("VTO=.8", "VTO=-.8")
                .replace("d 0 2", "d 0 -2")
                .replace("g 0 1.8", "g 0 -1.8")
                .replace("b 0 -.5", "b 0 .5")
        };
        for reverse in [false, true] {
            let mut text = deck.clone();
            if reverse {
                let family = if s > 0. { "NMOS" } else { "PMOS" };
                text = text.replace(
                    &format!("TEMP -33 67 50 {family} pair(KP) LIST 50u 100u 50u"),
                    &format!("{family} pair(KP) 50u 100u 50u TEMP LIST -33 17 67"),
                );
            }
            let DcTransfer::Results(data) = compile(&text)?.dc_transfer(None)? else {
                panic!()
            };
            assert_eq!(data.rows.len(), if reverse { 2 } else { 3 });
            for (i, t) in [250.15, 300.15, 350.15].into_iter().enumerate() {
                for (j, kp) in [50e-6, 100e-6, 50e-6]
                    .into_iter()
                    .take(if reverse { 2 } else { 3 })
                    .enumerate()
                {
                    let (row, start) = if reverse {
                        (j, 5 + 8 * i)
                    } else {
                        (i, 5 + 8 * j)
                    };
                    let values = &data.rows[row][start..start + 4];
                    assert!(values.iter().sum::<f64>().abs() < 1e-17);
                    for ((&measured, a), b) in values
                        .iter()
                        .zip(terminals(t, s, kp))
                        .zip(terminals(300.15, s, kp))
                    {
                        near(-measured, a + b);
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn local_bulk_voltage_and_noise_use_the_same_temperature() -> Result<(), Diagnostic> {
    let t = 350.;
    let vt = KQ * t;
    let v = -4. * vt;
    let flux = (-4_f64).exp();
    let sink = -2. * 1e-8_f64.mul_add(flux - 1., v * 1e-12);
    let y = 2. * (1e-8 / vt).mul_add(flux, 1e-12);
    for (family, s) in [("NMOS", 1.), ("PMOS", -1.)] {
        let deck = format!(
            "Reverse
I1 g 0 DC {} AC 1
M1 0 0 0 g gate DTEMP=49.85
.model gate {family}(TREF=76.85 IS=10n)
.tran 1n 3n
.noise V(g) I1 DEC 1 1 10
.end",
            s * sink
        );
        near(compile(&deck)?.dc_nodal_voltages()?[0].volts, s * v);
        near(compile(&deck)?.ac_nodal_voltages(1.)?[0].magnitude, 1. / y);
        let TransientRun::Results(tr) = compile(&deck)?.transient(None)? else {
            panic!()
        };
        for r in tr.rows {
            near(r[1], s * v);
        }
        let noise = compile(&deck)?.noise()?;
        for r in noise.rows {
            near(
                r[1].unwrap(),
                (4. * 1.602_176_634e-19 * 1e-8 * (1. + flux)).sqrt() / y,
            );
        }
    }
    Ok(())
}

#[test]
fn invalid_options_point_to_the_token_and_late_errors_discard_all_rows() {
    for (field, model, token) in [
        ("TEMP=27 temp=42", "", "temp"),
        ("TEMP=-273.15", "", "-273.15"),
        ("", "TNOM=-274", "-274"),
        ("", "TREF=27 TNOM=25", "TNOM"),
        ("", "TEMP=17", "TEMP"),
        ("DTEMP=10 DTEMP=15", "", "DTEMP"),
    ] {
        let text = format!(
            "Diagnosis\nVD d 0 2\nM1 d 0 0 0 m {field}\n.model m NMOS(LEVEL=1 {model})\n.end"
        );
        let err = compile(&text).unwrap_err();
        assert_eq!(&text[err.bytes], token, "{text}");
    }
    let deck = PAIR.replace("67 50 NMOS", "367 50 NMOS");
    let err = compile(&deck).unwrap().dc_transfer(None).unwrap_err();
    assert!(
        deck[err.bytes].starts_with(".dc") && err.message.contains("M1"),
        "{}",
        err.message
    );
}

#[test]
fn tref_axis_matches_tnom_in_the_model_and_dialog_offers_temp() -> Result<(), Diagnostic> {
    let base = PAIR.split(".dc").next().unwrap();
    let DcTransfer::ChooseSources(choices) = compile(&format!("{base}.end"))?.dc_transfer(None)?
    else {
        panic!()
    };
    assert!(choices.iter().any(|s| s == "TEMP"));
    let mut rows = Vec::new();
    for key in ["TREF", "TNOM"] {
        let text = format!("{base}.dc NMOS pair({key}) 7 47 20\n.end");
        let DcTransfer::Results(data) = compile(&text)?.dc_transfer(None)? else {
            panic!()
        };
        assert_eq!(data.rows.len(), 3);
        assert!((data.rows[0][5] - data.rows[2][5]).abs() > 1e-6);
        rows.push(data.rows);
    }
    assert_eq!(rows[0], rows[1]);
    Ok(())
}
