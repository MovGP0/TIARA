//! Physical checks for edited SPICE temperature options.
use tiara_simulation::editable_netlist::{DcTransfer, Diagnostic, TransientRun, compile};

const K: f64 = 1.380_649e-23;
const KQ: f64 = K / 1.602_176_634e-19;
const GMIN: f64 = 1e-12;

fn near(a: f64, b: f64, rel: f64) {
    assert!(
        (a - b).abs() <= rel * b.abs().max(1e-30),
        "{a:e} expected {b:e}"
    );
}

/// For N=1 and a constant gap, the saturation current is IS (T/Tn)^XTI exp((1/Tn - 1/T) EG/(k/q)).
fn saturation(is: f64, t: f64, tnom: f64, eg: f64, xti: f64) -> f64 {
    is * (t / tnom).powf(xti) * ((1. / tnom - 1. / t) * eg / KQ).exp()
}

/// Include the parallel numerical shunt when checking terminal current.
fn shockley(v: f64, is: f64, t: f64) -> f64 {
    is.mul_add((v / (KQ * t)).exp_m1(), GMIN * v)
}

#[test]
fn option_temp_sets_thermal_noise_and_option_tnom_sets_tc_reference() -> Result<(), Diagnostic> {
    let deck = "Option noise\nI1 0 out DC 0 AC 1\nRhot out 0 1k TC1=1m\n\
        Rcool out 0 1k TC1=1m DTEMP=-100\n.OPTIONS TEMP=127 TNOM=77\n\
        .noise V(out) I1 LIN 3 10 1k\n.end";
    // Rhot: 127 C, 50 K above TNOM. Rcool: DTEMP is relative to the option, so 27 C.
    let (hot, cool) = (1000. * 1.05, 1000. * 0.95);
    let r = hot * cool / (hot + cool);
    let (sh, sc) = (4. * K * 400.15 / hot, 4. * K * 300.15 / cool);
    let noise = compile(deck)?.noise()?;
    assert_eq!(noise.rows.len(), 3);
    assert_eq!(noise.columns[5], "Rhot thermal [V/√Hz]");
    assert_eq!(noise.columns[6], "Rcool thermal [V/√Hz]");
    let get = |v: Option<f64>| v.unwrap_or(f64::NAN);
    for row in noise.rows {
        near(get(row[4]), r, 1e-12);
        near(get(row[5]), r * sh.sqrt(), 1e-12);
        near(get(row[6]), r * sc.sqrt(), 1e-12);
        near(get(row[1]), r * (sh + sc).sqrt(), 1e-12);
    }
    let dc = compile(&deck.replace("DC 0", "DC 1m"))?.dc_nodal_voltages()?;
    near(dc[0].volts, r * 1e-3, 1e-12);
    Ok(())
}

#[test]
fn model_tnom_and_instance_temp_take_precedence_over_options() -> Result<(), Diagnostic> {
    let deck = "Precedence\nI1 0 a 1m\nD1 a 0 own\nI2 0 b 1m\nD2 b 0 shared TEMP=57\n\
        I3 0 c 1m\nD3 c 0 shared\n.model own D(IS=2p TNOM=17 EG=.9 XTI=2)\n\
        .model shared D(IS=2p EG=.9 XTI=2)\n.OPTIONS TNOM=57 TEMP=97\n.end";
    let nodes = compile(deck)?.dc_nodal_voltages()?;
    let volts = |n: &str| {
        nodes
            .iter()
            .find(|x| x.node == n)
            .map_or(f64::NAN, |x| x.volts)
    };
    let (ambient, nominal) = (370.15, 330.15);
    // D1: model TNOM (17 C) beats the option TNOM, ambient from the option.
    // D2: instance TEMP beats the option TEMP and equals the option TNOM: IS unscaled.
    // D3: both values come from the options.
    for (node, t, tn) in [
        ("a", ambient, 290.15),
        ("b", nominal, nominal),
        ("c", ambient, nominal),
    ] {
        let is = saturation(2e-12, t, tn, 0.9, 2.);
        near(shockley(volts(node), is, t), 1e-3, 5e-9);
    }
    // At equal ambient a lower nominal temperature means a larger IS and a smaller drop.
    assert!(volts("a") < volts("c"));
    Ok(())
}

