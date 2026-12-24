//! JFET temperature laws through the edited netlist boundary.
use tiara_simulation::editable_netlist::{DcTransfer, Diagnostic, TransientRun, compile};

const KQ: f64 = 1.380_649e-23 / 1.602_176_634e-19;
const PAIR: &str = "JFET temperature
VD d 0 2.5
VG g 0 -1
VS s 0 0
J1 d g s pair DTEMP=10
J2 d g s pair TEMP=27 DTEMP=80
.model pair NJF(VTO=-2 BETA=100u BEX=-1.5 VTOTC=2m LAMBDA=.02
+ TNOM=27 IS=10f EG=1.11 XTI=2)
.dc TEMP -33 67 50 NJF pair(VTOTC) LIST 2m -2m 2m
.end";
fn near(a: f64, b: f64) {
    assert!(
        (a - b).abs() <= 2e-8 * b.abs().max(1e-10),
        "{a:e} expected {b:e}"
    );
}

fn currents(t: f64, slope: f64) -> [f64; 3] {
    let r = t / 300.15;
    let is = 1e-14 * r.powi(2) * (1.11 / KQ * (1. / 300.15 - 1. / t)).exp();
    let gate = |v: f64| is.mul_add((v / (KQ * t)).exp_m1(), v * 1e-12);
    let u = slope.mul_add(300.15 - t, 1.);
    let ch = 105e-6 * u * u / r.powf(1.5);
    [ch - gate(-3.5), gate(-3.5) + gate(-1.), -ch - gate(-1.)]
}

