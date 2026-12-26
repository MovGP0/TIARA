use super::*;

#[test]
fn explicit_ranges_check_both_edges_and_reject_live_switches() -> Result<(), String> {
    for (mode, range, low, high) in [
        (Mode::Cc, Range::Low, 0., 4.),
        (Mode::Cc, Range::High, 0., 40.),
        (Mode::Cv, Range::Low, 0., 15.),
        (Mode::Cv, Range::High, 0., 150.),
        (Mode::Cr, Range::Low, 0.08, 15.),
        (Mode::Cr, Range::High, 2., 15_000.),
    ] {
        range.validate(mode, low)?;
        range.validate(mode, high)?;
        assert!(range.validate(mode, low.next_down()).is_err());
        assert!(range.validate(mode, high.next_up()).is_err());
        assert!(range.validate(mode, f64::NAN).is_err());
        let mut load = Load::new(input(3, Some("a"))?)?;
        let settings = Settings {
            mode,
            range,
            ..Settings::default()
        };
        load.configure(settings.clone())?;
        load.set_all(true)?;
        assert!(
            load.configure(Settings {
                range: Range::Auto,
                ..settings.clone()
            })
            .is_err()
        );
        assert_eq!(load.settings(), settings);
        assert!(load.enabled()[0]);
        load.set_all(false)?;
        load.configure(Settings {
            range: Range::Auto,
            ..settings
        })?;
    }
    Ok(())
}

#[test]
fn old_profiles_remain_immediate_and_retain_the_whole_resistance_range() -> Result<(), String> {
    let settings: Settings = serde_json::from_str(
        r#"{
        "mode":"cc","amperes":0.5,"volts":24,"ohms":0.1,"watts":12,
        "ovpVolts":null,"ocpAmperes":null,"oppWatts":null,"dynamic":false,
        "highAmperes":4,"lowSeconds":0.01,"highSeconds":0.01,"slewAmperesPerSecond":5000
    }"#,
    )
    .map_err(|why| why.to_string())?;
    let mut load = Load::new(input(2, Some("a"))?)?;
    assert_eq!(settings.range, Range::Auto);
    load.configure(settings.clone())?;
    load.set_all(true)?;
    close(settle(&mut load, 0, 10., 0.)?.amperes, 0.5);
    load.configure(Settings {
        mode: Mode::Cr,
        ..settings
    })?;
    close(settle(&mut load, MS, 1., 0.)?.amperes, 10.);
    Ok(())
}

#[test]
fn static_slew_starts_from_zero_then_retargets_from_the_last_settled_current() -> Result<(), String>
{
    for rate in [1_000., 2_000.] {
        let mut load = Load::new(input(1, Some("a"))?)?;
        let settings = Settings {
            amperes: 2.,
            static_slew: Some(rate),
            ..Settings::default()
        };
        load.configure(settings.clone())?;
        load.set_all(true)?;
        close(settle(&mut load, MS, 5., 0.)?.amperes, 0.);
        close(
            settle(&mut load, MS + MS / 2, 5., 0.)?.amperes,
            rate * 0.0005,
        );
        load.configure(Settings {
            amperes: 3.,
            ..settings.clone()
        })?;
        close(settle(&mut load, 2 * MS, 5., 0.)?.amperes, rate * 0.001);
        close(settle(&mut load, 5 * MS, 5., 0.)?.amperes, 3.);
        load.configure(Settings {
            amperes: 0.1,
            ..settings
        })?;
        close(settle(&mut load, 5 * MS + 1, 5., 0.)?.amperes, 0.1);
        assert_eq!(load.next_event(5 * MS + 2), None);
    }
    Ok(())
}

#[test]
fn von_requires_a_rising_crossing_and_optionally_holds_through_a_fall() -> Result<(), String> {
    for mode in [Mode::Cc, Mode::Cr] {
        for latch in [false, true] {
            let mut load = Load::new(input(3, Some("a"))?)?;
            let settings = Settings {
                mode,
                von_volts: 4.,
                von_latch: latch,
                ..Settings::default()
            };
            load.configure(settings.clone())?;
            load.set_all(true)?;
            for (tick, v) in [(0, 3.), (1, 4.)] {
                let r = settle(&mut load, tick, v, 0.)?;
                assert_eq!(r.state, State::Armed);
                close(r.amperes, 0.);
                close(r.volts, v);
            }
            assert!(settle(&mut load, 2, 5., 0.)?.amperes > 0.);
            let falling = settle(&mut load, 3, 3., 0.)?;
            assert_eq!(falling.amperes > 0., latch);
            assert!(
                load.configure(Settings {
                    von_volts: 1.,
                    ..settings
                })
                .is_err()
            );
            load.set_all(false)?;
            load.set_all(true)?;
            assert_eq!(settle(&mut load, 4, 3., 0.)?.state, State::Armed);
            assert_eq!(settle(&mut load, 5, -1., 0.)?.trip, Some(Trip::Reverse));
        }
    }
    Ok(())
}

#[test]
fn unloaded_recovery_must_not_reenable_a_sagging_input_in_the_same_tick() -> Result<(), String> {
    let mut load = Load::new(input(1, Some("a"))?)?;
    load.configure(Settings {
        von_volts: 4.5,
        ..Settings::default()
    })?;
    load.set_all(true)?;
    let blocked = settle(&mut load, 0, 5., 1.)?;
    assert_eq!(blocked.state, State::Armed);
    close(blocked.amperes, 0.);
    close(settle(&mut load, MS, 6., 1.)?.amperes, 1.);
    Ok(())
}

#[test]
fn voltage_and_static_slew_limits_are_checked() {
    for bad in [-1., 150.01, f64::INFINITY, f64::NAN] {
        assert!(
            Settings {
                von_volts: bad,
                ..Settings::default()
            }
            .validate()
            .is_err()
        );
    }
    for bad in [0., 999., 2_500_001., f64::NAN] {
        assert!(
            Settings {
                static_slew: Some(bad),
                ..Settings::default()
            }
            .validate()
            .is_err()
        );
    }
    assert!(
        Settings {
            von_volts: 150.,
            static_slew: Some(2.5e6),
            ..Settings::default()
        }
        .validate()
        .is_ok()
    );
}