#[test]
fn model_sweep_and_transient_run_at_the_option_temperature() -> Result<(), Diagnostic> {
    let deck = "Sweep\nI1 0 out 1m\nD1 out 0 led\n.model led D(IS=1p EG=1.11 XTI=3)\n\
        .OPTIONS TEMP=77\n.dc D led(IS) LIST 1p 2p 4p\n.end";
    // No TNOM anywhere: the nominal temperature stays at 27 C.
    let t = 350.15;
    let DcTransfer::Results(table) = compile(deck)?.dc_transfer(None)? else {
        panic!("expected a DC transfer table")
    };
    assert_eq!(table.rows.len(), 3);
    for (row, is) in table.rows.iter().zip([1e-12, 2e-12, 4e-12]) {
        near(row[0], is, 1e-12);
        near(
            shockley(row[1], saturation(is, t, 300.15, 1.11, 3.), t),
            1e-3,
            5e-9,
        );
    }
    // Doubling IS lowers the drop. Keep the finite reverse saturation term
    // and account for the small current through the numerical shunt.
    for pair in table.rows.windows(2) {
        let log_current = |row: &[f64]| {
            let is = saturation(row[0], t, 300.15, 1.11, 3.);
            (GMIN.mul_add(-row[1], 1e-3) / is).ln_1p()
        };
        let expected = KQ * t * (log_current(&pair[0]) - log_current(&pair[1]));
        near(pair[0][1] - pair[1][1], expected, 1e-7);
    }
    let tran = deck.replace(".dc D led(IS) LIST 1p 2p 4p", ".tran 1u 4u");
    let v = compile(&tran)?.dc_nodal_voltages()?[0].volts;
    near(v, table.rows[0][1], 1e-9);
    let TransientRun::Results(run) = compile(&tran)?.transient(None)? else {
        panic!("expected transient results")
    };
    assert!(run.rows.len() >= 4);
    for row in run.rows {
        near(row[1], v, 1e-9);
    }
    Ok(())
}

#[test]
fn temperature_errors_select_the_offending_utf8_token_without_ignoring_other_controls() {
    for (input, token) in [
        ("TEMP=-273.15", "-273.15"),
        ("TNOM=-274", "-274"),
        ("TEMP=1e999", "1e999"),
        ("TEMP=NaN", "NaN"),
        ("TEMP=bad", "bad"),
        ("TEMP", "TEMP"),
        ("TEMP=1\n+ Temp=20", "Temp"),
        ("TNOM=1\n.options tnom=12", "tnom"),
        ("TEMP=27 ITL1=50", "ITL1"),
        ("TEMP=27 reltol=1m", "reltol"),
        ("TEMP=27 LIST", "LIST"),
    ] {
        let deck = format!("µ circuit\nR1 a 0 1k\n.OpTioNs {input}\n.end");
        let err = compile(&deck).unwrap_err();
        assert_eq!(&deck[err.bytes], token, "{}", err.message);
        assert!(err.message.contains(".OPTIONS"));
    }
}

#[test]
fn model_defaults_and_instance_temperatures_are_independent_of_card_order() -> Result<(), Diagnostic>
{
    let devices = "I1 0 a 1m\nR1 a 0 1k TC1=4m\nI2 0 b 1m\nR2 b 0 film DTEMP=10\nI3 0 c 1m\nR3 c 0 1k TC1=4m TEMP=10 DTEMP=90\n.model film R(R=1k TC1=4m TNOM=27)";
    for options in [
        ".oPtIoNs temp = 40, tnom = 50",
        ".OPTIONS TEMP=40 ; µ\n+ tnom=50",
        ".options tnom=50\n.OPTIONS TEMP=40",
    ] {
        for body in [
            format!("{options}\n{devices}"),
            format!("{devices}\n{options}"),
        ] {
            let program = compile(&format!("Defaults\n{body}\n.op\n.end"))?;
            assert_eq!(program.analyses.locations.len(), 1);
            let nodes = program.dc_nodal_voltages()?;
            for (name, delta) in [("a", -10.), ("b", 23.), ("c", -40.)] {
                let v = nodes.iter().find(|node| node.node == name).unwrap().volts;
                near(v, 0.004_f64.mul_add(delta, 1.), 1e-12);
            }
        }
    }
    Ok(())
}

