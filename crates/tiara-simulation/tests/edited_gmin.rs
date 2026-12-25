//! Independent checks of a numerical shunt across each intrinsic pn junction.
use tiara_simulation::editable_netlist::{DcTransfer, Diagnostic, TransientRun, compile};

const K: f64 = 1.380_649e-23;
const Q: f64 = 1.602_176_634e-19;
const VT: f64 = K * 300.15 / Q;

fn near(value: f64, expected: f64) {
    assert!(
        (value / expected - 1.).abs() < 1e-9,
        "{value:e} expected {expected:e}"
    );
}

fn bias(text: &str) -> Result<f64, Diagnostic> {
    Ok(compile(text)?
        .dc_nodal_voltages()?
        .into_iter()
        .find(|v| v.node == "out")
        .map_or(f64::NAN, |v| v.volts))
}

#[test]
fn series_resistance_precedes_the_shunt_in_dc_ac_and_time() -> Result<(), Diagnostic> {
    // At -1 V or below, exp(V/VT) is smaller than machine epsilon.
    for (card, shunt) in [
        ("", 1e-12),
        (".OPTIONS GMIN=0", 0.),
        (".options gMiN = 1u", 1e-6),
    ] {
        let deck = format!(
            "Reverse bias\nV1 in 0 DC 2 AC 1\nR1 in out 900k\nD1 0 out rev\n.model rev D(IS=1p RS=100k)\n{card}\n.tran 1n 4n\n.end"
        );
        let junction = 1e6_f64.mul_add(-1e-12, 2.) / 1e6_f64.mul_add(shunt, 1.);
        let expected = 0.9_f64.mul_add(junction, 0.2);
        near(bias(&deck)?, expected);
        let gain = 1e5_f64.mul_add(shunt, 1.) / 1e6_f64.mul_add(shunt, 1.);
        let ac = compile(&deck)?.ac_nodal_voltages(1e3)?;
        near(ac.iter().find(|v| v.node == "out").unwrap().magnitude, gain);
        let TransientRun::Results(table) = compile(&deck)?.transient(None)? else {
            panic!()
        };
        let output = table.column("V(out)").unwrap();
        assert!(output.len() >= 4);
        for v in output {
            near(v, expected);
        }
    }
    Ok(())
}

#[test]
fn model_and_temperature_sweeps_rebuild_with_the_same_conductance() -> Result<(), Diagnostic> {
    for axis in ["D rev(IS) LIST 1n 2n 3n", "TEMP LIST -20 27 80"] {
        let deck = format!(
            "Sweep\nV1 in 0 3\nR1 in out 1MEG\nD1 0 out rev\n.model rev D(IS=1n XTI=0 EG=0)\n.options TEMP=30\n+ GMIN=1u\n.dc {axis}\n.end"
        );
        let DcTransfer::Results(table) = compile(&deck)?.dc_transfer(None)? else {
            panic!()
        };
        let values = table.column("V(out)").unwrap();
        assert_eq!(values.len(), 3);
        for (row, v) in table.rows.iter().zip(values) {
            let is = if axis.starts_with('D') { row[0] } else { 1e-9 };
            near(v, (-1e6_f64).mul_add(is, 3.) / 2.);
        }
    }
    Ok(())
}

#[test]
fn equilibrium_noise_excludes_shunt_power_but_uses_loaded_impedance() -> Result<(), Diagnostic> {
    // At zero bias the physical diode differential conductance is IS/VT.
    let physical = 1e-6 + 1e-9 / VT;
    let density = (4. * K * 300.15 * physical).sqrt();
    for g in [0., 1e-6, 1e-4] {
        let deck = format!(
            "Noise\nI1 0 out DC 0 AC 1\nR1 out 0 1MEG\nD1 out 0 rev\n.model rev D(IS=1n)\n.options GMIN={g}\n.noise V(out) I1 LIN 1 50 50\n.end"
        );
        let run = compile(&deck)?.noise()?;
        let row = &run.rows[0];
        near(row[4].unwrap(), 1. / (physical + g));
        near(row[1].unwrap(), density / (physical + g));
        near(row[2].unwrap(), density);
    }
    Ok(())
}

#[test]
fn each_transistor_shunts_two_junctions_even_for_a_multiplied_instance() -> Result<(), Diagnostic> {
    for (part, model) in [
        ("Q1 0 out 0 dev M=4", "NPN(IS=1f BF=100 BR=1)"),
        ("J1 0 out 0 dev M=4", "NJF(IS=1f)"),
        ("M1 0 0 0 out dev M=4", "NMOS(LEVEL=1 IS=1f)"),
    ] {
        // Both reverse-biased junctions terminate at ground. The constant reverse leakage
        // is the same at both biases, so only the divider ratio changes.
        let deck = format!(
            "Two junctions\nV1 in 0 -3\nR1 in out 1MEG\n{part}\n.model dev {model}\n.options GMIN=0\n.end"
        );
        let open = bias(&deck)?;
        assert!(open < -2.99);
        near(bias(&deck.replace("GMIN=0", "GMIN=1u"))?, open / 3.);
    }
    Ok(())
}

