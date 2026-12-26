use super::*;

pub(super) fn deviation(value: f64) -> Relation {
    Relation {
        enabled: true,
        kind: RelationKind::Deviation,
        value,
    }
}

fn ratio(value: f64) -> Relation {
    Relation {
        kind: RelationKind::Ratio,
        ..deviation(value)
    }
}

fn axes(ch: &Channel) -> [f64; 3] {
    [ch.frequency_hz, ch.amplitude_vpp, ch.phase_degrees]
}

#[test]
fn three_simultaneous_deviations_follow_the_edited_channel_on_a_single_device() -> Result<(), String>
{
    let mut device = generator(1)?;
    let mut neighbor = generator(2)?;
    neighbor.set_enabled(1, true, 0)?;
    for (axis, delta) in [
        (Axis::Frequency, 100.),
        (Axis::Amplitude, 1.),
        (Axis::Phase, 10.),
    ] {
        device.couple(axis, deviation(delta), 0)?;
    }
    for (base, other) in [(0, [300., 3., 30.]), (1, [100., 1., 10.])] {
        let mut next = device.settings().clone();
        let ch = &mut next.channels[base];
        ch.frequency_hz = 200.;
        ch.amplitude_vpp = 2.;
        ch.phase_degrees = 20.;
        device.configure(next, MS)?;
        assert_eq!(
            axes(&device.settings().channels[base]).map(f64::to_bits),
            [200., 2., 20.].map(f64::to_bits)
        );
        assert_eq!(
            axes(&device.settings().channels[1 - base]).map(f64::to_bits),
            other.map(f64::to_bits)
        );
    }
    assert_eq!(device.enabled(), [false, false]);
    assert_eq!(neighbor.settings(), &Settings::default());
    close(source(&neighbor, 1, MS / 4)?, 0.5);
    Ok(())
}

#[test]
fn ratios_link_period_and_voltage_entries_with_independent_edit_directions() -> Result<(), String> {
    let mut device = generator(1)?;
    device.couple(Axis::Frequency, ratio(3.), 0)?;
    device.couple(Axis::Amplitude, ratio(2.), 0)?;
    device.couple(Axis::Phase, ratio(0.5), 0)?;
    let mut next = device.settings().clone();
    next.channels[1].apply_entry(Entry::PeriodSeconds(1. / 1200.))?;
    next.channels[0].apply_entry(Entry::RmsVolts(2_f64.sqrt()))?;
    next.channels[1].phase_degrees = -60.;
    next.channels[1].offset_volts = 1.;
    device.configure(next, 0)?;
    let [a, b] = &device.settings().channels;
    close(a.frequency_hz, 400.);
    close(a.amplitude_vpp, 4.);
    close(a.phase_degrees, -120.);
    close(a.offset_volts, 0.);
    close(b.amplitude_vpp, 8.);
    let mut next = device.settings().clone();
    next.channels[0].frequency_hz = 2000.;
    next.channels[0].phase_degrees = 120.;
    next.channels[1].apply_entry(Entry::LowVolts(-1.))?;
    device.configure(next, MS)?;
    let [a, b] = &device.settings().channels;
    close(b.frequency_hz, 6000.);
    close(b.phase_degrees, 60.);
    close(a.amplitude_vpp, 3.);
    close(a.offset_volts, 0.);
    close(b.offset_volts, 2.);
    Ok(())
}

#[test]
fn narrow_carrier_and_signed_phase_limits_constrain_both_channels() -> Result<(), String> {
    let mut device = generator(1)?;
    device.couple(Axis::Frequency, ratio(0.5), 0)?;
    device.couple(Axis::Amplitude, deviation(-5.), 0)?;
    device.couple(Axis::Phase, deviation(180.), 0)?;
    let mut next = device.settings().clone();
    next.channels[0].frequency_hz = 4e6;
    next.channels[0].phase_degrees = 330.;
    device.configure(next, 0)?;
    let mut next = device.settings().clone();
    next.channels[1].shape = Shape::Ramp;
    device.configure(next, MS)?;
    let [a, b] = &device.settings().channels;
    close(a.frequency_hz, 1e6);
    close(b.frequency_hz, 500e3);
    close(a.phase_degrees, 180.);
    close(b.phase_degrees, 360.);
    close(a.amplitude_vpp, 5.);
    close(b.amplitude_vpp, 0.);
    let mut next = device.settings().clone();
    next.channels[0].frequency_hz = 1e-6;
    next.channels[1].amplitude_vpp = 20.;
    next.channels[1].phase_degrees = -360.;
    device.configure(next, MS)?;
    let [a, b] = &device.settings().channels;
    close(a.frequency_hz, 2e-6);
    close(b.frequency_hz, 1e-6);
    close(a.amplitude_vpp, 20.);
    close(b.amplitude_vpp, 15.);
    close(a.phase_degrees, -360.);
    close(b.phase_degrees, -180.);
    Ok(())
}

