use super::*;
use std::f64::consts::TAU;
use tiara_circuit::spice_netlist::Netlist;
use tiara_simulation::instrument::{CircuitId, ImpedanceError, InstrumentId};

const CIRCUIT: CircuitId = CircuitId(7);

fn meter(instance: u64, node: &str) -> Result<Meter, String> {
    let channel = ChannelId {
        instrument: InstrumentId {
            circuit: CIRCUIT,
            instance,
        },
        channel: 0,
    };
    Ok(Meter::new(CIRCUIT.connect(
        channel,
        Port::Terminals([Some(node.into()), Some("0".into())]),
    )?)?)
}

fn solve(
    tests: &[ImpedanceTest],
    cards: &[&str],
) -> Result<BTreeMap<ChannelId, PortImpedance>, ImpedanceError> {
    CIRCUIT.test_impedances(tests, |_| {
        Ok(Netlist {
            lines: cards.iter().map(|line| (*line).to_owned()).collect(),
            ..Netlist::default()
        })
    })
}

#[test]
fn series_networks_preserve_signed_phase_and_magnitude() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    for frequency_hz in [120.0, 10_000.0] {
        device.configure(Settings::Impedance { frequency_hz })?;
        let test = device.request();
        let omega = TAU * frequency_hz;
        for (cards, x) in [
            (vec!["R1 a 0 220"], 0.0),
            (vec!["R1 a b 220", "C1 b 0 1u"], -1.0 / (omega * 1e-6)),
            (vec!["R1 a b 220", "L1 b 0 10m"], omega * 0.01),
        ] {
            let results =
                solve(std::slice::from_ref(&test), &cards).map_err(|why| format!("{why:?}"))?;
            let Reading::Impedance {
                frequency_hz: hz,
                ohms,
            } = device.measurement(&test, &results)?
            else {
                return Err("Missing AC reading".into());
            };
            for (actual, expected) in [
                (hz, frequency_hz),
                (ohms.real, 220.0),
                (ohms.imaginary, x),
                (ohms.magnitude, x.hypot(220.0)),
                (ohms.phase, x.atan2(220.0).to_degrees()),
            ] {
                assert!((actual - expected).abs() < 1e-8, "{actual} != {expected}");
            }
        }
    }
    Ok(())
}

#[test]
fn independent_channels_distinguish_dc_open_and_short() -> Result<(), String> {
    let mut dc = meter(1, "a")?;
    let open = meter(2, "isolated")?;
    let short = meter(3, "0")?;
    dc.configure(Settings::Resistance {})?;
    let tests = [dc.request(), open.request(), short.request()];
    let results = solve(&tests, &["R1 a 0 1k"]).map_err(|why| format!("{why:?}"))?;
    assert_eq!(
        dc.measurement(&tests[0], &results)?,
        Reading::Resistance(1000.0)
    );
    assert_eq!(open.measurement(&tests[1], &results)?, Reading::Open);
    assert_eq!(short.measurement(&tests[2], &results)?, Reading::Short);
    assert_eq!(open.settings(), Settings::default());
    assert!(open.measurement(&tests[0], &results).is_err());
    assert!(dc.measurement(&tests[0], &BTreeMap::new()).is_err());
    dc.configure(Settings::default())?;
    assert!(dc.measurement(&tests[0], &results).is_err());
    Ok(())
}

#[test]
fn invalid_controls_and_unavailable_excitation_are_explicit() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    for frequency_hz in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(
            device
                .configure(Settings::Impedance { frequency_hz })
                .is_err()
        );
    }
    assert_eq!(device.settings(), Settings::default());
    for setting in [Settings::Resistance {}, Settings::default()] {
        let json = serde_json::to_value(setting).map_err(|e| e.to_string())?;
        assert_eq!(
            serde_json::from_value::<Settings>(json).map_err(|e| e.to_string())?,
            setting
        );
    }
    assert!(
        serde_json::from_str::<Settings>(r#"{"mode":"resistance","frequencyHz":100}"#).is_err()
    );
    let tests = [device.request()];
    assert!(matches!(
        CIRCUIT.test_impedances(&tests, |_| Err("No excitation".into())),
        Err(ImpedanceError::Deck(_))
    ));
    for card in ["D1 a 0 D", "V1 a 0 2"] {
        assert!(matches!(
            solve(&tests, &[card]),
            Err(ImpedanceError::Network(_))
        ));
    }
    let mut results = solve(&tests, &["C1 a 0 1u"]).map_err(|why| format!("{why:?}"))?;
    device.configure(Settings::Resistance {})?;
    assert!(device.measurement(&device.request(), &results).is_err());
    device.configure(Settings::default())?;
    if let Some(PortImpedance::Finite { impedance, .. }) = results.values_mut().next() {
        impedance.magnitude = f64::NAN;
    }
    assert!(device.measurement(&tests[0], &results).is_err());
    Ok(())
}