#[test]
fn invalid_shunts_identify_the_token_and_linear_decks_have_no_added_paths() -> Result<(), Diagnostic>
{
    for (setting, bad) in [
        ("GMIN=-1p", "-1p"),
        ("GMIN", "GMIN"),
        ("GMIN=1e999", "1e999"),
        ("GMIN=NaN", "NaN"),
        ("GMIN=0\n+ gmin=0", "gmin"),
        ("GMIN=0\n.options GmIn=1p", "GmIn"),
    ] {
        let deck = format!("µ\nR1 out 0 1k\n.options {setting}\n.end");
        let problem = compile(&deck).unwrap_err();
        assert_eq!(&deck[problem.bytes], bad);
        assert!(problem.message.contains("GMIN"));
    }
    let deck = "Linear\nI1 0 out 1m\nR1 out 0 1k\n.options GMIN=1\n.end";
    near(bias(deck)?, 1.);
    Ok(())
}

// Solve the scalar diode equation independently of the circuit's Newton step.
// RS is behind the output tap. Transit time multiplies the transport slope only.
fn verify_diode(
    temp: f64,
    supply: f64,
    gmin: f64,
    series: f64,
    load: f64,
) -> Result<(), Diagnostic> {
    let deck = format!(
        "Diode\nV1 in 0 DC {supply} AC 1\nR1 in out {load}\nD1 out 0 pn\n.model pn D(IS=1p RS={series} TT=10n)\n.options TEMP={temp} TNOM={temp} GMIN={gmin}\n.noise V(out) V1 LIN 1 1MEG 1MEG\n.end"
    );
    let thermal = K * (temp + 273.15);
    let scale = thermal / Q;
    let total = series + load;
    let residual = |v: f64| {
        let injection = 1e-12 * (v / scale).exp_m1();
        gmin.mul_add(v, injection) - (supply - v) / total
    };
    let (mut low, mut high) = (-3_f64, 3_f64);
    for _ in 0..110 {
        let mid = low.midpoint(high);
        if residual(mid) > 0. {
            high = mid;
        } else {
            low = mid;
        }
    }
    let voltage = low.midpoint(high);
    let expected = supply.mul_add(series, voltage * load) / total;
    let output = bias(&deck)?;
    assert!((output - expected).abs() < 1e-12, "{deck}");
    let recovered = (-series).mul_add((supply - output) / load, output);
    assert!(residual(recovered).abs() < 1e-12, "{deck}");

    let carriers = (voltage / scale).exp();
    let slope = 1e-12 * carriers / scale;
    let conductance = slope + gmin;
    let susceptance = std::f64::consts::TAU * 1e6 * 1e-8 * slope;
    let divider = |r: f64| r.mul_add(conductance, 1.).hypot(r * susceptance);
    let transfer = divider(series) / divider(total);
    let ac = compile(&deck)?.ac_nodal_voltages(1e6)?;
    let measured = ac
        .into_iter()
        .find(|node| node.node == "out")
        .map_or(f64::NAN, |v| v.magnitude);
    assert!((measured - transfer).abs() < 1e-12, "{deck}");

    // Refer the series resistor to the intrinsic junction as a current
    // source. The external resistor contributes its own voltage noise.
    let shot = 2. * Q * 1e-12 * (carriers + 1.);
    let internal = 4. * thermal * series * conductance.hypot(susceptance).powi(2);
    let external = 4. * thermal * load * transfer.powi(2);
    let power = (load / divider(total))
        .powi(2)
        .mul_add(shot + internal, external);
    let noise = compile(&deck)?.noise()?.rows[0][1].unwrap_or(f64::NAN);
    assert!((noise / power.sqrt() - 1.).abs() < 1e-10, "{deck}");
    Ok(())
}

#[test]
fn diode_bias_admittance_and_noise_follow_independent_junction_equations() -> Result<(), Diagnostic>
{
    for temp in [-20., 27., 85.] {
        for supply in [-2., -0.1, 0., 0.15, 0.5, 2.] {
            for gmin in [0., 1e-12, 1e-8, 1e-6, 1e-4] {
                for series in [0., 10., 1e3, 1e5] {
                    for load in [100., 1e3, 1e5, 1e6] {
                        verify_diode(temp, supply, gmin, series, load)?;
                    }
                }
            }
        }
    }
    Ok(())
}
