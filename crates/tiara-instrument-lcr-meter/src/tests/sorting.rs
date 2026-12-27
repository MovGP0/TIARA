use super::*;

#[test]
fn confirmed_limit_survives_reopen_without_starting_comparison() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    assert!(device.start_limits(LimitSet::User(16)).is_err());
    assert_eq!(device.profile().preferred_limit, LimitSet::Factory(1));
    feed(&mut device, "R1 a 0 100", true)?;
    let limits = Limits {
        low: 900,
        high: 1120,
    };
    device.press(Control::User { number: 16, limits })?;
    device.stop_comparison();
    let saved = device.profile();
    assert_eq!(saved.preferred_limit, LimitSet::User(16));
    let mut restored = meter(1, "a")?;
    restored.restore_profile(saved)?;
    assert_eq!(restored.comparison(), None);
    assert_eq!(restored.profile().preferred_limit, LimitSet::User(16));
    assert_eq!(restored.limits(restored.profile().preferred_limit)?, limits);
    let mut other = meter(2, "a")?;
    for preferred_limit in [LimitSet::Factory(0), LimitSet::User(17)] {
        assert!(
            other
                .restore_profile(Profile {
                    preferred_limit,
                    ..saved
                })
                .is_err()
        );
        assert_eq!(other.profile().preferred_limit, LimitSet::Factory(1));
    }
    restored.press(Control::Reset)?;
    assert_eq!(restored.profile().preferred_limit, LimitSet::Factory(1));
    Ok(())
}

#[test]
fn factory_limits_are_immutable_and_user_limits_are_local_and_inclusive() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    let other = meter(2, "a")?;
    for n in 1..=16 {
        let factory = device.limits(LimitSet::Factory(n))?;
        assert_eq!(device.limits(LimitSet::User(n))?, factory);
        assert_eq!(factory.low, factory.high / 10 * 9);
        device.set_user_limits(
            n,
            Limits {
                low: 1000,
                high: 1100,
            },
        )?;
        assert_eq!(other.limits(LimitSet::User(n))?, factory);
        assert_eq!(device.limits(LimitSet::Factory(n))?, factory);
    }
    assert!(
        device
            .set_user_limits(1, Limits { low: 1, high: 0 })
            .is_err()
    );
    assert!(
        device
            .set_user_limits(
                1,
                Limits {
                    low: 0,
                    high: 20_000
                }
            )
            .is_err()
    );
    assert!(device.limits(LimitSet::Factory(0)).is_err());
    assert!(device.limits(LimitSet::User(17)).is_err());
    feed(&mut device, "R1 a 0 100", true)?;
    device.start_limits(LimitSet::User(1))?;
    for (r, expected) in [
        ("9.99", Verdict::Low),
        ("10", Verdict::Go),
        ("11", Verdict::Go),
        ("11.01", Verdict::High),
    ] {
        feed(&mut device, &format!("R1 a 0 {r}"), true)?;
        assert_eq!(device.verdict(), Some(expected));
    }
    device.stop_comparison();
    assert!(device.verdict().is_none());
    Ok(())
}

#[test]
fn tolerance_captures_held_or_recorded_values_once_and_uses_integer_boundaries()
-> Result<(), String> {
    let mut device = meter(1, "a")?;
    assert!(device.press_tolerance().is_err());
    let first = feed(&mut device, "R1 a 0 100", true)?;
    device.press_hold()?;
    feed(&mut device, "R1 a 0 500", true)?;
    for pct in [1, 5, 10, 20, 1] {
        device.press_tolerance()?;
        assert_eq!(device.fixed, first.range);
        for (r, verdict) in [
            (100.0 - f64::from(pct), Verdict::Go),
            (100.0 + f64::from(pct), Verdict::Go),
            (99.99 - f64::from(pct), Verdict::Low),
            (100.01 + f64::from(pct), Verdict::High),
        ] {
            feed(&mut device, &format!("R1 a 0 {r}"), true)?;
            assert_eq!(device.verdict(), Some(verdict));
        }
    }
    device.start_recording()?;
    feed(&mut device, "R1 a 0 120", true)?;
    feed(&mut device, "R1 a 0 90", true)?;
    device.press_tolerance()?;
    assert_eq!(
        device.comparison(),
        Some(Comparison::Tolerance {
            reference: 12_000,
            percent: Tolerance::One
        })
    );
    Ok(())
}

#[test]
fn invalid_tolerance_reference_preserves_the_display_and_range() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    device.configure(Settings {
        function: Function::Capacitance,
        ..Settings::default()
    });
    for value in ["0.49p", "0.01p"] {
        let before = feed(&mut device, &format!("C1 a 0 {value}"), true)?;
        assert!(device.press_tolerance().is_err());
        assert_eq!(device.display(), Some(before));
        assert!(device.fixed.is_none());
    }
    feed(&mut device, "C1 a 0 0.5p", true)?;
    device.press_tolerance()?;
    device.configure(device.settings());
    feed(&mut device, "C1 a 0 50m", true)?;
    device.press_tolerance()?;
    assert_eq!(device.verdict(), Some(Verdict::Go));
    feed(&mut device, "C1 a 0 50.51m", true)?;
    assert_eq!(device.verdict(), Some(Verdict::High));
    Ok(())
}
