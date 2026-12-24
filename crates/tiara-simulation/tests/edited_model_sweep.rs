use tiara_simulation::editable_netlist::{DcTransfer, Diagnostic, compile};

type Outcome<T> = Result<T, Diagnostic>;

const BOLTZMANN: f64 = 1.380_649e-23;
const CHARGE: f64 = 1.602_176_634e-19;
const GMIN: f64 = 1e-12;

fn table(text: &str) -> Outcome<(Vec<String>, Vec<Vec<f64>>)> {
    let DcTransfer::Results(t) = compile(text)?.dc_transfer(None)? else {
        panic!("expected a DC transfer table");
    };
    Ok((t.columns, t.rows))
}

fn close(actual: f64, expected: f64, relative: f64) {
    let scale = expected.abs().max(f64::MIN_POSITIVE);
    assert!(
        (actual - expected).abs() <= relative * scale,
        "{actual} differs from {expected}"
    );
}

#[test]
fn sheet_resistance_sweep_follows_squares_multiplier_scale_and_temperature() -> Outcome<()> {
    let deck = "sheet resistance sweep\nI1 0 out 1m\nI2 0 ref 1m\nI3 0 fixed 1m\n\
        R1 out 0 sheet NRS=10 M=2 SCALE=1.5\nR2 ref 0 sheet NRS=4\nR3 fixed 0 2k sheet\n\
        .model sheet R(RSH=100 TC1=2m TNOM=17)\n\
        .dc R sheet(RSH) 50 150 50 TEMP LIST -33 17 67\n.end\n";
    let (columns, rows) = table(deck)?;
    assert_eq!(columns.len(), 1 + 3 * 3);
    for (family, temp) in [-33, 17, 67].into_iter().enumerate() {
        let base = 1 + 3 * family;
        for (i, node) in ["out", "ref", "fixed"].iter().enumerate() {
            assert_eq!(columns[base + i], format!("V({node}) [TEMP={temp}]"));
        }
    }
    assert_eq!(rows.len(), 3);
    for (row, rsh) in rows.iter().zip([50.0, 100.0, 150.0]) {
        close(row[0], rsh, 1e-12);
        for (family, temp) in [-33.0_f64, 17.0, 67.0].into_iter().enumerate() {
            let factor = 2e-3_f64.mul_add(temp - 17.0, 1.0);
            let base = 1 + 3 * family;
            close(row[base], 1e-3 * rsh * 10.0 * 1.5 / 2.0 * factor, 1e-9);
            close(row[base + 1], 1e-3 * rsh * 4.0 * factor, 1e-9);
            close(row[base + 2], 1e-3 * 2e3 * factor, 1e-9);
        }
    }
    Ok(())
}

#[test]
fn diode_saturation_current_sweep_satisfies_shockley_law() -> Outcome<()> {
    let deck = "diode saturation sweep\nI1 0 fixed 1m\nD1 fixed 0 clamp\n\
        .model clamp D(IS=1p N=1)\n.dc D clamp(IS) LIST 1p 2p 4p\n.end\n";
    let (columns, rows) = table(deck)?;
    assert_eq!(columns.len(), 2);
    assert_eq!(columns[1], "V(fixed)");
    assert_eq!(rows.len(), 3);
    let thermal = BOLTZMANN * 300.15 / CHARGE;
    for (row, saturation) in rows.iter().zip([1e-12, 2e-12, 4e-12]) {
        close(row[0], saturation, 1e-12);
        let voltage = row[1];
        let current = saturation.mul_add((voltage / thermal).exp_m1(), GMIN * voltage);
        close(current, 1e-3, 1e-9);
    }
    for pair in rows.windows(2) {
        close(
            pair[0][1] - pair[1][1],
            thermal * std::f64::consts::LN_2,
            1e-8,
        );
    }
    Ok(())
}

#[test]
fn aliased_parameters_cannot_both_be_swept() {
    let deck = "aliased double target\nI1 0 out 1m\nR1 out 0 sheet\n\
        .model sheet R(R=1k)\n.dc RES sheet(RES) 1k 3k 1k R sheet(R) LIST 2k 3k\n.end\n";
    let err = table(deck).unwrap_err();
    assert!(err.message.contains("different targets"), "{err:?}");
    assert!(deck[err.bytes].starts_with(".dc"));
}

