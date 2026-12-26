use super::*;
mod acquisition;
mod counter;
mod passive;
use std::f64::consts::{SQRT_2, TAU};
use tiara_circuit::spice_netlist::Netlist;
use tiara_simulation::instrument::{
    Acquisition, ChannelId, CircuitId, Clock, DcCircuit, InstrumentId, Sample,
};

const CIRCUIT: CircuitId = CircuitId(13);

fn port(instance: u64, terminals: Port) -> Result<Connection, String> {
    let instrument = InstrumentId {
        circuit: CIRCUIT,
        instance,
    };
    CIRCUIT.connect(
        ChannelId {
            instrument,
            channel: 1,
        },
        terminals,
    )
}

fn leads(hi: &str, lo: &str) -> Port {
    Port::Terminals([Some(hi.into()), Some(lo.into())])
}

fn deck(lines: &[&str]) -> Netlist {
    Netlist {
        lines: lines.iter().map(|line| (*line).into()).collect(),
        ..Netlist::default()
    }
}

fn value(reading: Reading, expected: f64, expected_unit: Unit) {
    let Reading::Value { value, unit } = reading else {
        panic!("Expected value, got {reading:?}")
    };
    assert_eq!(unit, expected_unit);
    assert!(
        (value - expected).abs() <= 1e-10 * expected.abs().max(1e-15),
        "{value} vs {expected}"
    );
}

#[test]
fn independent_floating_divider_probes_load_only_their_own_terminals() -> Result<(), String> {
    let mut positive = Meter::new(port(1, leads("mid", "ref"))?, Settings::default())?;
    let mut inverted = Meter::new(port(2, leads("ref", "mid"))?, Settings::default())?;
    let mut zero = Meter::new(port(3, leads("ref", "ref"))?, Settings::default())?;
    let netlist = deck(&[
        "Vref ref 0 15",
        "V1 hi ref 8",
        "Rhi hi mid 4meg",
        "Rlo mid ref 2meg",
    ]);
    let mut circuit = DcCircuit::new(CIRCUIT, netlist.clone());
    let point = circuit.apply(&[])?.point()?;
    let unloaded = 8.0 * 2.0 / (4.0 + 2.0);
    value(positive.update_point(0, &point)?, unloaded, Unit::Volts);
    value(inverted.update_point(0, &point)?, -unloaded, Unit::Volts);
    value(zero.update_point(0, &point)?, 0.0, Unit::Volts);
    positive.set_hold(true);
    let mut acquisition = Acquisition::new(CIRCUIT, netlist, None)?;
    let drives = [positive.input_load(), inverted.input_load()]
        .into_iter()
        .flatten()
        .collect();
    let reply = acquisition.prepare(1, drives, vec![]).execute();
    let frames = acquisition.finish_batch(reply)?;
    let lower = (1.0 / 2e6_f64 + 2.0 / 10e6).recip();
    let loaded = 8.0 * lower / (4e6 + lower);
    value(positive.update(&frames)?, unloaded, Unit::Volts);
    value(inverted.update(&frames)?, -loaded, Unit::Volts);
    assert!(!inverted.is_held());
    positive.set_hold(false);
    value(positive.reading(), loaded, Unit::Volts);
    Ok(())
}

