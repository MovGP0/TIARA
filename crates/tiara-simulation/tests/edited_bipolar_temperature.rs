//! Check editable bipolar temperature against terminal laws, not saved simulator output.
use tiara_simulation::editable_netlist::{DcTransfer, Diagnostic, TransientRun, compile};

const KQ: f64 = 1.380_649e-23 / 1.602_176_634e-19;
const PAIR: &str = "Thermal gain
VC c 0 .45
VB b 0 .45
VE e 0 0
Q1 c b e amp DTEMP=10
Q2 c b e amp TEMP=27 DTEMP=100
.model amp NPN(IS=2p TNOM=27 BF=100 XTB=1 XTI=2 EG=.9)
.dc TEMP -33 67 50 NPN amp(XTB) LIST 1 2 1
.end";

fn near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 2e-8 * expected.abs().max(1e-10),
        "{actual:e} expected {expected:e}"
    );
}

fn at(t: f64, exponent: f64) -> [f64; 2] {
    let ratio = t / 300.15;
    let is = 2e-12 * ratio.powi(2) * ((1. / 300.15 - 1. / t) * 0.9 / KQ).exp();
    let ic = is.mul_add((0.45 / (KQ * t)).exp_m1(), 0.45e-12);
    [ic, ic / (100. * ratio.powf(exponent))]
}