#[test]
fn ambient_applies_to_resistance_sweeps_and_yields_to_a_temperature_axis() -> Result<(), Diagnostic>
{
    for (sweep, points) in [
        (
            "R1 LIST 1k 2k 3k",
            [(1000., 77.), (2000., 77.), (3000., 77.)],
        ),
        (
            "TEMP LIST 12 50 77",
            [(1000., 12.), (1000., 50.), (1000., 77.)],
        ),
    ] {
        let deck = format!(
            "Swept\nI1 0 out 1m\nR1 out 0 1k TC1=4m\n.options TEMP=77 TNOM=12\n.dc {sweep}\n.end"
        );
        let DcTransfer::Results(data) = compile(&deck)?.dc_transfer(None)? else {
            panic!()
        };
        assert_eq!(data.rows.len(), points.len());
        for (row, (r, t)) in data.rows.iter().zip(points) {
            near(row[1], r * 1e-3 * 0.004_f64.mul_add(t - 12., 1.), 1e-12);
        }
    }
    Ok(())
}

#[test]
fn ac_corner_uses_the_adjusted_resistor_and_capacitor() -> Result<(), Diagnostic> {
    let deck = "RC\nV1 in 0 AC 1\nR1 in out 1k TC1=4m\nC1 out 0 1u TC1=-2m\n.OPTIONS TEMP=77 TNOM=27\n.end";
    let frequency = 1. / (std::f64::consts::TAU * 1200. * 0.9e-6);
    let response = compile(deck)?.ac_nodal_voltages(frequency)?;
    let v = response.iter().find(|node| node.node == "out").unwrap();
    near(v.magnitude, std::f64::consts::FRAC_1_SQRT_2, 1e-12);
    near(v.phase_degrees, -45., 1e-12);
    Ok(())
}

#[test]
fn transistor_defaults_match_explicit_temperatures_in_dc_ac_and_time() -> Result<(), Diagnostic> {
    // All three families have independent device-law checks in their temperature suites.
    // Compare the same circuit through the global, local and overridden paths.
    for (device, model) in [
        ("Q1 d g 0 amp", "NPN(IS=2p BF=100 XTB=1 XTI=2 EG=.9"),
        ("J1 d g 0 amp", "NJF(VTO=-2 BETA=100u BEX=-1.5 VTOTC=2m"),
        (
            "M1 d g 0 0 amp W=20u L=5u",
            "NMOS(LEVEL=1 VTO=.2 KP=50u GAMMA=.5 PHI=.64",
        ),
    ] {
        let gate = if device.starts_with('J') { "-1" } else { ".45" };
        let build = |global: &str, local: &str, reference: &str| {
            format!(
                "Transistor\nV1 in 0 2\nR1 in d 100\nVG g 0 DC {gate} AC 1\n{device} {local}\n.model amp {model} {reference})\n.options {global}\n.tran 1n 5n\n.end"
            )
        };
        let explicit = build("TEMP=27 TNOM=27", "TEMP=47", "TREF=17");
        let expected = compile(&explicit)?
            .dc_nodal_voltages()?
            .into_iter()
            .find(|v| v.node == "d")
            .unwrap()
            .volts;
        let gain = compile(&explicit)?
            .ac_nodal_voltages(500.)?
            .into_iter()
            .find(|v| v.node == "d")
            .unwrap()
            .magnitude;
        for deck in [
            build("TEMP=47 TNOM=17", "", ""),
            build("TEMP=37 TNOM=17", "DTEMP=10", ""),
            build("TEMP=57 TNOM=7", "TEMP=47 DTEMP=25", "TNOM=17"),
        ] {
            let bias = compile(&deck)?.dc_nodal_voltages()?;
            near(
                bias.iter().find(|v| v.node == "d").unwrap().volts,
                expected,
                1e-11,
            );
            let ac = compile(&deck)?.ac_nodal_voltages(500.)?;
            near(
                ac.iter().find(|v| v.node == "d").unwrap().magnitude,
                gain,
                1e-11,
            );
            let TransientRun::Results(data) = compile(&deck)?.transient(None)? else {
                panic!()
            };
            for voltage in data.column("V(d)").unwrap() {
                near(voltage, expected, 1e-8);
            }
        }
    }
    Ok(())
}
