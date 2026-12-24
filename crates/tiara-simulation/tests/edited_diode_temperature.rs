use tiara_simulation::editable_netlist::{DcTransfer, Diagnostic, TransientRun, compile};

const KQ: f64 = 1.380_649e-23 / 1.602_176_634e-19;
const DECK: &str = "Thermal bias
I1 0 out 1m
D1 out 0 local
+ DTEMP = 10
I2 0 fixed 1m
D2 fixed 0 LOCAL temp=17 dtemp=200
.model local D(IS=2p TNOM=17 N=1.5 EG=.9 XTI=2 RS=10 TRS=1m TRS2=10u)
.dc TEMP -43 57 50 D local(EG) LIST .8 .9 .8
.end";

fn near(a: f64, b: f64) {
    assert!(
        (a - b).abs() < 5e-9 * b.abs().max(1e-12),
        "{a:e} expected {b:e}"
    );
}

fn check_balance(terminal: f64, temp: f64, eg: f64) {
    let t = temp + 273.15;
    let dt = temp - 17.;
    let rs = 10. * 1e-5_f64.mul_add(dt, 1e-3).mul_add(dt, 1.);
    let junction = (-1e-3_f64).mul_add(rs, terminal);
    let factor = (t / 290.15).powf(2. / 1.5) * ((1. / 290.15 - 1. / t) * eg / (1.5 * KQ)).exp();
    let diffusion = 2e-12 * factor * (junction / (1.5 * KQ * t)).exp_m1();
    near(junction.mul_add(1e-12, diffusion), 1e-3);
}

#[test]
fn nested_model_and_ambient_rebind_shared_diodes_from_nominal_values() -> Result<(), Diagnostic> {
    for reverse in [false, true] {
        let deck = if reverse {
            DECK.replace(
                "TEMP -43 57 50 D local(EG) LIST .8 .9 .8",
                "D local(EG) .8 .9 .1 TEMP LIST -43 7 57",
            )
        } else {
            DECK.to_owned()
        };
        let DcTransfer::Results(table) = compile(&deck)?.dc_transfer(None)? else {
            panic!()
        };
        for (i, t) in [-43., 7., 57.].into_iter().enumerate() {
            for (j, eg) in [0.8, 0.9, 0.8]
                .into_iter()
                .enumerate()
                .take(if reverse { 2 } else { 3 })
            {
                let (r, col) = if reverse {
                    (j, 1 + i * 2)
                } else {
                    (i, 1 + j * 2)
                };
                let row = &table.rows[r];
                near(row[0], if reverse { eg } else { t });
                check_balance(row[col], t + 10., eg);
                check_balance(row[col + 1], 17., eg);
            }
        }
    }
    Ok(())
}

#[test]
fn fixed_and_swept_temperature_agree_in_bias_ac_and_transient() -> Result<(), Diagnostic> {
    let deck = "Local
I1 0 out DC 1m AC 1
D1 out 0 local TEMP=57
.model local D(IS=2p TNOM=17 N=1.5 EG=.9 XTI=2 RS=10 TRS1=1m TRS2=10u)
.end";
    let v = compile(deck)?.dc_nodal_voltages()?[0].volts;
    check_balance(v, 57., 0.9);
    let ac = compile(deck)?.ac_nodal_voltages(1e3)?;
    let vj = (-1e-3_f64).mul_add(10.56, v);
    let t = 330.15;
    let saturation =
        2e-12 * (t / 290.15_f64).powf(2. / 1.5) * ((1. / 290.15 - 1. / t) * 0.9 / (1.5 * KQ)).exp();
    let g = (vj.mul_add(-1e-12, 1e-3) + saturation) / (1.5 * KQ * t) + 1e-12;
    near(ac[0].magnitude, 10.56 + g.recip());
    let TransientRun::Results(tr) =
        compile(&deck.replace(".end", ".tran 1u 4u\n.end"))?.transient(None)?
    else {
        panic!()
    };
    assert!(tr.rows.len() >= 4);
    for row in tr.rows {
        near(row[1], v);
    }
    let swept = deck
        .replace(" TEMP=57", "")
        .replace(".end", ".dc TEMP 7 57 50\n.end");
    let DcTransfer::Results(dc) = compile(&swept)?.dc_transfer(None)? else {
        panic!()
    };
    near(dc.rows[1][1], v);
    Ok(())
}

#[test]
fn breakdown_voltage_tracks_absolute_tcv_and_series_resistance() -> Result<(), Diagnostic> {
    let deck = "Clamp
I1 z 0 1m
D1 z 0 clamp
.model clamp D(IS=1p N=2 BV=5 IBV=1m TCV=2m RS=10 TRS1=1m)
.dc TEMP 27 127 50
.end";
    let DcTransfer::Results(table) = compile(deck)?.dc_transfer(None)? else {
        panic!()
    };
    for (row, want) in table.rows.iter().zip([-5.01, -4.9105, -4.811]) {
        // The parallel numerical shunt supplies less than 6 pA at breakdown.
        assert!((row[1] - want).abs() < 1e-9);
    }
    Ok(())
}

#[test]
fn invalid_options_and_thermal_trials_are_located_and_fail_atomically() {
    for (original, bad, token) in [
        ("DTEMP = 10", "dtemp=1 DTEMP=2", "DTEMP"),
        ("DTEMP = 10", "TEMP=-273.15", "-273.15"),
        ("DTEMP = 10", "TEMP=", "TEMP"),
        ("TRS=1m", "TRS=1m TRS1=2m", "TRS1"),
        ("TNOM=17", "TNOM=-300", "-300"),
        ("EG=.9", "EG=-1", "-1"),
    ] {
        let text = DECK.replace(original, bad);
        let err = compile(&text).unwrap_err();
        assert_eq!(&text[err.bytes], token);
    }
    for text in [
        DECK.replace("DTEMP = 10", "DTEMP=-250"),
        DECK.replace("TRS=1m", "TRS=-50m"),
    ] {
        let err = compile(&text)
            .and_then(|p| p.dc_transfer(None))
            .unwrap_err();
        assert!(
            text[err.bytes].starts_with(".dc") && err.message.contains("D1"),
            "{}",
            err.message
        );
    }
}
