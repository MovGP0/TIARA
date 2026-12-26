use super::*;

#[test]
fn asymmetric_edges_have_the_same_thresholds_in_preview_and_on_the_load() -> Result<(), String> {
    let mut settings = Settings::default();
    let channel = &mut settings.channels[0];
    channel.shape = Shape::Pulse;
    channel.frequency_hz = 1e6;
    channel.load_ohms = Some(50.);
    channel.amplitude_vpp = 2.;
    channel.offset_volts = 1.;
    channel.rise_seconds = 40e-9;
    channel.fall_seconds = 80e-9;
    channel.apply_entry(Entry::WidthSeconds(300e-9))?;
    close(channel.duty_percent, 30.);
    let mut device = generator(1)?;
    device.configure(settings, 0)?;
    device.set_enabled(0, true, 0)?;
    let display = &device.preview()[0];
    let times = display.times_seconds.as_ref().ok_or("No pulse times")?;
    assert_eq!(times.len(), display.volts.len());
    assert!(times.windows(2).all(|t| t[0] < t[1]));
    // Rising 10–90% takes 40 ns, falling 90–10% takes 80 ns.
    // The two 50% points are 25 ns and 325 ns.
    for (ns, voltage) in [
        (0_u32, 0.),
        (5, 0.2),
        (25, 1.),
        (45, 1.8),
        (50, 2.),
        (275, 2.),
        (285, 1.8),
        (325, 1.),
        (365, 0.2),
        (375, 0.),
        (1000, 0.),
    ] {
        let tick = u64::from(ns) * 1000;
        close(matched(&device, tick)?, voltage);
        let index = times
            .iter()
            .position(|time| (time / 1e-9 - f64::from(ns)).abs() < 1e-9)
            .ok_or("Missing preview corner")?;
        close(display.volts[index], voltage);
    }
    Ok(())
}

#[test]
fn shortening_the_period_limits_only_overlong_pulse_edges() -> Result<(), String> {
    let mut pulse = Channel {
        shape: Shape::Pulse,
        rise_seconds: 40e-9,
        fall_seconds: 20e-9,
        ..Channel::default()
    };
    pulse.apply_entry(Entry::PeriodSeconds(100e-9))?;
    close(pulse.duty_percent, 50.);
    close(pulse.width_seconds() * 1e9, 50.);
    close(pulse.rise_seconds * 1e9, 31.25);
    close(pulse.fall_seconds * 1e9, 20.);
    Ok(())
}

#[test]
fn pulse_limits_include_minimum_and_exclude_exactly_two_minimum_widths_off() -> Result<(), String> {
    let mut pulse = Channel {
        shape: Shape::Pulse,
        frequency_hz: 10e6,
        rise_seconds: 30e-9,
        fall_seconds: 20e-9,
        ..Channel::default()
    };
    pulse.apply_entry(Entry::WidthSeconds(16e-9))?;
    close(pulse.duty_percent, 16.);
    assert_eq!(pulse.rise_seconds.to_bits(), 10e-9_f64.to_bits());
    assert_eq!(pulse.fall_seconds.to_bits(), 10e-9_f64.to_bits());
    for seconds in [15.999e-9, 68e-9, 69e-9, 0., f64::NAN] {
        let prior = pulse.clone();
        assert!(pulse.apply_entry(Entry::WidthSeconds(seconds)).is_err());
        assert_eq!(pulse, prior);
    }
    pulse.apply_entry(Entry::WidthSeconds(67.999e-9))?;
    for (rise_seconds, fall_seconds) in [(9.9e-9, 10e-9), (10e-9, 43e-9), (40e-9, 40e-9)] {
        assert!(
            Channel {
                rise_seconds,
                fall_seconds,
                ..pulse.clone()
            }
            .validate()
            .is_err()
        );
    }
    pulse.frequency_hz = 100.;
    for duty in [0.001, 99.999] {
        pulse.duty_percent = duty;
        pulse.validate()?;
    }
    pulse.duty_percent = 50.;
    pulse.frequency_hz = 15e6;
    pulse.validate()?;
    pulse.frequency_hz += 1.;
    assert!(pulse.validate().is_err());
    Ok(())
}

#[test]
fn point_clock_holds_each_value_and_repeats_independently_of_frequency() -> Result<(), String> {
    let mut settings = Settings::default();
    let channel = &mut settings.channels[0];
    channel.shape = Shape::Arbitrary;
    channel.amplitude_vpp = 2.;
    channel.load_ohms = Some(50.);
    channel.sample_rate_hz = Some(1e6);
    let points = [-1., 0.4, 0., 0.8, -0.5, -0.9, 1., 0.2];
    channel.samples = points.to_vec();
    assert_eq!(channel.fundamental_hz(), Some(1e6 / 8.));
    assert!(channel.apply_entry(Entry::PeriodSeconds(1e-6)).is_err());
    let mut device = generator(1)?;
    device.configure(settings.clone(), 0)?;
    device.set_enabled(0, true, 0)?;
    assert_eq!(device.max_step_ps()?, Some(1_000_000));
    let preview = &device.preview()[0];
    close(preview.duration_seconds, 16e-6);
    let times = preview
        .times_seconds
        .as_ref()
        .ok_or("Missing point times")?;
    assert_eq!(times.last().copied(), Some(preview.duration_seconds));
    for (i, tick) in (0_usize..16).zip((0..16_u64).map(|i| i * 1_000_000)) {
        let expected = points[i % 8];
        close(matched(&device, tick)?, expected);
        close(matched(&device, tick + 999_999)?, expected);
        close(preview.volts[2 * i], expected);
        close(preview.volts[2 * i + 1], expected);
        assert_eq!(times[2 * i + 1].to_bits(), times[2 * i + 2].to_bits());
    }
    settings.channels[0].frequency_hz = 1234.;
    device.configure(settings.clone(), 17_000_000)?;
    close(matched(&device, 17_000_000)?, points[1]);
    settings.channels[0].sample_rate_hz = Some(60e6);
    settings.channels[0].phase_degrees = -45.;
    device.configure(settings, 18_000_000)?;
    for (delta, i) in [
        (0, 7),
        (16_666, 7),
        (16_667, 0),
        (33_333, 0),
        (33_334, 1),
        (49_999, 1),
        (50_000, 2),
    ] {
        close(matched(&device, 18_000_000 + delta)?, points[i]);
    }
    Ok(())
}

#[test]
fn edit_depth_and_rate_limits_are_specific_to_the_selected_arbitrary_mode() {
    for (rate, n, valid) in [
        (None, 7, false),
        (None, 8192, true),
        (None, 8193, false),
        (Some(1e-6), 8, true),
        (Some(60e6), 16_384, true),
        (Some(60e6), 16_385, false),
        (Some(60e6 + 1.), 8, false),
        (Some(1e-7), 8, false),
        (Some(f64::NAN), 8, false),
    ] {
        let ch = Channel {
            shape: Shape::Arbitrary,
            sample_rate_hz: rate,
            samples: vec![0.; n],
            ..Channel::default()
        };
        assert_eq!(ch.validate().is_ok(), valid);
    }
    let arb = Channel {
        shape: Shape::Arbitrary,
        sample_rate_hz: Some(1e6),
        mode: Mode::Sweep,
        ..Channel::default()
    };
    assert!(arb.validate().is_err());
    let sine = Channel {
        shape: Shape::Sine,
        ..arb
    };
    assert!(sine.validate().is_ok());
    assert_eq!(sine.point_rate(), None);
}
