//! Follow deck-local convergence limits through every edited analysis.
use tiara_simulation::editable_netlist::{
    AcTransfer, DcTransfer, Diagnostic, TransientRun, compile,
};

const K: f64 = 1.380_649e-23;
const Q: f64 = 1.602_176_634e-19;
const VT: f64 = K * 300.15 / Q;
const PARTS: &str = "I1 0 out DC 1u AC 1\nR1 out 0 1k\nD1 out 0 pn\n.model pn D(IS=1u XTI=0 EG=0)";
const LOOSE: &str = "VNTOL=1m ABSTOL=2n RELTOL=1n";
const TIGHT: &str = "VNTOL=1p ABSTOL=1f RELTOL=1n";

fn deck(options: &str, command: &str) -> String {
    format!("Bias\n{PARTS}\n.options GMIN=0 {options}\n{command}\n.end")
}

fn bias(text: &str) -> Result<f64, Diagnostic> {
    Ok(compile(text)?
        .dc_nodal_voltages()?
        .into_iter()
        .find(|v| v.node == "out")
        .map_or(f64::NAN, |v| v.volts))
}

fn residual(v: f64) -> f64 {
    1e-6_f64.mul_add((v / VT).exp_m1(), v / 1000.) - 1e-6
}

fn tangent() -> f64 {
    1e-6 / (1e-3 + 1e-6 / VT)
}

fn near(value: f64, expected: f64) {
    assert!(
        (value / expected - 1.).abs() < 1e-11,
        "{value:e} expected {expected:e}"
    );
}

#[test]
fn independent_limits_choose_whether_to_accept_the_zero_bias_tangent() -> Result<(), Diagnostic> {
    // I(R) + I(D) = 1 µA. The first estimate misses by about 0.7 nA.
    let first = tangent();
    assert!((0.6e-9..0.8e-9).contains(&residual(first)));
    for options in [LOOSE, "vntol=1m\n+ abstol=1f reltol=30m"] {
        near(bias(&deck(options, ".op"))?, first);
        let before = format!("Bias\n.options GMIN=0\n.options {options}\n{PARTS}\n.op\n.end");
        near(bias(&before)?, first);
    }
    for options in [
        "",
        TIGHT,
        "VNTOL=1m ABSTOL=1f",
        "VNTOL=10u ABSTOL=2n",
        "VNTOL=1m RELTOL=1m",
    ] {
        let v = bias(&deck(options, ".op"))?;
        assert!(
            residual(v).abs() < 1e-13 && (v - first).abs() > 1e-7,
            "{options}: {v:e}"
        );
    }
    near(bias(&deck(LOOSE, ".op"))?, first);
    Ok(())
}

#[test]
fn source_temperature_and_model_sweeps_carry_limits_into_each_rebuild() -> Result<(), Diagnostic> {
    // IS is independent of temperature here. Every first estimate stays
    // inside both limits, so the zero-bias differential conductance is IS/VT.
    let thermal = |t: f64| K * (t + 273.15) / Q;
    for (axis, points) in [
        (
            "I1 LIST 1u 500n 250n",
            [1e-6, 5e-7, 2.5e-7].map(|i| (i, 1e-6, VT)),
        ),
        (
            "TEMP LIST 27 30 40",
            [27., 30., 40.].map(|t| (1e-6, 1e-6, thermal(t))),
        ),
        (
            "D pn(IS) LIST 1u 500n 250n",
            [1e-6, 5e-7, 2.5e-7].map(|is| (1e-6, is, VT)),
        ),
    ] {
        let DcTransfer::Results(data) =
            compile(&deck(LOOSE, &format!(".dc {axis}")))?.dc_transfer(None)?
        else {
            panic!()
        };
        let output = data.column("V(out)").unwrap();
        assert_eq!(output.len(), points.len());
        for (v, (drive, saturation, scale)) in output.into_iter().zip(points) {
            near(v, drive / (1e-3 + saturation / scale));
        }
    }
    Ok(())
}

#[test]
fn ac_and_noise_linearize_at_the_requested_bias() -> Result<(), Diagnostic> {
    for options in [LOOSE, TIGHT] {
        let text = deck(options, ".ac LIN 2 10 100\n.noise V(out) I1 LIN 2 10 100");
        let v = bias(&text)?;
        let carriers = (v / VT).exp();
        let impedance = 1. / (1e-3 + 1e-6 * carriers / VT);
        let shot = 2. * Q * 1e-6 * (carriers + 1.);
        let thermal = 4. * K * 300.15 / 1000.;
        let ac = compile(&text)?.ac_nodal_voltages(10.)?;
        near(ac[0].magnitude, impedance);
        let AcTransfer::Results { voltages, .. } = compile(&text)?.ac_transfer(None)? else {
            panic!()
        };
        for row in voltages.table.rows {
            near(row[1], impedance);
        }
        for row in compile(&text)?.noise()?.rows {
            near(row[4].unwrap(), impedance);
            near(row[1].unwrap(), impedance * (shot + thermal).sqrt());
        }
    }
    Ok(())
}

#[test]
fn transient_bias_and_steps_use_the_same_limits() -> Result<(), Diagnostic> {
    for options in [LOOSE, TIGHT] {
        let text = deck(options, ".tran 1u 4u");
        let expected = bias(&text)?;
        let TransientRun::Results(data) = compile(&text)?.transient(None)? else {
            panic!()
        };
        assert_eq!(data.rows.len(), 5);
        for row in data.rows {
            near(row[1], expected);
        }
    }
    Ok(())
}