#[test]
fn phase_coupling_joins_a_running_output_then_realigns_on_phase_edits() -> Result<(), String> {
    let mut device = generator(1)?;
    device.couple(Axis::Phase, deviation(90.), 0)?;
    device.set_enabled(1, true, MS)?;
    device.set_enabled(0, true, MS + MS / 4)?;
    close(source(&device, 0, MS + MS / 4)?, 0.5);
    close(source(&device, 1, MS + MS / 4)?, 0.);
    let mut next = device.settings().clone();
    next.channels[1].phase_degrees = 180.;
    device.configure(next, MS + MS / 2)?;
    close(source(&device, 0, MS + MS / 2)?, 0.5);
    close(source(&device, 1, MS + MS / 2)?, 0.);
    device.set_enabled(1, false, MS + 3 * MS / 4)?;
    close(source(&device, 0, 2 * MS)?, -0.5);
    Ok(())
}

#[test]
fn locked_values_incompatible_pairs_and_stale_controls_are_atomic() -> Result<(), String> {
    let mut device = generator(1)?;
    for relation in [
        ratio(0.),
        ratio(-1.),
        ratio(f64::INFINITY),
        deviation(25e6),
        deviation(f64::NAN),
        ratio(1e-20),
    ] {
        assert!(device.couple(Axis::Frequency, relation, MS).is_err());
    }
    assert!(device.couple(Axis::Phase, deviation(721.), 0).is_err());
    assert!(device.couple(Axis::Amplitude, deviation(-21.), 0).is_err());
    let active = ratio(2.);
    device.couple(Axis::Frequency, active, MS)?;
    let saved = device.settings().clone();
    assert!(device.copy_channel(0, MS).is_err());
    assert!(device.track(Track::Normal, MS).is_err());
    assert!(device.couple(Axis::Frequency, deviation(2.), MS).is_err());
    assert!(device.couple(Axis::Amplitude, ratio(2.), 0).is_err());
    let mut pair = saved.clone();
    pair.channels[0].frequency_hz = 55.;
    pair.channels[1].frequency_hz = 75.;
    assert!(device.configure(pair, MS).is_err());
    let mut bypass = saved.clone();
    bypass.coupling.frequency.enabled = false;
    assert!(device.configure(bypass, MS).is_err());
    assert_eq!(device.settings(), &saved);
    let unlocked = Relation {
        enabled: false,
        ..active
    };
    device.couple(Axis::Frequency, unlocked, MS)?;
    device.couple(Axis::Frequency, deviation(5.), MS)?;
    close(device.settings().channels[1].frequency_hz, 1005.);
    Ok(())
}

#[test]
fn coupling_requires_two_basic_continuous_frequency_carriers() -> Result<(), String> {
    for shape in [
        Shape::Sine,
        Shape::Square,
        Shape::Ramp,
        Shape::Arbitrary,
        Shape::Dc,
        Shape::Noise,
        Shape::Pulse,
        Shape::Harmonic,
    ] {
        let mut device = generator(1)?;
        let mut setup = Settings::default();
        setup.channels[1].shape = shape;
        device.configure(setup, 0)?;
        let supported = matches!(
            shape,
            Shape::Sine | Shape::Square | Shape::Ramp | Shape::Arbitrary
        );
        assert_eq!(
            device.couple(Axis::Amplitude, ratio(1.), 0).is_ok(),
            supported
        );
    }
    let mut device = generator(1)?;
    device.couple(Axis::Amplitude, ratio(1.), 0)?;
    for mode in [Mode::Sweep, Mode::Burst, Mode::Modulation] {
        let mut next = device.settings().clone();
        next.channels[0].mode = mode;
        assert!(device.configure(next, 0).is_err());
    }
    let mut next = device.settings().clone();
    next.channels[1].shape = Shape::Arbitrary;
    next.channels[1].sample_rate_hz = Some(1e6);
    assert!(device.configure(next, 0).is_err());
    Ok(())
}

#[test]
fn stored_pairs_require_a_consistent_relationship_and_old_channels_default_to_independent()
-> Result<(), String> {
    let mut device = generator(1)?;
    device.couple(Axis::Frequency, ratio(1.25), 0)?;
    let json = serde_json::to_value(device.settings()).map_err(|why| why.to_string())?;
    assert_eq!(json["coupling"]["frequency"]["kind"], "ratio");
    let settings: Settings = serde_json::from_value(json.clone()).map_err(|why| why.to_string())?;
    settings.validate()?;
    let mut restored = generator(2)?;
    let mut inconsistent = settings.clone();
    inconsistent.channels[1].frequency_hz += 1.;
    assert!(inconsistent.validate().is_err());
    assert!(restored.configure(inconsistent, 0).is_err());
    restored.configure(settings, 0)?;
    assert_eq!(restored.settings(), device.settings());
    let mut edit = restored.settings().clone();
    edit.channels[1].frequency_hz = 125.;
    restored.configure(edit, 0)?;
    close(restored.settings().channels[0].frequency_hz, 100.);
    let old: Settings = serde_json::from_value(serde_json::json!({"channels":json["channels"]}))
        .map_err(|why| why.to_string())?;
    assert_eq!(old.coupling, Coupling::default());
    assert_eq!(old.track, Track::Off);
    old.validate()
}