#[test]
fn ac_rejects_dc_bias_on_voltage_and_series_current() -> Result<(), String> {
    let mut volt = Meter::new(
        port(1, leads("a", "0"))?,
        Settings {
            mode: Mode::AcVolts,
            ..Settings::default()
        },
    )?;
    let mut amp = Meter::new(
        port(2, Port::Branch("Vsense".into()))?,
        Settings {
            mode: Mode::AcAmperes,
            ..Settings::default()
        },
    )?;
    assert_eq!(
        volt.input_load().map(|d| d.element),
        Some(DcElement::Ohms(1e6))
    );
    assert!(amp.input_load().is_none());
    let mut clock = Clock::new(CIRCUIT);
    let frames = (0..128_u32)
        .map(|i| {
            let sine = (TAU * f64::from(i) / 128.0).sin();
            clock.capture(
                u64::from(i) * 50,
                [
                    (volt.connection(), Sample::Volts(sine.mul_add(3.0, 70.0))),
                    (amp.connection(), Sample::Amperes(sine.mul_add(2e-6, -1e-3))),
                ],
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    assert!(volt.update(&frames[..1]).is_err());
    value(volt.update(&frames)?, 3.0 / SQRT_2, Unit::Volts);
    value(amp.update(&frames)?, 2e-6 / SQRT_2, Unit::Amperes);
    amp.set_hold(true);
    amp.configure(Settings {
        mode: Mode::DcAmperes,
        ..Settings::default()
    })?;
    assert!(!amp.is_held());
    assert!(amp.update(&frames).is_err());
    amp.reset();
    value(amp.update(&frames)?, -1e-3, Unit::Amperes);
    let mut circuit = DcCircuit::new(CIRCUIT, deck(&["V1 a 0 5", "Vsense a b 0", "R1 b 0 2k"]));
    value(
        amp.update_point(7000, &circuit.apply(&[])?.point()?)?,
        5.0 / 2000.0,
        Unit::Amperes,
    );
    Ok(())
}

#[test]
fn resistance_uses_only_valid_isolated_dc_tests() -> Result<(), String> {
    let settings = Settings {
        mode: Mode::Resistance,
        ..Settings::default()
    };
    let mut meter = Meter::new(port(1, leads("a", "0"))?, settings)?;
    let mut open = Meter::new(port(2, leads("isolated", "0"))?, settings)?;
    let mut short = Meter::new(port(3, leads("0", "0"))?, settings)?;
    let tests = [meter.request()?, open.request()?, short.request()?];
    let results = CIRCUIT
        .test_impedances(&tests, |_| Ok(deck(&["R1 a b 120", "R2 b 0 220"])))
        .map_err(|why| format!("{why:?}"))?;
    value(
        meter.measurement(&tests[0], &results)?,
        120.0 + 220.0,
        Unit::Ohms,
    );
    assert_eq!(open.measurement(&tests[1], &results)?, Reading::Open);
    value(short.measurement(&tests[2], &results)?, 0.0, Unit::Ohms);
    assert!(meter.measurement(&tests[1], &results).is_err());
    assert!(
        CIRCUIT
            .test_impedances(&tests, |_| Ok(deck(&["V1 a 0 5"])))
            .is_err()
    );
    meter.configure(Settings::default())?;
    assert!(meter.request().is_err());
    assert!(meter.measurement(&tests[0], &results).is_err());
    Ok(())
}

#[test]
fn open_inputs_and_wrong_bindings_are_distinct_from_zero() -> Result<(), String> {
    let mut meter = Meter::new(
        port(1, Port::Terminals([None, Some("0".into())]))?,
        Settings::default(),
    )?;
    assert_eq!(meter.update(&[])?, Reading::Open);
    assert!(meter.input_load().is_none());
    assert!(
        meter
            .configure(Settings {
                mode: Mode::DcAmperes,
                ..Settings::default()
            })
            .is_err()
    );
    assert_eq!(meter.settings(), Settings::default());
    assert!(
        Meter::new(
            port(2, Port::Branch("V1".into()))?,
            Settings {
                mode: Mode::Resistance,
                ..Settings::default()
            }
        )
        .is_err()
    );
    assert!(serde_json::from_str::<Settings>(r#"{"mode":"acVolts","range":5}"#).is_err());
    Ok(())
}

#[test]
fn independent_si_values_hold_and_failed_batches_are_atomic() -> Result<(), String> {
    let mut first = Meter::new(port(1, leads("a", "0"))?, Settings::default())?;
    let mut second = Meter::new(port(2, leads("b", "0"))?, Settings::default())?;
    let mut clock = Clock::new(CIRCUIT);
    for (tick, v) in (0..).zip([1e-24, -1e-3, 0.0, 1e30, f64::MAX]) {
        let frame = clock.capture(
            tick,
            [
                (first.connection(), Sample::Volts(v)),
                (second.connection(), Sample::Volts(-4e-9)),
            ],
        )?;
        value(first.update(std::slice::from_ref(&frame))?, v, Unit::Volts);
        value(second.update(&[frame])?, -4e-9, Unit::Volts);
        second.set_hold(true);
    }
    let prior = first.reading();
    let mut frame = |tick| clock.capture(tick, [(first.connection(), Sample::Volts(1.0))]);
    let invalid = [frame(5)?, frame(6)?, frame(8)?];
    assert!(first.update(&invalid).is_err());
    assert_eq!(first.reading(), prior);
    value(first.update(&invalid[..2])?, 1.0, Unit::Volts);
    let wire = serde_json::to_value(second.reading()).map_err(|e| e.to_string())?;
    assert_eq!(wire["unit"], "V");
    assert_eq!(wire["type"], "value");
    assert!(second.is_held());
    Ok(())
}

#[test]
fn dc_high_impedance_matches_a_loaded_divider_and_preserves_hold() -> Result<(), String> {
    let source = deck(&["V1 hi 0 0.2", "Rhi hi mid 100meg", "Rlo mid 0 100meg"]);
    let mut circuit = DcCircuit::new(CIRCUIT, source);
    let mut meter = Meter::new(port(1, leads("mid", "0"))?, Settings::default())?;
    for (tick, band, ohms) in [
        (0, None, 10e6),
        (1, Some(HighImpedanceRange::Millivolts200), 20e9),
        (2, Some(HighImpedanceRange::Volts2), 20e9),
        (3, Some(HighImpedanceRange::Volts20), 10e6),
        (4, Some(HighImpedanceRange::Volts200), 10e6),
        (5, Some(HighImpedanceRange::Volts1000), 10e6),
    ] {
        meter.configure(Settings {
            dc_high_range: band,
            ..Settings::default()
        })?;
        let drives = meter.input_load().into_iter().collect::<Vec<_>>();
        let point = circuit.apply(&drives)?.point()?;
        let expected = 0.1 * ohms / (50e6 + ohms);
        value(meter.update_point(tick, &point)?, expected, Unit::Volts);
        meter.set_hold(true);
        assert!(meter.is_held());
        assert_eq!(
            meter.input_load().map(|d| d.element),
            Some(DcElement::Ohms(ohms))
        );
    }
    Ok(())
}

#[test]
fn high_impedance_preference_is_only_active_on_connected_realistic_dc_voltage() -> Result<(), String>
{
    let saved = r#"{"mode":"dcVolts","dcHighRange":"2V"}"#;
    let settings = serde_json::from_str::<Settings>(saved).map_err(|why| why.to_string())?;
    assert_eq!(
        serde_json::to_string(&settings).map_err(|why| why.to_string())?,
        saved
    );
    assert!(serde_json::from_str::<Settings>(r#"{"mode":"dcVolts","dcHighRange":"3V"}"#).is_err());
    let open = Meter::new(
        port(1, Port::Terminals([Some("a".into()), None]))?,
        settings,
    )?;
    assert!(open.input_load().is_none());
    let mut meter = Meter::new(port(2, leads("a", "0"))?, settings)?;
    meter.configure(Settings {
        ideal: true,
        ..settings
    })?;
    assert!(meter.input_load().is_none());
    meter.configure(Settings {
        mode: Mode::AcVolts,
        ..settings
    })?;
    assert_eq!(
        meter.input_load().map(|d| d.element),
        Some(DcElement::Ohms(1e6))
    );
    meter.configure(settings)?;
    assert_eq!(
        meter.input_load().map(|d| d.element),
        Some(DcElement::Ohms(20e9))
    );
    Ok(())
}

#[test]
fn statistics_track_completed_readings_only_and_ignore_invalid_and_held_samples()
-> Result<(), String> {
    let mut meter = Meter::new(port(1, leads("a", "0"))?, Settings::default())?;
    let independent = Meter::new(port(2, leads("a", "0"))?, Settings::default())?;
    for (tick, voltage) in [(0, -2.), (1, 4.), (2, 1.)] {
        let published = meter.publish(tick, voltage)?;
        assert_eq!(meter.reading(), published);
    }
    assert!(meter.publish(3, f64::NAN).is_err());
    meter.set_hold(true);
    meter.publish(4, 25.)?;
    meter.set_hold(false);
    meter.control_statistics(StatisticsControl::Pause);
    meter.publish(5, 15.)?;
    let stats = meter.statistics();
    assert_eq!(stats.count, 3);
    assert!((stats.average - 1.).abs() < 1e-14);
    assert!((stats.minimum + 2.).abs() < 1e-14);
    assert!((stats.maximum - 4.).abs() < 1e-14);
    assert_eq!(independent.statistics().count, 0);
    meter.control_statistics(StatisticsControl::Clear);
    assert!(meter.statistics().paused);
    assert_eq!(meter.statistics().count, 0);
    meter.control_statistics(StatisticsControl::Resume);
    meter.publish(6, f64::MAX)?;
    meter.publish(7, -f64::MAX)?;
    assert!(meter.statistics().average.abs() < f64::EPSILON);
    meter.configure(Settings {
        mode: Mode::AcVolts,
        ..Settings::default()
    })?;
    assert_eq!(meter.statistics().count, 0);
    Ok(())
}

#[test]
fn continuity_uses_the_passive_solution_at_one_milliamp() -> Result<(), String> {
    let settings = Settings {
        mode: Mode::Continuity,
        ..Settings::default()
    };
    let mut meter = Meter::new(port(1, leads("a", "0"))?, settings)?;
    let mut strict = Meter::new(
        port(2, leads("a", "0"))?,
        Settings {
            continuity_ohms: Some(9),
            ..settings
        },
    )?;
    for (resistance, connected) in [(9.0_f64, true), (10., true), (11., false)] {
        for device in [&mut meter, &mut strict] {
            let request = device.request()?;
            let results = CIRCUIT
                .test_impedances(std::slice::from_ref(&request), |_| {
                    Ok(deck(&[&format!("R1 a 0 {resistance}")]))
                })
                .map_err(|why| format!("{why:?}"))?;
            device.measurement(&request, &results)?;
            let verdict = device.continuity().ok_or("Missing continuity verdict")?;
            let limit = device.settings().continuity_ohms;
            assert_eq!(
                verdict.connected,
                if limit.is_some() {
                    resistance <= 9.
                } else {
                    connected
                }
            );
            assert!(resistance.mul_add(-1e-3, verdict.test_volts).abs() < 1e-12);
        }
    }
    for threshold in [0, 2001] {
        assert!(
            meter
                .configure(Settings {
                    continuity_ohms: Some(threshold),
                    ..settings
                })
                .is_err()
        );
    }
    let test = meter.request()?;
    assert!(
        CIRCUIT
            .test_impedances(std::slice::from_ref(&test), |_| Ok(deck(&["V1 a 0 1"])))
            .is_err()
    );
    let open = CIRCUIT
        .test_impedances(std::slice::from_ref(&test), |_| Ok(deck(&["R1 a b 9"])))
        .map_err(|why| format!("{why:?}"))?;
    assert_eq!(meter.measurement(&test, &open)?, Reading::Open);
    assert!(meter.continuity().is_none());
    Ok(())
}

#[test]
fn stable_capture_requires_four_new_samples_and_releases_independently() -> Result<(), String> {
    let settings = Settings {
        ideal: true,
        dc_high_range: Some(HighImpedanceRange::Volts2),
        reading_hold: Some(Tolerance::default()),
        ..Settings::default()
    };
    let mut meter = Meter::new(port(1, leads("a", "0"))?, settings)?;
    let other = Meter::new(port(2, leads("a", "0"))?, settings)?;
    assert_eq!(
        meter.input_load().map(|d| d.element),
        Some(DcElement::Ohms(10e6))
    );
    for (tick, v) in [(1, 2.), (2, -1.001), (3, -1.), (4, -1.)] {
        value(meter.publish(tick, v)?, v, Unit::Volts);
        value(meter.reading(), v, Unit::Volts);
        assert!(!meter.is_held());
    }
    meter.publish(5, -1.)?;
    assert!(meter.is_held());
    assert!(!other.is_held());
    meter.set_hold(false);
    for tick in 6..10 {
        meter.publish(tick, 0.)?;
        assert_eq!(meter.is_held(), tick == 9);
    }
    meter.configure(Settings {
        mode: Mode::AcVolts,
        ..settings
    })?;
    assert!(!meter.is_held());
    assert!(meter.input_load().is_none());
    meter.configure(Settings {
        ideal: false,
        reading_hold: None,
        ..settings
    })?;
    assert_eq!(
        meter.input_load().map(|d| d.element),
        Some(DcElement::Ohms(20e9))
    );
    Ok(())
}