#[test]
fn shared_models_and_outer_loops_do_not_accumulate_temperature_changes() -> Result<(), Diagnostic> {
    for (family, sign) in [("NPN", 1.), ("PNP", -1.)] {
        let text = PAIR
            .replace("NPN", family)
            .replace(" .45", if sign > 0. { " .45" } else { " -.45" });
        for reverse in [false, true] {
            let deck = if reverse {
                text.replace(
                    &format!("TEMP -33 67 50 {family} amp(XTB) LIST 1 2 1"),
                    &format!("{family} amp(XTB) 1 2 1 TEMP LIST -33 17 67"),
                )
            } else {
                text.clone()
            };
            let DcTransfer::Results(table) = compile(&deck)?.dc_transfer(None)? else {
                panic!()
            };
            assert_eq!(table.rows.len(), if reverse { 2 } else { 3 });
            for (i, t) in [250.15, 300.15, 350.15].into_iter().enumerate() {
                for (j, exponent) in
                    [1., 2., 1.]
                        .into_iter()
                        .enumerate()
                        .take(if reverse { 2 } else { 3 })
                {
                    let (r, col) = if reverse {
                        (j, 4 + 6 * i)
                    } else {
                        (i, 4 + 6 * j)
                    };
                    let row = &table.rows[r];
                    let [ic, ib] = at(t, exponent);
                    let [fixed_c, fixed_b] = at(300.15, exponent);
                    near(row[col], -sign * (ic + fixed_c));
                    near(row[col + 1], -sign * (ib + fixed_b));
                    near(row[col + 2], sign * (ic + fixed_c + ib + fixed_b));
                    assert!(row[col..col + 3].iter().sum::<f64>().abs() < 1e-12);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn temperature_dependent_lead_drops_use_combined_area_and_multiplicity() -> Result<(), Diagnostic> {
    // Construct external voltages from known intrinsic VBE and VBC.
    let vt = KQ * 350.15;
    let vbe = 0.55;
    let ic = 6e-12_f64.mul_add((vbe / vt).exp_m1(), vbe * 1e-12);
    let ib = ic / 100.;
    let ie = -(ic + ib);
    for (family, sign) in [("NPN", 1.), ("PNP", -1.)] {
        let deck = format!(
            "Leads
Vc c 0 {}
Vb b 0 {}
Ve e 0 {}
Q1 c b e amp AREA=2 M=3 TEMP=77
.model amp {family}(IS=1p EG=0 XTI=0 BF=100 RC=60 RB=120 RE=30
+ TRC=1m TRC2=10u TRB1=-1m TRE=2m)
.dc TEMP -23 77 50
.end",
            sign * ic.mul_add(10.75, vbe),
            sign * ib.mul_add(19., vbe),
            sign * ie * 5.5
        );
        let DcTransfer::Results(table) = compile(&deck)?.dc_transfer(None)? else {
            panic!()
        };
        for row in table.rows {
            for (got, value) in row[4..].iter().zip([ic, ib, ie]) {
                near(*got, -sign * value);
            }
        }
    }
    Ok(())
}

#[test]
fn fixed_temperature_applies_to_op_ac_and_transient() -> Result<(), Diagnostic> {
    let deck = "Local
I1 0 out DC 1m AC 1
Q1 out out 0 amp
+ TEMP = 77
.model amp NPN(IS=2p BF=100 TREF=27 XTB=1 XTI=2 EG=.9)
.tran 1u 4u
.end";
    let t = 350.15;
    let vt = KQ * t;
    let ratio = t / 300.15;
    let is = 2e-12 * ratio.powi(2) * ((1. / 300.15 - 1. / t) * 0.9 / KQ).exp();
    let gain = 1. + 1. / (100. * ratio);
    let v = compile(deck)?.dc_nodal_voltages()?[0].volts;
    near(gain * is.mul_add((v / vt).exp_m1(), v * 1e-12), 1e-3);
    let ac = compile(deck)?.ac_nodal_voltages(1e3)?;
    near(
        ac[0].magnitude,
        1. / (gain * (is / vt).mul_add((v / vt).exp(), 1e-12)),
    );
    let TransientRun::Results(tr) = compile(deck)?.transient(None)? else {
        panic!()
    };
    assert_eq!(tr.rows.len(), 5);
    for row in tr.rows {
        near(row[1], v);
    }
    Ok(())
}

#[test]
fn hot_parallel_equivalent_preserves_junction_and_lead_noise() -> Result<(), Diagnostic> {
    let deck="Noise
I1 0 x DC 0 AC 1
Q1 x x 0 amp TEMP=87 AREA=2 M=3
.model amp NPN(IS=100u BF=20 EG=0 XTI=1 XTB=1 RB=50 RC=10 RE=20 TRB=1m TRC=2m TRE=-1m CJE=1n CJC=500p)
.noise V(x) I1 DEC 2 1k 1Meg
.end";
    let copies = (0..6)
        .map(|i| format!("Q{i} x x 0 amp DTEMP=60"))
        .collect::<Vec<_>>()
        .join("\n");
    let six = deck.replace("Q1 x x 0 amp TEMP=87 AREA=2 M=3", &copies);
    let a = compile(deck)?.noise()?;
    let b = compile(&six)?.noise()?;
    assert_eq!(a.rows.len(), 7);
    for (single, parallel) in a.rows.iter().zip(b.rows) {
        for i in [1, 2, 4] {
            let Some((x, y)) = single[i].zip(parallel[i]) else {
                panic!()
            };
            near(x, y);
        }
        for i in 0..6 {
            let sum = (0..6)
                .map(|j| parallel[5 + 6 * j + i].unwrap_or(f64::NAN).powi(2))
                .sum::<f64>();
            near(single[5 + i].unwrap_or(f64::NAN), sum.sqrt());
        }
    }
    Ok(())
}

#[test]
fn invalid_local_values_and_sweeps_keep_source_positions() {
    for (old, new, bad) in [
        ("DTEMP=10\n", "TEMP=-273.15\n", "-273.15"),
        ("DTEMP=10\n", "TEMP=4 TEMP=1\n", "TEMP"),
        ("BF=100", "TNF1=1m", "TNF1"),
        ("BF=100", "TREF=17", "TREF"),
        ("BF=100", "RB=1 TRB=1m TRB1=2m", "TRB1"),
        ("BF=100", "TLEV=1", "1"),
        ("TNOM=27", "TNOM=-274", "-274"),
        ("EG=.9", "EG=-.2", "-.2"),
    ] {
        let deck = PAIR.replace(old, new);
        let err = compile(&deck).unwrap_err();
        assert_eq!(&deck[err.bytes], bad);
    }
    for deck in [
        PAIR.replace("DTEMP=10\n", "DTEMP=-250\n"),
        PAIR.replace("BF=100", "BF=100 RC=1 TRC1=-30m"),
    ] {
        let err = compile(&deck)
            .and_then(|p| p.dc_transfer(None))
            .unwrap_err();
        assert!(
            deck[err.bytes].starts_with(".dc") && err.message.contains("Q1"),
            "{}",
            err.message
        );
    }
}
