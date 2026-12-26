use super::*;

const MS: u64 = 1_000_000_000;
fn sampled(meter: &Meter, start: u64, values: &[f64]) -> Result<Vec<Frame>, String> {
    let mut clock = Clock::new(CIRCUIT);
    (start..)
        .zip(values)
        .map(|(at, &v)| {
            let signal = if matches!(meter.connection().port(), Port::Branch(_)) {
                Sample::Amperes(v)
            } else {
                Sample::Volts(v)
            };
            clock.capture(at, [(meter.connection(), signal)])
        })
        .collect()
}

#[test]
fn ripple_rejection_averages_completed_dc_windows_not_ac_or_an_old_connection() -> Result<(), String>
{
    for (dc, ac, pins) in [
        (Mode::DcVolts, Mode::AcVolts, leads("hi", "lo")),
        (
            Mode::DcAmperes,
            Mode::AcAmperes,
            Port::Branch("Vsense".into()),
        ),
    ] {
        let mut settings = Settings {
            mode: dc,
            ac_filter: true,
            ..Settings::default()
        };
        let mut filtered = Meter::new(port(1, pins.clone())?, settings)?;
        let mut bypass = Meter::new(
            port(1, pins.clone())?,
            Settings {
                ac_filter: false,
                ..settings
            },
        )?;
        let mut ripple = 0.0_f64;
        // Eight 3/8-cycle conversions cover three periods. Individual windows
        // have a substantial signed residual. Their running mean cancels it.
        for n in 0..15_u32 {
            let samples: Vec<_> = (0..24)
                .map(|i| (f64::from(n * 24 + i) * TAU / 64.).sin() + 2.0)
                .collect();
            let frames = sampled(&filtered, u64::from(n) * 24, &samples)?;
            let out = filtered.update(&frames)?;
            if let Reading::Value { value: raw, .. } = bypass.update(&frames)? {
                ripple = ripple.max((raw - 2.0).abs());
            }
            if n >= 7 {
                value(out, 2.0, dc.unit());
            }
        }
        assert!(ripple > 0.5);
        settings.mode = ac;
        filtered.configure(settings)?;
        value(
            filtered.update(&sampled(&filtered, 400, &[2., 4., 2., 0.])?)?,
            SQRT_2,
            ac.unit(),
        );
        settings.mode = dc;
        filtered.configure(settings)?;
        value(
            filtered.update(&sampled(&filtered, 450, &[-7., -7.])?)?,
            -7.,
            dc.unit(),
        );
        let mut fresh = Meter::new(port(2, pins)?, settings)?;
        value(
            fresh.update(&sampled(&fresh, 0, &[3., 3.])?)?,
            3.,
            dc.unit(),
        );
    }
    Ok(())
}

#[test]
fn paired_displays_share_one_load_and_keep_primary_statistics_and_hold() -> Result<(), String> {
    let mut settings = Settings {
        secondary: Some(Mode::DcVolts),
        ..Settings::default()
    };
    let mut m = Meter::new(port(1, leads("hi", "0"))?, settings)?;
    let load = m.input_load().map(|d| d.element);
    value(m.update(&sampled(&m, 0, &[3., 5.])?)?, 4., Unit::Volts);
    assert_eq!(m.secondary(), Some(m.reading()));
    settings.secondary = Some(Mode::AcVolts);
    m.configure(settings)?;
    assert_eq!(m.secondary(), Some(Reading::Waiting));
    value(m.update(&sampled(&m, 10, &[4., 6.])?)?, 5., Unit::Volts);
    value(m.update(&sampled(&m, 20, &[0., 6.])?)?, 5., Unit::Volts);
    value(m.secondary().ok_or("AC")?, 3., Unit::Volts);
    assert_eq!(m.statistics().count, 2);
    m.set_hold(true);
    m.observe(&sampled(&m, 30, &[0., 12.])?)?;
    value(m.reading(), 5., Unit::Volts);
    value(m.secondary().ok_or("Held AC")?, 3., Unit::Volts);
    m.set_hold(false);
    settings.secondary = None;
    m.configure(settings)?;
    assert_eq!(m.secondary(), None);
    assert_eq!(m.statistics().count, 2);
    value(m.reading(), 5., Unit::Volts);
    assert_eq!(load, m.input_load().map(|d| d.element));
    for unsupported in [
        Mode::DcAmperes,
        Mode::AcAmperes,
        Mode::Resistance,
        Mode::Kelvin,
        Mode::Capacitance,
    ] {
        assert!(
            m.configure(Settings {
                secondary: Some(unsupported),
                ..settings
            })
            .is_err()
        );
    }
    Ok(())
}

