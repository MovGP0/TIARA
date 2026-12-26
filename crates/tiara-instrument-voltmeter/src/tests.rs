use super::*;
use std::f64::consts::SQRT_2;
use tiara_circuit::spice_netlist::{Netlist, TransientInitialState};
use tiara_simulation::instrument::{
    Acquisition, ChannelId, CircuitId, Clock, DcCircuit, InstrumentId, NodalCurrents, Sample,
    TransientOptions,
};

const CIRCUIT: CircuitId = CircuitId(7);

#[test]
fn recording_counts_complete_conversions_and_pauses_only_this_meter() -> Result<(), String> {
    use tiara_simulation::instrument::Statistic;
    let mut first = meter(1, "in", "ref")?;
    let mut other = meter(2, "out", "ref")?;
    let mut clock = Clock::new(CIRCUIT);
    assert!(first.control_statistics(QuickControl::Cycle).is_err());
    for (tick, signed) in [(0, -4.), (1, 7.), (2, 200.), (3, -6.)] {
        let frames = [clock.capture(
            tick,
            [
                (first.connection(), Sample::Volts(signed)),
                (other.connection(), Sample::Volts(-signed)),
            ],
        )?];
        first.update(&frames)?;
        other.update(&frames)?;
        if tick == 0 {
            first.control_statistics(QuickControl::Cycle)?;
            other.control_statistics(QuickControl::Cycle)?;
        }
        if tick == 1 {
            first.set_hold(true);
        }
        if tick == 2 {
            first.set_hold(false);
        }
    }
    let record = first.statistics().ok_or("Missing recording")?;
    assert_eq!(record.selected, Statistic::Maximum);
    assert_eq!(record.count, 3);
    assert!((record.minimum + 6.).abs() < 1e-10);
    assert!((record.maximum - 7.).abs() < 1e-10);
    assert!((record.average + 1.).abs() < 1e-10);
    assert!(first.update(&[]).is_err());
    assert_eq!(first.statistics(), Some(record));
    for expected in [
        Statistic::Minimum,
        Statistic::Average,
        Statistic::Present,
        Statistic::Maximum,
    ] {
        first.control_statistics(QuickControl::Cycle)?;
        assert_eq!(
            first.statistics().map(|s| (s.selected, s.count)),
            Some((expected, 3))
        );
    }
    first.configure(AC);
    assert!(first.statistics().is_none());
    for step in [4, 8] {
        let window = (step..step + 4)
            .map(|i| {
                clock.capture(
                    i,
                    [(
                        first.connection(),
                        Sample::Volts(if i % 2 == 0 { -2. } else { 2. }),
                    )],
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        first.update(&window)?;
        if step == 4 {
            first.control_statistics(QuickControl::Cycle)?;
        }
    }
    assert_eq!(first.statistics().map(|s| s.count), Some(2));
    first.control_statistics(QuickControl::Clear)?;
    assert!(first.statistics().is_none());
    assert_eq!(other.statistics().map(|s| s.count), Some(4));
    Ok(())
}
const AC: Settings = Settings {
    mode: Mode::AcRms,
    ideal: false,
};

fn channel(instance: u64) -> ChannelId {
    ChannelId {
        instrument: InstrumentId {
            circuit: CIRCUIT,
            instance,
        },
        channel: 0,
    }
}

fn meter(instance: u64, positive: &str, negative: &str) -> Result<Meter, String> {
    let port = Port::Terminals([Some(positive.into()), Some(negative.into())]);
    Ok(Meter::new(CIRCUIT.connect(channel(instance), port)?)?)
}

fn value(reading: Reading, expected: f64) {
    let Reading::Value { volts } = reading else {
        panic!("Expected a voltage and got {reading:?}");
    };
    assert!((volts - expected).abs() < 1e-10, "{volts} vs {expected}");
}

#[test]
fn frequency_tracks_the_divided_offset_waveform_at_either_polarity() -> Result<(), String> {
    let mut first = meter(1, "out", "ref")?;
    let mut second = meter(2, "ref", "out")?;
    let mut drive = meter(3, "in", "ref")?;
    let mut clock = Clock::new(CIRCUIT);
    for device in [&mut first, &mut second, &mut drive] {
        device.configure(AC);
        let load = device.input_load().map(|drive| drive.element);
        device.configure(Settings {
            mode: Mode::Frequency,
            ideal: false,
        });
        assert_eq!(load, device.input_load().map(|drive| drive.element));
    }
    // At 12.8 kSa/s there are 128 ticks per 100 Hz drive cycle. The
    // observed output completes one period in two drive cycles.
    let frames = (0_u32..768)
        .map(|i| {
            let phase = std::f64::consts::TAU * f64::from(i) / 256.;
            let sample = 8. + phase.sin();
            clock.capture(
                u64::from(i) * 78_125_000,
                [
                    (first.connection(), Sample::Volts(sample)),
                    (second.connection(), Sample::Volts(-sample)),
                    (drive.connection(), Sample::Volts((2. * phase).sin())),
                ],
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    for data in frames.as_chunks::<128>().0 {
        first.update(data)?;
        second.update(data)?;
        drive.update(data)?;
    }
    assert!(matches!(drive.reading(), Reading::Frequency { hertz } if (hertz - 100.).abs() < 1e-8));
    for device in [&first, &second] {
        assert!(
            matches!(device.reading(), Reading::Frequency { hertz } if (hertz - 50.).abs() < 1e-8)
        );
    }
    first.set_hold(true);
    second.configure(AC);
    second.reset();
    value(second.update(&frames)?, std::f64::consts::FRAC_1_SQRT_2);
    assert!(first.is_held());
    assert!(!second.is_held());
    Ok(())
}

#[test]
fn constant_and_undersampled_voltage_have_no_frequency() -> Result<(), String> {
    let mut probe = meter(1, "a", "b")?;
    probe.configure(Settings {
        mode: Mode::Frequency,
        ideal: true,
    });
    assert!(probe.input_load().is_none());
    for values in [[3.; 8], [1., -1., 1., -1., 1., -1., 1., -1.]] {
        probe.reset();
        let mut clock = Clock::new(CIRCUIT);
        let frames = (0_u64..)
            .zip(values)
            .map(|(i, v)| clock.capture(i, [(probe.connection(), Sample::Volts(v))]))
            .collect::<Result<Vec<_>, _>>()?;
        assert_eq!(probe.update(&frames)?, Reading::Waiting);
        assert!(probe.control_statistics(QuickControl::Cycle).is_err());
    }
    Ok(())
}

fn divider() -> Netlist {
    Netlist {
        lines: [
            "Vref ref 0 7",
            "Vrail rail ref 12",
            "R1 rail mid 3meg",
            "R2 mid ref 1meg",
        ]
        .map(str::to_owned)
        .to_vec(),
        ..Netlist::default()
    }
}

#[test]
fn floating_divider_has_signed_polarity_and_zero_across_a_single_node() -> Result<(), String> {
    let mut circuit = DcCircuit::new(CIRCUIT, divider());
    let point = circuit.apply(&[])?.point()?;
    let expected = 12.0 * 1.0 / (3.0 + 1.0);
    for (a, b, volts) in [
        ("mid", "ref", expected),
        ("ref", "mid", -expected),
        ("mid", "mid", 0.0),
        ("mid", "0", 7.0 + expected),
    ] {
        value(meter(1, a, b)?.update_point(0, &point)?, volts);
    }
    Ok(())
}

#[test]
fn temporary_load_shunts_only_the_selected_resistor_and_can_be_removed() -> Result<(), String> {
    let mut acquisition = Acquisition::new(CIRCUIT, divider(), None)?;
    let mut device = meter(1, "mid", "ref")?;
    let probe = meter(2, "mid", "ref")?;
    for (tick, resistance) in [(0, None), (1, Some(10e6_f64)), (2, None)] {
        let drives = resistance
            .and_then(|_| device.input_load())
            .into_iter()
            .collect();
        let reply = acquisition
            .prepare(tick, drives, vec![probe.connection().clone()])
            .execute();
        let frame = acquisition.finish(reply)?;
        let lower = resistance.map_or(1e6, |ohms| (1e-6 + ohms.recip()).recip());
        let expected = 12.0 * lower / (3e6 + lower);
        if resistance.is_some() {
            value(device.update(std::slice::from_ref(frame))?, expected);
        }
        let Some(Sample::Volts(volts)) = frame.sample(probe.connection().channel()) else {
            return Err("Missing ideal probe".into());
        };
        assert!((volts - expected).abs() < 1e-10);
    }
    device.configure(AC);
    assert_eq!(
        device.input_load().map(|load| load.element),
        Some(DcElement::Ohms(5e6))
    );
    Ok(())
}

#[test]
fn ac_phasors_are_subtracted_before_taking_rms_magnitude() -> Result<(), String> {
    let columns = ["frequency", "V(a)", "P(a)", "V(b)", "P(b)"].map(str::to_owned);
    let rows = [vec![50.0, 3.0, 0.0, 4.0, 90.0]];
    let currents = NodalCurrents::new();
    let point = NodalPoint::new(CIRCUIT, &columns, &rows, &currents)?;
    let mut device = meter(1, "a", "b")?;
    assert!(device.update_point(0, &point).is_err());
    device.configure(AC);
    value(device.update_point(0, &point)?, 3.0_f64.hypot(4.0));
    assert!(device.update_point(0, &point).is_err());
    let foreign = NodalPoint::new(CircuitId(8), &columns, &rows, &currents)?;
    assert!(device.update_point(1, &foreign).is_err());
    assert!(device.update_point(u64::MAX, &point).is_err());
    Ok(())
}

#[test]
fn offset_sine_has_independent_dc_and_ac_readings_on_one_clock() -> Result<(), String> {
    let mut dc = meter(1, "a", "0")?;
    let mut ac = meter(2, "a", "0")?;
    ac.configure(AC);
    let (bias, peak) = (100.0, 0.5);
    let netlist = Netlist {
        lines: vec![format!("Vwave a 0 SIN({bias} {peak} 1k)")],
        ..Netlist::default()
    };
    let mut host = Acquisition::transient(
        CIRCUIT,
        netlist,
        None,
        TransientOptions {
            initial_state: TransientInitialState::Zero,
            integration: None,
            max_step_seconds: None,
        },
    )?;
    let ticks = (0..64_u64)
        .map(|i| i * 1_000_000_000 / 64)
        .collect::<Vec<_>>();
    let drives = [dc.input_load(), ac.input_load()]
        .into_iter()
        .flatten()
        .collect();
    let reply = host.prepare_batch(&ticks, drives, vec![])?.execute();
    let frames = host.finish_batch(reply)?;
    assert!(ac.update(&frames[..1]).is_err());
    value(dc.update(&frames)?, bias);
    value(ac.update(&frames)?, peak / SQRT_2);
    Ok(())
}

#[test]
fn signed_results_cross_all_legacy_boundaries() -> Result<(), String> {
    let mut device = meter(1, "a", "0")?;
    let mut clock = Clock::new(CIRCUIT);
    for (tick, volts) in (0..).zip([0.0, -0.6, 6.001, -60.01, 600.0, -600.1, 1e30, -1e-30]) {
        let frame = clock.capture(tick, [(device.connection(), Sample::Volts(volts))])?;
        assert_eq!(device.update(&[frame])?, Reading::Value { volts });
    }
    Ok(())
}

#[test]
fn hold_freezes_display_until_release_and_reset_restarts_time() -> Result<(), String> {
    let mut device = meter(1, "a", "0")?;
    let mut clock = Clock::new(CIRCUIT);
    let lead = device.connection().clone();
    device.set_hold(true);
    assert!(!device.is_held());
    let initial = clock.capture(0, [(&lead, Sample::Volts(-4e12))])?;
    let first = device.update(std::slice::from_ref(&initial))?;
    assert_eq!(first, Reading::Value { volts: -4e12 });
    device.set_hold(true);
    let second = clock.capture(1, [(&lead, Sample::Volts(1e-24))])?;
    assert_eq!(device.update(&[second])?, first);
    device.set_hold(true);
    assert_eq!(device.reading(), first);
    device.set_hold(false);
    assert_eq!(device.reading(), Reading::Value { volts: 1e-24 });
    device.set_hold(true);
    device.configure(AC);
    assert!(!device.is_held());
    assert_eq!(device.reading(), Reading::Waiting);
    device.configure(Settings::default());
    assert!(device.update(std::slice::from_ref(&initial)).is_err());
    device.reset();
    assert_eq!(device.update(&[initial])?, first);
    Ok(())
}

#[test]
fn disconnected_leads_are_distinct_from_zero_and_never_load_the_circuit() -> Result<(), String> {
    for pair in [
        [None, None],
        [Some("a".into()), None],
        [None, Some("0".into())],
    ] {
        let mut device = Meter::new(CIRCUIT.connect(channel(1), Port::Terminals(pair))?)?;
        device.configure(AC);
        device.set_hold(true);
        assert!(device.input_load().is_none());
        assert_eq!(device.update(&[])?, Reading::Open);
        assert!(device.control_statistics(QuickControl::Cycle).is_err());
        assert!(!device.is_held());
    }
    assert!(Meter::new(CIRCUIT.connect(channel(1), Port::Branch("V1".into()))?).is_err());
    Ok(())
}

#[test]
fn bad_frames_fail_atomically_and_corrected_windows_can_be_retried() -> Result<(), String> {
    let mut device = meter(1, "a", "0")?;
    let lead = device.connection().clone();
    let other = meter(2, "a", "0")?;
    let branch = CIRCUIT.connect(channel(1), Port::Branch("V1".into()))?;
    let mut clock = Clock::new(CIRCUIT);
    let frame = |tick, volts| Clock::new(CIRCUIT).capture(tick, [(&lead, Sample::Volts(volts))]);
    let first = device.update(&[frame(1, 1.0)?])?;
    assert!(device.update(&[]).is_err());
    assert!(device.update(&[frame(1, 0.0)?]).is_err());
    assert!(device.update(&[frame(3, 0.0)?, frame(2, 0.0)?]).is_err());
    assert!(
        device
            .update(&[frame(2, 0.0)?, frame(3, 0.0)?, frame(5, 0.0)?])
            .is_err()
    );
    assert!(frame(2, f64::NAN).is_err());
    assert!(
        device
            .update(&[clock.capture(2, [(&branch, Sample::Amperes(1.0))])?])
            .is_err()
    );
    assert!(
        device
            .update(&[
                frame(2, 2.0)?,
                clock.capture(3, [(other.connection(), Sample::Volts(1.0))])?
            ])
            .is_err()
    );
    assert_eq!(device.reading(), first);
    value(device.update(&[frame(2, 6.0)?, frame(3, 2.0)?])?, 4.0);
    Ok(())
}

#[test]
fn settings_restore_only_known_controls_and_ranges() -> Result<(), serde_json::Error> {
    for range in ["mv600", "v6", "v60", "v600"] {
        let saved = serde_json::json!({"mode":"acRms", "range":range});
        assert_eq!(serde_json::from_value::<Settings>(saved)?, AC);
    }
    for settings in [Settings::default(), AC] {
        let json = serde_json::to_string(&settings)?;
        assert_eq!(serde_json::from_str::<Settings>(&json)?, settings);
    }
    for bad in [
        r#"{"mode":"freq"}"#,
        r#"{"mode":"dc","range":"v100"}"#,
        r#"{"mode":"dc","hold":true}"#,
    ] {
        assert!(serde_json::from_str::<Settings>(bad).is_err());
    }
    Ok(())
}
