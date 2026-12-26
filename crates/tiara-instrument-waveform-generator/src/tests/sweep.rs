use super::*;

fn swept(wave: Channel) -> Result<Generator, String> {
    let mut device = generator(3)?;
    device.configure(
        Settings {
            channels: [wave, Channel::default()],
            ..Settings::default()
        },
        0,
    )?;
    device.set_enabled(0, true, 0)?;
    Ok(device)
}

#[test]
fn wide_scans_keep_at_least_eight_meter_samples_per_fastest_cycle() -> Result<(), String> {
    let mut device = swept(Channel {
        mode: Mode::Sweep,
        frequency_hz: 1.,
        stop_hz: 1e6,
        ..Channel::default()
    })?;
    assert_eq!(device.meter_window_hz(0), Some(62_500.));
    let mut settings = device.settings().clone();
    settings.channels[0].frequency_hz = 1e6;
    settings.channels[0].stop_hz = 1.;
    device.configure(settings, 0)?;
    assert_eq!(device.meter_window_hz(0), Some(1e6));
    Ok(())
}

#[test]
fn logarithmic_scan_integrates_holds_marker_return_and_complete_periods() -> Result<(), String> {
    let device = swept(Channel {
        mode: Mode::Sweep,
        stop_hz: 4000.,
        sweep_seconds: 0.001,
        sweep: Sweep {
            kind: SweepKind::Log,
            marker_hz: Some(2000.),
            start_hold_seconds: 0.00025,
            stop_hold_seconds: 0.00025,
            return_seconds: 0.001,
            ..Sweep::default()
        },
        ..Channel::default()
    })?;
    let area = 3. / 4_f64.ln(); // integral of 4^x for x in [0,1]
    for (quarter, hz, cycles, high) in [
        (0, 1000., 0., true),
        (1, 1000., 0.25, true),
        (3, 2000., 0.25 + 1. / 4_f64.ln(), false),
        (5, 4000., 0.25 + area, false),
        (6, 4000., 1.25 + area, false),
        (8, 2500., 2.875 + area, false),
        (10, 1000., 3.75 + area, true),
        (11, 1000., 4. + area, true),
    ] {
        let t = quarter * MS / 4;
        let status = device.timing(t)[0];
        close(status.frequency_hz.ok_or("no frequency")?, hz);
        close(status.marker_seconds.ok_or("no marker")?, 0.00075);
        assert_eq!(status.marker_high, high);
        close(source(&device, 0, t)?, (TAU * cycles).sin() / 2.);
    }
    assert!(device.timing(3 * MS / 4 - 1)[0].marker_high);
    let preview = &device.preview()[0];
    close(preview.duration_seconds, 0.001);
    close(preview.volts[192], source(&device, 0, 3 * MS / 4)?);
    Ok(())
}

#[test]
fn manual_descending_steps_account_for_every_dwell_and_rearm() -> Result<(), String> {
    let mut device = swept(Channel {
        mode: Mode::Sweep,
        frequency_hz: 4000.,
        stop_hz: 1000.,
        sweep_seconds: 0.001,
        sweep: Sweep {
            kind: SweepKind::Step,
            points: 4,
            trigger: Trigger::Manual,
            ..Sweep::default()
        },
        ..Channel::default()
    })?;
    assert_eq!(device.timing(0)[0].state, State::Waiting);
    assert!(device.integration_ticks(0, MS)?.is_empty());
    assert!(device.set_external(0, true, 0).is_err());
    let start = MS / 8;
    device.trigger(0, start)?;
    assert!(device.trigger(0, start + 1).is_err());
    assert_eq!(
        device.integration_ticks(start, start + 2 * MS)?,
        [3 * MS / 8, 5 * MS / 8, 7 * MS / 8, 9 * MS / 8]
    );
    for (quarter, hz, cycles, previous) in [
        (0, 4000., 0., 0.),
        (1, 3000., 1., 4000.),
        (2, 2000., 1.75, 3000.),
        (3, 1000., 2.25, 2000.),
        (4, 4000., 2.5, 1000.),
    ] {
        let t = start + quarter * MS / 4;
        let status = device.timing(t)[0];
        close(status.frequency_hz.ok_or("no frequency")?, hz);
        close(status.marker_seconds.ok_or("no marker")?, 0.0005);
        assert_eq!(status.marker_high, quarter < 2);
        close(source(&device, 0, t)?, (cycles * TAU).sin() / 2.);
        if quarter > 0 {
            close(
                device.timing(t - 1)[0]
                    .frequency_hz
                    .ok_or("no previous dwell")?,
                previous,
            );
        }
    }
    assert_eq!(device.timing(start + MS)[0].state, State::Waiting);
    assert!(!device.timing(start + 2 * MS)[0].marker_high);
    device.trigger(0, start + 2 * MS)?;
    close(source(&device, 0, start + 2 * MS)?, 0.);
    Ok(())
}