#[test]
fn nested_sweeps_evaluate_the_two_temperatures_from_the_original_model() -> Result<(), Diagnostic> {
    for (family, s) in [("NJF", 1.), ("PJF", -1.)] {
        let text = if s > 0. {
            PAIR.to_owned()
        } else {
            PAIR.replace("NJF", family)
                .replace("0 2.5", "0 -2.5")
                .replace("0 -1", "0 1")
        };
        for reverse in [false, true] {
            let deck = if reverse {
                text.replace(
                    &format!("TEMP -33 67 50 {family} pair(VTOTC) LIST 2m -2m 2m"),
                    &format!("{family} pair(VTOTC) -2m 2m 4m TEMP LIST -33 17 67"),
                )
            } else {
                text.clone()
            };
            let DcTransfer::Results(data) = compile(&deck)?.dc_transfer(None)? else {
                panic!()
            };
            assert_eq!(data.rows.len(), if reverse { 2 } else { 3 });
            for (i, t) in [250.15, 300.15, 350.15].into_iter().enumerate() {
                for (j, slope) in [0.002, -0.002, 0.002].into_iter().enumerate() {
                    let (row, col) = if reverse {
                        (1 - j % 2, 4 + 6 * i)
                    } else {
                        (i, 4 + 6 * j)
                    };
                    let v = &data.rows[row][col..col + 3];
                    for ((actual, a), b) in v
                        .iter()
                        .zip(currents(t, slope))
                        .zip(currents(300.15, slope))
                    {
                        near(*actual, -s * (a + b));
                    }
                    assert!(v.iter().sum::<f64>().abs() < 1e-17);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn intrinsic_lead_bias_survives_mirror_and_reversal() -> Result<(), Diagnostic> {
    let t = 350.;
    let ch = 600e-6 * 0.9 * 0.9 * 1.05 / (t / 300_f64).powf(1.5);
    let gate = |v: f64| 6e-14_f64.mul_add((v / (KQ * t)).exp_m1(), v * 1e-12);
    for (family, s) in [("NJF", 1.), ("PJF", -1.)] {
        for (d, source, direction) in [(2.5, 0., 1.), (0., 2.5, -1.)] {
            let gd = gate(-1. - d);
            let gs = gate(-1. - source);
            let id = f64::mul_add(direction, ch, -gd);
            let is = f64::mul_add(-direction, ch, -gs);
            let text = format!(
                "Series
VD d 0 {}
VG g 0 {}
VS s 0 {}
J1 d g s pair 2 M=3
+ TEMP = 76.85
.model pair {family}(VTO=-2 BETA=100u BEX=-1.5 TCV=-2m LAMBDA=.02
+ TREF=26.85 RD=60 RS=30 IS=10f EG=0)
.dc TEMP -23 77 50
.end",
                s * id.mul_add(10., d),
                -s,
                s * is.mul_add(5., source)
            );
            let DcTransfer::Results(data) = compile(&text)?.dc_transfer(None)? else {
                panic!()
            };
            for r in data.rows {
                near(r[4], -s * id);
                near(r[5], -s * (gs + gd));
                near(r[6], -s * is);
            }
        }
    }
    Ok(())
}

#[test]
fn local_gate_voltage_and_noise_use_the_same_temperature() -> Result<(), Diagnostic> {
    let t = 350.;
    let vt = KQ * t;
    let v = -4. * vt;
    let flux = (-4_f64).exp();
    let sink = -2. * 1e-8_f64.mul_add(flux - 1., v * 1e-12);
    let y = 2. * (1e-8 / vt).mul_add(flux, 1e-12);
    for (family, s) in [("NJF", 1.), ("PJF", -1.)] {
        let deck = format!(
            "Reverse
I1 g 0 DC {} AC 1
J1 0 g 0 gate DTEMP=49.85
.model gate {family}(TNOM=76.85 IS=10n)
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
fn explicit_percent_and_threshold_override_alternate_conventions() -> Result<(), Diagnostic> {
    let text = "Slope
VD d 0 3
VG g 0 -1
J1 d g 0 j TEMP=47
.model j NJF(TNOM=27 BETA=1m VTO=-2 TCV=1 VTOTC=2m BEX=5 BETATCE=-1 EG=0)
.dc NJF j(TREF) 7 27 20
.end";
    let DcTransfer::Results(table) = compile(text)?.dc_transfer(None)? else {
        panic!()
    };
    for r in table.rows {
        let dt = 47. - r[0];
        let u = (-0.002_f64).mul_add(dt, 1.);
        near(-r[3], (1e-3 * 1.01_f64.powf(-dt)).mul_add(u * u, 4.01e-12));
    }
    Ok(())
}

#[test]
fn malformed_options_and_bad_late_cases_give_source_diagnostics() {
    for (field, model, token) in [
        ("0", "", "0"),
        ("AREA=2 M=-1", "", "-1"),
        ("2 AREA=2", "", "AREA"),
        ("TEMP=-273.15", "", "-273.15"),
        ("TEMP=12 temp=13", "", "temp"),
        ("DTEMP =", "", "DTEMP"),
        ("UNKNOWN=4", "", "UNKNOWN"),
        ("", "TREF=5 TNOM=6", "TNOM"),
        ("", "TNOM=-274", "-274"),
        ("", "EG=-1", "-1"),
        ("", "N=0", "0"),
        ("", "TRD=1", "TRD"),
        ("", "TRS=2", "TRS"),
    ] {
        let text =
            format!("Reject\nVD d 0 3\nJ1 d 0 0 j\n+ {field}\n.model j NJF(BETA=1m {model})\n.end");
        let text = text.replace("\n+ \n", "\n");
        let err = compile(&text).unwrap_err();
        assert_eq!(&text[err.bytes], token, "{text}");
    }
    let deck = PAIR.replace("DTEMP=10\n", "DTEMP=-250\n");
    let err = compile(&deck).unwrap().dc_transfer(None).unwrap_err();
    assert!(deck[err.bytes].starts_with(".dc") && err.message.contains("J1"));
    let deck = PAIR.replace("BEX=-1.5", "BETATCE=10000");
    assert!(compile(&deck).unwrap().dc_transfer(None).is_err());
}