#[test]
fn linear_transient_grid_and_waveform_are_unchanged() -> Result<(), Diagnostic> {
    let run = |options: &str| -> Result<_, Diagnostic> {
        let text = format!(
            "Linear\nR1 out 0 1k\nC1 out 0 1n IC=1\n{options}\n.tran 1u 10u 0 100n UIC\n.end"
        );
        let TransientRun::Results(data) = compile(&text)?.transient(None)? else {
            panic!()
        };
        Ok(data.rows)
    };
    assert_eq!(run("")?, run(&format!(".options {LOOSE}"))?);
    Ok(())
}

#[test]
fn rejected_options_select_the_original_utf8_tokens() {
    for name in ["ABSTOL", "VNTOL", "RELTOL"] {
        for token in ["0", "-1n", "1e999", "NaN", ""] {
            let assignment = if token.is_empty() {
                name.into()
            } else {
                format!("{name}={token}")
            };
            let text = format!("µ\nR1 out 0 1k\n.options TEMP=27\n+ {assignment}\n.end");
            let error = compile(&text).unwrap_err();
            assert!(error.message.contains(name));
            assert_eq!(
                &text[error.bytes],
                if token.is_empty() { name } else { token }
            );
        }
        let lower = name.to_ascii_lowercase();
        let text = deck(&format!("{name}=1m\n.options {lower}=1m"), ".op");
        let error = compile(&text).unwrap_err();
        assert_eq!(&text[error.bytes], lower);
    }
    for token in ["1", "2"] {
        let text = deck(&format!("RELTOL={token}"), ".op");
        assert_eq!(&text[compile(&text).unwrap_err().bytes], token);
    }
}

#[test]
fn unattainable_precision_reports_the_device_and_never_relaxes_the_limits() -> Result<(), Diagnostic>
{
    // Exact agreement between two floating-point evaluations can occur at
    // individual biases. Probe several points away from zero current.
    let mut failures = 0;
    for voltage in [0.1, 0.45, 0.55, 0.6, 0.7] {
        let text = format!(
            "µ\nV1 in 0 {voltage}\nR1 in out 1k\nD1 out 0 pn\n.model pn D(IS=1p)\n.options GMIN=0 RELTOL=1e-30 VNTOL=1e-30 ABSTOL=1e-30\n.op\n.end"
        );
        let relaxed = text.replace("1e-30", "1e-12");
        let v = bias(&relaxed)?;
        let diode = 1e-12 * (v / VT).exp_m1();
        assert!((diode - (voltage - v) / 1000.).abs() < 1e-12);
        if let Err(error) = bias(&text) {
            assert_eq!(&text[error.bytes], "D1");
            assert!(error.message.contains("did not converge"));
            failures += 1;
        }
    }
    assert!(failures > 0);
    Ok(())
}

// The sum of the junction and load currents increases strictly with voltage.
// At the two ends of the interval [0, supply] it has opposite signs.
fn check_diode_load(
    temp: f64,
    supply: f64,
    shunt: f64,
    saturation: f64,
    resistance: f64,
) -> Result<(), Diagnostic> {
    let thermal = K * (temp + 273.15) / Q;
    let diode = |x: f64| saturation.mul_add((x / thermal).exp_m1(), shunt * x);
    let load = |x: f64| (supply - x) / resistance;
    let (mut low, mut high) = (supply.min(0.), supply.max(0.));
    for _ in 0..80 {
        let mid = low.midpoint(high);
        if diode(mid) > load(mid) {
            high = mid;
        } else {
            low = mid;
        }
    }
    let root = low.midpoint(high);
    for (relative, current, voltage) in [
        (1e-3_f64, 1e-9, 1e-3),
        (1e-6, 1e-12, 1e-5),
        (1e-10, 1e-13, 1e-12),
    ] {
        let text = format!(
            "Diode\nV1 in 0 {supply}\nR1 in out {resistance}\nD1 out 0 pn\n.model pn D(IS={saturation})\n.options TEMP={temp} TNOM={temp} GMIN={shunt}\n+ RELTOL={relative} VNTOL={voltage} ABSTOL={current}\n.op\n.end"
        );
        let v = bias(&text)?;
        let error = (diode(v) - load(v)).abs();
        let limit = relative.mul_add(diode(v).abs().max(load(v).abs()), current);
        assert!(
            error <= limit,
            "{text}\ncurrent imbalance {error:e} > {limit:e}"
        );
        // The residual slope is at least 1/R. For this monotonic circuit
        // a current error of e therefore bounds the voltage error by R*e.
        let roundoff = 8. * f64::EPSILON * supply.abs();
        assert!(
            (v - root).abs() <= resistance.mul_add(limit, roundoff),
            "{text}\n{v:e} V versus {root:e} V"
        );
    }
    Ok(())
}

#[test]
fn diode_current_balance_and_bisection_agree_across_bias_and_temperature() -> Result<(), Diagnostic>
{
    for temp in [-20., 27., 85.] {
        for supply in [-1., 0.2, 0.5, 1.5, 5.] {
            for shunt in [0., 1e-6] {
                for saturation in [1e-14, 1e-12, 1e-9, 1e-6] {
                    for resistance in [100., 1e3, 1e4, 1e5] {
                        check_diode_load(temp, supply, shunt, saturation, resistance)?;
                    }
                }
            }
        }
    }
    Ok(())
}