#[test]
fn submillisecond_steps_survive_long_holds_and_repeated_periods() -> Result<(), String> {
    let device = swept(Channel {
        mode: Mode::Sweep,
        stop_hz: 4000.,
        sweep_seconds: 0.002,
        sweep: Sweep {
            kind: SweepKind::Step,
            points: 4,
            start_hold_seconds: 1.,
            marker_hz: Some(2000.),
            ..Sweep::default()
        },
        ..Channel::default()
    })?;
    for period in [0, 1, 100] {
        let boundary = (1002 * period + 1000) * MS + MS / 2;
        let before = device.timing(boundary - 1)[0];
        let after = device.timing(boundary)[0];
        assert_eq!(before.frequency_hz, Some(1000.));
        assert_eq!(after.frequency_hz, Some(2000.));
        assert!(before.marker_high && !after.marker_high);
        assert_eq!(
            device.integration_ticks(boundary - 1, boundary + 1)?,
            [boundary]
        );
    }
    Ok(())
}

#[test]
fn falling_external_sweep_ignores_busy_edges_and_requires_a_new_transition() -> Result<(), String> {
    let mut device = swept(Channel {
        mode: Mode::Sweep,
        sweep_seconds: 0.001,
        sweep: Sweep {
            trigger: Trigger::External,
            falling: true,
            ..Sweep::default()
        },
        ..Channel::default()
    })?;
    device.set_external(0, false, 0)?;
    device.set_external(0, true, MS)?;
    assert!(device.trigger(0, MS).is_err());
    assert_eq!(device.timing(MS)[0].state, State::Waiting);
    device.set_external(0, false, 2 * MS)?;
    device.set_external(0, true, 2 * MS + 1)?;
    device.set_external(0, false, 2 * MS + 2)?;
    assert_eq!(device.timing(2 * MS + MS / 2)[0].frequency_hz, Some(1500.));
    device.set_external(0, false, 3 * MS)?;
    assert_eq!(device.timing(3 * MS)[0].state, State::Waiting);
    device.set_external(0, true, 3 * MS + 1)?;
    device.set_external(0, false, 3 * MS + 2)?;
    assert_eq!(device.timing(3 * MS + 2)[0].state, State::Running);
    device.sync(4 * MS)?;
    assert_eq!(device.timing(4 * MS)[0].state, State::Waiting);
    Ok(())
}

#[test]
fn sweep_limits_and_markers_are_linked_to_frequency_and_nearest_dwell() -> Result<(), String> {
    let mut wave = Channel {
        mode: Mode::Sweep,
        sweep: Sweep {
            kind: SweepKind::Step,
            points: 5,
            marker_hz: Some(1300.),
            ..Sweep::default()
        },
        ..Channel::default()
    };
    close(wave.marker_seconds(), 0.2);
    wave.apply_entry(Entry::PeriodSeconds(1. / 1500.))?;
    assert_eq!(wave.sweep.marker_hz, Some(1500.));
    wave.sweep.kind = SweepKind::Log;
    wave.sweep.marker_hz = None;
    close(
        wave.marker_seconds(),
        (1750_f64 / 1500.).log(2000_f64 / 1500.),
    );
    wave.frequency_hz = 2000.;
    let fixed = wave.scan(0.75, Run::PREVIEW);
    close(fixed.cycles, 1500.);
    close(fixed.hz, 2000.);
    wave.sweep.points = 1024;
    wave.sweep.start_hold_seconds = 500.;
    wave.validate()?;
    for sweep in [
        Sweep {
            points: 1,
            ..wave.sweep
        },
        Sweep {
            points: 1025,
            ..wave.sweep
        },
        Sweep {
            marker_hz: Some(2001.),
            ..wave.sweep
        },
        Sweep {
            start_hold_seconds: -1.,
            ..wave.sweep
        },
        Sweep {
            stop_hold_seconds: f64::NAN,
            ..wave.sweep
        },
        Sweep {
            return_seconds: 500.01,
            ..wave.sweep
        },
    ] {
        assert!(
            Channel {
                sweep,
                ..wave.clone()
            }
            .validate()
            .is_err()
        );
    }
    Ok(())
}