#[test]
fn renewed_switch_model_keeps_history_inside_a_curve_only() -> Outcome<()> {
    let deck = "Band\nV in 0 3\nVcc p 0 5\nR p out 999\nS1 out 0 in 0 driver OFF\n.model Driver SW(VH=1.5 RON=1 VT=4 ROFF=1meg)\n.dc SW driver(VT) 4 1 -1 SW DRIVER(RON) LIST 1 101 1\n.end";
    let (_, rows) = table(deck)?;
    assert_eq!(rows.len(), 4);
    for row in rows {
        for (block, on) in row[1..].as_chunks::<5>().0.iter().zip([1., 101., 1.]) {
            let r = if row[0] < 1.5 { on } else { 1e6 };
            close(block[2], 5. * r / (999. + r), 1e-10);
        }
    }
    let deck = deck.replace("4 1 -1", "1 5 1");
    let (_, rows) = table(&deck)?;
    for row in rows {
        for (block, on) in row[1..].as_chunks::<5>().0.iter().zip([1., 101., 1.]) {
            let r = if row[0] > 4.5 { 1e6 } else { on };
            close(block[2], 5. * r / (999. + r), 1e-10);
        }
    }
    Ok(())
}
#[test]
fn signed_source_with_nested_diode_series_resistance_rebinds_every_use() -> Outcome<()> {
    let deck = "Clamp\nI1 0 out 0\nD1 out 0 led\n.model led D(IS=1p\n+ RS=10)\n.dc I1 1m 3m 1m D LeD(rS) LIST 0 10 100\n.end";
    let (_, rows) = table(deck)?;
    for row in rows {
        for (&v, r) in row[1..].iter().zip([0., 10., 100.]) {
            let junction = row[0].mul_add(-r, v);
            let diode = 1e-12 * ((junction / (BOLTZMANN * 300.15 / CHARGE)).exp_m1() + junction);
            close(diode, row[0], 1e-9);
        }
    }
    Ok(())
}
#[test]
fn invalid_model_cases_preserve_draft_location() {
    for (axis, needle) in [
        ("D other(IS) 1p 3p 1p", "Unknown"),
        ("NPN led(IS) 1p 3p 1p", "expected"),
        ("D led(BV) 1 3 1", "declare"),
        ("D led(IS) LIST 2p 1p 0", "IS"),
        (
            "D led(JS) 1p 2p 1p D LED(IS) LIST 1p 2p",
            "different targets",
        ),
        ("D led(IS) 1p 2p 1p D led(RS) LIST 1 -2", "RS"),
        ("D unused(IS) 1p 2p 1p", "No device"),
    ] {
        let text = format!(
            "µ sweep\nI1 0 out 1m\nD1 out 0 led\n.model led D(IS=1p RS=10)\n.model unused D(IS=1p)\n.dc {axis}\n.end"
        );
        let err = table(&text).unwrap_err();
        assert!(
            err.message.contains(needle) && text[err.bytes.clone()].starts_with(".dc"),
            "{err:?}"
        );
    }
}
#[test]
fn fet_model_transconductance_follows_square_law() -> Outcome<()> {
    let deck = "Transfer\nVd d 0 5\nVg g 0 3\nM1 d g 0 0 mos W=2u L=1u\n.model mos NMOS(LEVEL=1 KP=1m VTO=1 LAMBDA=0)\n.dc NMOS mos(KP) 1m 3m 1m NMOS mos(VTO) LIST 1 2\n.end";
    let (_, rows) = table(deck)?;
    for row in rows {
        // Constant body leakage cancels at fixed drain and substrate voltage.
        let difference = row[7] - row[3];
        close(difference, row[0] * (4. - 1.), 1e-8);
    }
    Ok(())
}

#[test]
fn signed_current_changes_cancel_leakage_at_fixed_terminal_voltages() -> Outcome<()> {
    for (sign, fet, bipolar) in [(1., "NJF", "NPN"), (-1., "PJF", "PNP")] {
        // The channel is saturated with 1 V overdrive. Both gate junction
        // voltages stay fixed, so only the channel current changes.
        let deck = format!(
            "Channel\nVd d 0 {}\nVg g 0 {}\nJ1 d g 0 local\n.model local {fet}(VTO=-2 BETA=100u)\n.dc {fet} local(BETA) 100u 300u 100u\n.end",
            5. * sign,
            -sign
        );
        let (columns, rows) = table(&deck)?;
        assert_eq!(columns[3], "I(Vd)");
        assert_eq!(rows.len(), 3);
        for pair in rows.windows(2) {
            close(pair[1][3] - pair[0][3], -sign * 1e-4, 1e-9);
        }

        // Doubling forward gain halves the forward base current. The
        // collector junction cancels. Remove the emitter GMIN current
        // explicitly because the bias equations divide it by gain too.
        let deck = format!(
            "Gain\nVc c 0 {}\nVb b 0 {}\nQ1 c b 0 gain\n.model gain {bipolar}(BF=100 IS=1f)\n.dc {bipolar} gain(BF) LIST 50 100 200\n.end",
            5. * sign,
            0.65 * sign
        );
        let (columns, rows) = table(&deck)?;
        assert_eq!(columns[4], "I(Vb)");
        assert_eq!(rows.len(), 3);
        let thermal = BOLTZMANN * 300.15 / CHARGE;
        let intrinsic = 1e-15 * (0.65 / thermal).exp_m1();
        for pair in rows.windows(2) {
            let shunt = sign * 0.65 * GMIN / (2. * pair[0][0]);
            close(
                pair[1][4] - pair[0][4] - shunt,
                sign * intrinsic / (2. * pair[0][0]),
                1e-9,
            );
        }
    }
    Ok(())
}