#[test]
fn automatic_and_single_follow_the_clock_not_poll_count_or_sample_count() -> Result<(), String> {
    let mut m = Meter::new(port(1, leads("hi", "0"))?, Settings::default())?;
    for (t, n) in [(0, 1), (20, 1), (399, 1), (400, 2), (799, 2), (800, 3)] {
        m.observe(&sampled(&m, t * MS, &[1., 3.])?)?;
        assert_eq!(m.schedule().completed, n);
    }
    assert!(m.trigger(true).is_err());
    let mut single = Meter::new(
        port(2, leads("hi", "0"))?,
        Settings {
            mode: Mode::AcVolts,
            trigger: Some(Trigger {
                speed: Speed::Fast,
                interval_ms: 8,
                count: Some(2),
            }),
            ..Settings::default()
        },
    )?;
    single.observe(&sampled(&single, 0, &[1., 3.])?)?;
    assert_eq!(single.schedule().completed, 0);
    single.trigger(true)?;
    single.observe(&sampled(&single, 1, &[3.])?)?;
    assert_eq!(single.schedule().completed, 0);
    for (t, n) in [(1, 1), (8, 1), (9, 2), (17, 2), (500, 2)] {
        single.observe(&sampled(&single, t * MS, &[1., 5., 1., 5.])?)?;
        assert_eq!(single.schedule().completed, n);
    }
    assert_eq!(single.next_trigger(), None);
    value(single.reading(), 2., Unit::Volts);
    single.trigger(true)?;
    assert_eq!(single.schedule().completed, 0);
    single.observe(&sampled(&single, 600 * MS, &[0., 2.])?)?;
    single.trigger(false)?;
    single.observe(&sampled(&single, 700 * MS, &[0., 4.])?)?;
    value(single.reading(), 1., Unit::Volts);
    assert_eq!(single.schedule().completed, 1);
    Ok(())
}

#[test]
fn trigger_ranges_are_checked_before_replacing_a_setting() {
    for (speed, minimum) in [(Speed::Slow, 400), (Speed::Middle, 50), (Speed::Fast, 8)] {
        for (interval_ms, count, valid) in [
            (minimum, 1, true),
            (minimum - 1, 2, false),
            (2000, 2000, true),
            (2001, 1, false),
            (minimum, 0, false),
            (minimum, 2001, false),
        ] {
            let settings = Settings {
                trigger: Some(Trigger {
                    speed,
                    interval_ms,
                    count: Some(count),
                }),
                ..Settings::default()
            };
            assert_eq!(settings.validate().is_ok(), valid);
        }
    }
}

#[test]
fn every_supported_display_combination_matches_the_manual() {
    use Mode::{
        AcAmperes as Ai, AcVolts as Av, Capacitance as C, DcAmperes as I, DcVolts as V,
        Frequency as Hz, Kelvin as K, Period as T, Resistance as R,
    };
    let all = [V, I, Av, Ai, Hz, T, R, K, C, Mode::Diode, Mode::Continuity];
    let expected = [
        "11110000000",
        "11110000000",
        "11111100000",
        "11111100000",
        "00101100000",
        "00101100000",
        "00000010000",
        "00000001000",
        "00000000100",
        "00000000000",
        "00000000000",
    ];
    for (mode, mask) in all.into_iter().zip(expected) {
        for (secondary, enabled) in all.into_iter().zip(mask.bytes()) {
            let pair = Settings {
                mode,
                secondary: Some(secondary),
                ..Settings::default()
            };
            assert_eq!(
                pair.validate().is_ok(),
                enabled == b'1',
                "{mode:?}/{secondary:?}"
            );
        }
    }
}

#[test]
fn paired_inputs_keep_dc_current_and_voltage_filter_histories_separate() -> Result<(), String> {
    let v = port(1, leads("hi", "lo"))?;
    let i = CIRCUIT.connect(
        ChannelId {
            instrument: v.channel().instrument,
            channel: 2,
        },
        Port::Branch("Vsense".into()),
    )?;
    let mut meter = Meter::paired(
        v.clone(),
        i.clone(),
        Settings {
            mode: Mode::DcVolts,
            secondary: Some(Mode::DcAmperes),
            ac_filter: true,
            ..Settings::default()
        },
    )?;
    let mut clock = Clock::new(CIRCUIT);
    for t in 0..4 {
        meter.update(&[
            clock.capture(t, [(&v, Sample::Volts(6.0)), (&i, Sample::Amperes(0.004))])?
        ])?;
    }
    value(meter.reading(), 6., Unit::Volts);
    value(
        meter.secondary().ok_or("Missing current")?,
        0.004,
        Unit::Amperes,
    );
    assert_eq!(meter.input_load().ok_or("No load")?.connection, v);
    Ok(())
}
