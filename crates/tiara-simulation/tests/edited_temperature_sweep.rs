use tiara_simulation::editable_netlist::{DcTransfer, Diagnostic, compile};
const AMBIENT: &str = "Ambient resistance
V1 in 0 6
Rfilm in out sheet NRS=10 SCALE=1.5 M=2 DTEMP=10
Rload out 0 1k
.model sheet R(RSH=100 TC1=2m TC2=10u TNOM=17)
.dc TEMP -43 57 50 Rfilm LIST 1k 2k
.end";
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-10 * b.abs().max(1e-6), "{a} {b}");
}
#[test]
fn ambient_and_resistor_axis_orders_check_thermal_law_and_power() -> Result<(), Diagnostic> {
    for (card, local, exponential) in [
        ("DTEMP=10", false, false),
        ("DTEMP=10 TEMP=67", true, false),
        ("DTEMP=10 TCE=1", false, true),
    ] {
        for reverse in [false, true] {
            let mut text = AMBIENT.replace("DTEMP=10", card);
            if reverse {
                text = text.replace(
                    "TEMP -43 57 50 Rfilm LIST 1k 2k",
                    "Rfilm 1k 2k 1k TEMP LIST -43 7 57",
                );
            }
            let DcTransfer::Results(t) = compile(&text)?.dc_transfer(None)? else {
                panic!()
            };
            assert_eq!(t.columns[0], if reverse { "Rfilm" } else { "TEMP" });
            assert_eq!(t.rows.len(), if reverse { 2 } else { 3 });
            for (j, ambient) in [-43., 7., 57.].into_iter().enumerate() {
                for (i, r) in [1000., 2000.].into_iter().enumerate() {
                    let dt = if local { 50. } else { ambient - 7. };
                    let factor = if exponential {
                        1.01_f64.powf(dt)
                    } else {
                        1e-5_f64.mul_add(dt, 2e-3).mul_add(dt, 1.)
                    };
                    let ohms = r * 0.75 * factor;
                    let (row, col) = if reverse {
                        (i, 1 + 3 * j)
                    } else {
                        (j, 1 + 3 * i)
                    };
                    let values = &t.rows[row];
                    near(values[0], if reverse { r } else { ambient });
                    let v = values[col + 1];
                    let current = -values[col + 2];
                    near(v, 1000. * current);
                    near(6. - v, current * ohms);
                    near(
                        current * 6.,
                        (6. - v).mul_add((6. - v) / ohms, v.powi(2) / 1000.),
                    );
                }
            }
        }
    }
    Ok(())
}
#[test]
fn invalid_thermal_samples_refuse_the_whole_run() {
    for (text, label) in [
        (AMBIENT.replace("TC1=2m", "TC1=-30m"), "Rfilm"),
        (AMBIENT.replace("DTEMP=10", "DTEMP=-240"), "Rfilm"),
        (AMBIENT.replace("-43 57 50", "-300 57 50"), "absolute zero"),
        (AMBIENT.replace(".end", "C1 out 0 1p TC1=-40m\n.end"), "C1"),
        (
            AMBIENT.replace(
                ".end",
                "Mlimit out 0 0 0 clamp DTEMP=-240\n.model clamp NMOS\n.end",
            ),
            "Mlimit",
        ),
    ] {
        let e = compile(&text)
            .and_then(|p| p.dc_transfer(None))
            .unwrap_err();
        assert!(e.message.contains(label), "{e:?}");
        assert!(text[e.bytes].starts_with(".dc"));
    }
}

#[test]
fn ambient_source_dialog_and_directive_agree() -> Result<(), Diagnostic> {
    use tiara_simulation::analysis_request::DcTransferSettings;
    let base = AMBIENT.split(".dc").next().unwrap();
    let mut fields = DcTransferSettings::default();
    fields.main.input = "temp".into();
    fields.main.start = "-43".into();
    fields.main.end = "57".into();
    fields.main.points = "3".into();
    fields.nested.input = "v1".into();
    fields.nested.start = "6".into();
    fields.nested.end = "3".into();
    fields.nested.points = "2".into();
    let DcTransfer::Results(t) = compile(&format!("{base}.end"))?.dc_transfer(Some(&fields))?
    else {
        panic!()
    };
    let DcTransfer::Results(reverse) =
        compile(&format!("{base}.dc V1 6 3 -3 temp LIST -43 7 57\n.end"))?.dc_transfer(None)?
    else {
        panic!()
    };
    assert_eq!(t.columns[0], "TEMP");
    assert_eq!(reverse.columns[2], "V(out) [TEMP=-43]");
    for (row, r) in [693.75, 750., 843.75].into_iter().enumerate() {
        for (outer, rail) in [6., 3.].into_iter().enumerate() {
            let i = rail / (1000. + r);
            near(t.rows[row][outer * 3 + 2], i * 1000.);
            near(reverse.rows[outer][row * 3 + 2], i * 1000.);
            near(t.rows[row][outer * 3 + 3], -i);
            near(reverse.rows[outer][row * 3 + 3], -i);
        }
    }
    Ok(())
}

#[test]
fn temperature_changes_switch_state_and_may_hold_it_across_the_band() -> Result<(), Diagnostic> {
    let deck = "Band\nV in 0 4\nRtop in c 1k TC1=10m\nRbottom c 0 1k\nRload in out 999\nS1 out 0 c 0 ctl OFF\n.model ctl SW(VT=2 VH=0.25 RON=1 ROFF=1meg)\n.dc TEMP LIST -23 27 77\n.end";
    let DcTransfer::Results(t) = compile(deck)?.dc_transfer(None)? else {
        panic!()
    };
    for (row, on) in t.rows.iter().zip([true, true, false]) {
        let r = if on { 1. } else { 1e6 };
        near(row[3], 4. * r / (999. + r));
    }
    let deck = deck.replace("TEMP LIST -23 27 77", "TEMP 27 -23 -50 Rload LIST 999 1999");
    let DcTransfer::Results(t) = compile(&deck)?.dc_transfer(None)? else {
        panic!()
    };
    for (row, on) in t.rows.iter().zip([false, true]) {
        let r = if on { 1. } else { 1e6 };
        near(row[3], 4. * r / (999. + r));
        near(row[7], 4. * r / (1999. + r));
    }
    Ok(())
}

#[test]
fn every_passive_is_checked_even_if_its_dc_limit_is_identical() {
    for device in ["Cbad out 0 1n", "Lbad out b 1m"] {
        let deck = format!(
            "Invalid last sample\nI1 0 out 1m\nR1 out 0 1k\n{device} TC1=-40m\n.dc TEMP 27 57 30\n.end"
        );
        let err = compile(&deck)
            .and_then(|p| p.dc_transfer(None))
            .unwrap_err();
        assert!(
            err.message.contains("bad") && err.message.contains("57"),
            "{err:?}"
        );
    }
}
