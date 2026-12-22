use super::*;
use std::f64::consts::TAU;
use tiara_simulation::instrument::{ChannelId, CircuitId, InstrumentId};

fn analyzer(instance: u64, terminals: [&str; 2], parameter: Parameter) -> Result<Analyzer, String> {
    let circuit = CircuitId(3);
    let instrument = InstrumentId { circuit, instance };
    let bind = |channel, node: &str| {
        circuit.connect(
            ChannelId {
                instrument,
                channel,
            },
            Port::Terminals([Some(node.into()), Some("0".into())]),
        )
    };
    let mut device = Analyzer::new([bind(1, terminals[0])?, bind(2, terminals[1])?])?;
    device.configure(Settings {
        points: 11,
        parameter,
        ..Settings::default()
    })?;
    Ok(device)
}

fn deck(lines: &[&str]) -> Netlist {
    Netlist {
        lines: lines.iter().map(|line| (*line).into()).collect(),
        ..Netlist::default()
    }
}

fn close(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-8, "{got} vs {want}");
}

#[test]
fn open_short_match_and_through_have_known_reflection_and_transmission() -> Result<(), String> {
    for (terminals, parameter, lines, value) in [
        (["a", "b"], Parameter::S11, vec![], 1.0),
        (["0", "b"], Parameter::S11, vec![], -1.0),
        (["a", "b"], Parameter::S11, vec!["R1 a 0 50"], 0.0),
        (["a", "a"], Parameter::S21, vec![], 1.0),
        (["a", "a"], Parameter::S12, vec![], 1.0),
        (["a", "a"], Parameter::S22, vec![], 0.0),
    ] {
        let mut device = analyzer(1, terminals, parameter)?;
        device.sweep(&deck(&lines))?;
        for point in &device.trace().ok_or("no trace")?.points {
            close(point.real, value);
            close(point.imaginary, 0.0);
        }
        if value == 0.0 {
            assert!(device.calibrate().is_err());
        }
    }
    Ok(())
}

#[test]
fn passive_rc_matches_terminated_gain_phase_and_reflections() -> Result<(), String> {
    let network = deck(&["R1 a b 100", "C1 b 0 1u"]);
    for parameter in [
        Parameter::S21,
        Parameter::S12,
        Parameter::S11,
        Parameter::S22,
        Parameter::Transfer,
    ] {
        let mut device = analyzer(1, ["a", "b"], parameter)?;
        device.sweep(&network)?;
        for p in &device.trace().ok_or("no RC trace")?.points {
            let yc = Complex64::new(0.0, TAU * p.frequency_hz * 1e-6);
            let z = (yc + 1.0 / 50.0).inv();
            let expected = match parameter {
                Parameter::S21 | Parameter::S12 => 2.0 * z / (150.0 + z),
                Parameter::S11 => (50.0 + z) / (150.0 + z),
                Parameter::S22 => {
                    let equivalent = (yc + 1.0 / 150.0).inv();
                    (equivalent - 50.0) / (equivalent + 50.0)
                }
                Parameter::Transfer => z / (100.0 + z),
            };
            close(p.db.ok_or("no dB")?, 20.0 * expected.norm().log10());
            close(
                p.phase_degrees.ok_or("no phase")?,
                expected.arg().to_degrees(),
            );
        }
    }
    Ok(())
}

#[test]
fn response_calibration_is_local_and_changes_with_the_sweep() -> Result<(), String> {
    let mut device = analyzer(1, ["a", "b"], Parameter::S21)?;
    let other = analyzer(2, ["a", "b"], Parameter::S21)?;
    device.sweep(&deck(&["R1 a b 100"]))?;
    device.calibrate()?;
    device.sweep(&deck(&["R1 a b 300"]))?;
    close(
        device.trace().ok_or("missing")?.points[0].real,
        200.0 / 400.0,
    );
    assert!(other.trace().is_none());
    assert!(device.reconnect(other.connections().clone()).is_err());
    let saved = device.trace().cloned();
    assert!(device.sweep(&deck(&["V1 a 0 1"])).is_err());
    assert!(
        device
            .configure(Settings {
                points: 1,
                ..Settings::default()
            })
            .is_err()
    );
    assert_eq!(device.trace(), saved.as_ref());
    device.reset();
    device.sweep(&deck(&["R1 a b 300"]))?;
    close(
        device.trace().ok_or("missing")?.points[0].real,
        100.0 / 400.0,
    );
    let json = serde_json::to_value(device.settings()).map_err(|why| why.to_string())?;
    assert_eq!(json["parameter"], "s21");
    let mut short = analyzer(3, ["0", "b"], Parameter::Transfer)?;
    assert!(short.sweep(&Netlist::default()).is_err());
    Ok(())
}
