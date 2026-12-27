use super::*;

const US: u64 = 1_000_000;

fn dc() -> CounterSettings {
    CounterSettings {
        coupling: CounterCoupling::Dc,
        gate_seconds: Some(0.001),
        ..CounterSettings::default()
    }
}

fn start(settings: CounterSettings) -> Result<Counter, String> {
    let mut counter = Counter::default();
    counter.configure(settings)?;
    counter.connect(true);
    counter.control(CounterControl::Run)?;
    Ok(counter)
}

fn reading(counter: &Counter) -> Result<CounterReading, String> {
    counter
        .panel()
        .reading
        .ok_or_else(|| format!("Missing reading: {:?}", counter.panel()))
}

fn pulses(counter: &mut Counter, base: u64, period: u64, high: u64, amplitude: f64) {
    for i in 0..=1000 {
        let local = i * US;
        let v = if local % period < high {
            amplitude
        } else {
            -amplitude
        };
        counter.sample(base + local, v);
    }
}

fn sine(
    counter: &mut Counter,
    start_ps: u64,
    period: u64,
    count: u32,
    per_cycle: u32,
    offset: f64,
) {
    for n in 0..=count * per_cycle {
        let at = start_ps + period * u64::from(n) / u64::from(per_cycle);
        let phase = f64::from(n % per_cycle) / f64::from(per_cycle);
        counter.sample(at, offset + (TAU * phase).sin());
    }
}

#[test]
fn interpolated_edges_give_all_five_measures_over_the_same_periods() -> Result<(), String> {
    let mut counter = start(CounterSettings {
        level_volts: 0.5,
        ..dc()
    })?;
    let origin = LAST_TICK - MS;
    for cycle in 0..10 {
        for (us, volts) in [(0, -1.), (20, 1.), (50, 1.), (60, -1.)] {
            counter.sample(origin + (cycle * 100 + us) * US, volts);
        }
    }
    assert!(counter.panel().reading.is_none());
    counter.sample(LAST_TICK, -1.);
    let r = reading(&counter)?;
    // The trigger is 75% up the 20 µs rise and 25% down the 10 µs fall.
    close(r.frequency_hz, 10_000.);
    close(r.period_seconds, 100e-6);
    close(r.positive_seconds, (52.5 - 15.) * 1e-6);
    close(r.negative_seconds, 62.5e-6);
    close(r.duty_percent, 37.5);
    assert_eq!(counter.panel().at_ps, Some(LAST_TICK));
    Ok(())
}

#[test]
fn dc_trigger_rejects_offset_and_ac_coupling_uses_a_complete_cycle_mean() -> Result<(), String> {
    let mut counter = start(CounterSettings::default())?;
    assert_eq!(counter.gate_ps(), 1_310_000_000);
    sine(&mut counter, 0, MS, 2, 100, 2.);
    let r = reading(&counter)?;
    close(r.frequency_hz, 1000.);
    close(r.duty_percent, 50.);
    assert_eq!(counter.panel().at_ps, Some(1_310_000_000));
    counter.configure(dc())?;
    sine(&mut counter, 2 * MS, 100 * US, 10, 20, 2.);
    assert!(counter.panel().reading.is_none());
    counter.configure(CounterSettings {
        level_volts: 2.,
        ..dc()
    })?;
    sine(&mut counter, 3 * MS, 100 * US, 10, 20, 2.);
    close(reading(&counter)?.frequency_hz, 10_000.);
    Ok(())
}

#[test]
fn trigger_hysteresis_qualifies_edges_without_moving_the_trigger_time() -> Result<(), String> {
    let mut counter = start(CounterSettings {
        sensitivity_percent: 0.,
        ..dc()
    })?;
    pulses(&mut counter, 0, 100 * US, 30 * US, 0.06);
    assert!(counter.panel().reading.is_none());
    counter.configure(CounterSettings {
        sensitivity_percent: 100.,
        ..dc()
    })?;
    pulses(&mut counter, MS, 100 * US, 30 * US, 0.06);
    close(reading(&counter)?.duty_percent, 30.);
    counter.configure(dc())?;
    for cycle in 0..10 {
        for (us, v) in [
            (0, -1.),
            (10, 0.),
            (20, 0.02),
            (30, 1.),
            (49, 1.),
            (50, 0.),
            (51, -1.),
            (80, 0.01),
            (81, -1.),
        ] {
            counter.sample(2 * MS + (cycle * 100 + us) * US, v);
        }
    }
    counter.sample(3 * MS, -1.);
    // The short excursion at 80 µs never reaches the upper hysteresis level.
    close(reading(&counter)?.duty_percent, 40.);
    Ok(())
}

#[test]
fn suppression_rejects_a_megahertz_but_preserves_the_low_frequency_carrier() -> Result<(), String> {
    let mut counter = start(dc())?;
    sine(&mut counter, 0, US, 1000, 20, 0.);
    close(reading(&counter)?.period_seconds, 1e-6);
    counter.configure(CounterSettings {
        hf_suppression: true,
        ..dc()
    })?;
    sine(&mut counter, MS, US, 1000, 20, 0.);
    assert!(counter.panel().reading.is_none());
    counter.control(CounterControl::Stop)?;
    counter.control(CounterControl::Run)?;
    sine(&mut counter, 2 * MS, 100 * US, 10, 200, 0.);
    let low = reading(&counter)?;
    assert!((low.frequency_hz / 10_000. - 1.).abs() < 0.002);
    Ok(())
}

#[test]
fn run_single_stop_and_disconnect_never_replay_unobserved_or_stale_samples() -> Result<(), String> {
    let mut counter = Counter::default();
    counter.configure(CounterSettings {
        statistics: true,
        ..dc()
    })?;
    assert!(!counter.active());
    assert!(counter.control(CounterControl::Single).is_err());
    assert!(counter.control(CounterControl::Run).is_err());
    counter.connect(true);
    counter.control(CounterControl::Run)?;
    for tick in 0..=500 {
        counter.sample(tick * US, if tick % 100 < 30 { 1. } else { -1. });
    }
    counter.control(CounterControl::Single)?;
    pulses(&mut counter, 0, 100 * US, 30 * US, 1.);
    assert_eq!(counter.panel().state, CounterState::Stop);
    assert!(!counter.active());
    close(reading(&counter)?.duty_percent, 30.);
    let held = counter.panel();
    pulses(&mut counter, MS, 200 * US, 100 * US, 1.);
    assert_eq!(counter.panel(), held);
    counter.control(CounterControl::Single)?;
    pulses(&mut counter, 2 * MS, 200 * US, 100 * US, 1.);
    assert_eq!(counter.panel().at_ps, Some(3 * MS));
    close(reading(&counter)?.duty_percent, 50.);
    counter.control(CounterControl::Run)?;
    pulses(&mut counter, 3 * MS, 200 * US, 100 * US, 0.);
    assert!(counter.panel().reading.is_none());
    assert_eq!(counter.panel().statistics.ok_or("stats")?.count, 2);
    counter.connect(false);
    assert_eq!(counter.panel().state, CounterState::Off);
    assert!(counter.panel().statistics.is_none());
    assert!(counter.panel().at_ps.is_none());
    counter.connect(true);
    assert!(!counter.active());
    Ok(())
}

#[test]
fn counter_gate_boundaries_do_not_accumulate_sample_grid_error() -> Result<(), String> {
    let mut counter = start(CounterSettings {
        statistics: true,
        ..dc()
    })?;
    let base = 345_678;
    for i in 0..=1500 {
        counter.sample(base + i * 7 * US, if i % 10 < 3 { 1. } else { -1. });
    }
    let panel = counter.panel();
    assert_eq!(panel.at_ps, Some(base + 10 * MS));
    assert_eq!(panel.statistics.ok_or("statistics")?.count, 10);
    close(reading(&counter)?.period_seconds, 70e-6);
    counter.sample(base + 5000 * MS, 1.);
    assert_eq!(counter.panel().at_ps, Some(base + 5000 * MS));
    assert!(counter.panel().reading.is_none());
    Ok(())
}

#[test]
fn automatic_single_extends_slow_gate_stops_on_completion_and_can_be_cancelled()
-> Result<(), String> {
    let mut counter = start(CounterSettings {
        gate_seconds: None,
        ..dc()
    })?;
    counter.control(CounterControl::Single)?;
    sine(&mut counter, 0, 2 * MS, 1, 100, 0.);
    assert!(counter.active());
    assert_eq!(counter.gate_ps(), 10_480_000_000);
    sine(&mut counter, 2 * MS, 2 * MS, 5, 100, 0.);
    assert_eq!(counter.panel().state, CounterState::Stop);
    assert_eq!(counter.panel().at_ps, Some(10_480_000_000));
    close(reading(&counter)?.frequency_hz, 500.);
    counter.control(CounterControl::Single)?;
    counter.sample(20 * MS, 1.);
    counter.sample(31 * MS, 1.);
    assert!(counter.active());
    counter.control(CounterControl::Stop)?;
    assert!(!counter.active());
    counter.control(CounterControl::Single)?;
    counter.sample(40 * MS, 1.);
    counter.sample(101_000 * MS, 1.);
    assert_eq!(counter.panel().state, CounterState::Stop);
    assert!(counter.panel().reading.is_none());
    assert_eq!(counter.gate_ps(), 100_000 * MS);
    Ok(())
}

#[test]
fn automatic_run_adapts_the_next_gate_without_moving_the_last_deadline() -> Result<(), String> {
    let mut counter = start(CounterSettings {
        gate_seconds: None,
        ..dc()
    })?;
    for i in 0..=131_u32 {
        counter.sample(
            u64::from(i) * 10 * US,
            (TAU * f64::from(i % 100) / 100.).sin(),
        );
    }
    assert_eq!(counter.panel().at_ps, Some(1310 * US));
    close(reading(&counter)?.frequency_hz, 1000.);
    assert_eq!(counter.gate_ps(), 10_480 * US);
    sine(&mut counter, 1310 * US, 100 * US, 105, 20, 0.);
    assert_eq!(counter.panel().at_ps, Some(11_790 * US));
    assert_eq!(counter.gate_ps(), 1310 * US);
    Ok(())
}

#[test]
fn ac_calibration_can_span_multiple_blocks_then_stream_the_rest_of_a_long_gate()
-> Result<(), String> {
    let mut counter = start(CounterSettings {
        gate_seconds: Some(0.1),
        ..CounterSettings::default()
    })?;
    sine(&mut counter, 0, 10 * MS, 10, 10_000, 1.5);
    let r = reading(&counter)?;
    close(r.frequency_hz, 100.);
    close(r.duty_percent, 50.);
    Ok(())
}

#[test]
fn statistics_use_selected_units_and_clear_does_not_restart_the_gate() -> Result<(), String> {
    for (measure, expected) in [
        (CounterMeasure::Frequency, 10_000.),
        (CounterMeasure::Period, 100e-6),
        (CounterMeasure::Duty, 30.),
        (CounterMeasure::PositiveWidth, 30e-6),
        (CounterMeasure::NegativeWidth, 70e-6),
    ] {
        let settings = CounterSettings {
            measure,
            statistics: true,
            ..dc()
        };
        let mut counter = start(settings)?;
        pulses(&mut counter, 0, 100 * US, 30 * US, 1.);
        let first = counter.panel().statistics.ok_or("No statistics")?;
        close(first.mean, expected);
        close(first.deviation, 0.);
        counter.sample(MS + US, 1.);
        counter.configure(CounterSettings {
            display: CounterDisplay::Curve,
            ..settings
        })?;
        assert_eq!(counter.panel().statistics, Some(first));
        counter.control(CounterControl::Clear)?;
        assert!(counter.panel().statistics.is_none());
        assert!(counter.panel().reading.is_some());
        pulses(&mut counter, MS, 100 * US, 30 * US, 1.);
        assert_eq!(counter.panel().at_ps, Some(2 * MS));
        assert_eq!(counter.panel().statistics.ok_or("stats")?.count, 1);
    }
    Ok(())
}

#[test]
fn bounded_curve_history_does_not_truncate_population_statistics() -> Result<(), String> {
    let mut counter = start(CounterSettings {
        statistics: true,
        ..dc()
    })?;
    for gate in 0..132 {
        let period = if gate % 2 == 0 { 100 * US } else { 200 * US };
        pulses(&mut counter, gate * MS, period, 30 * US, 1.);
    }
    let stats = counter.panel().statistics.ok_or("stats")?;
    assert_eq!(stats.count, 132);
    close(stats.max, 10_000.);
    close(stats.min, 5000.);
    close(stats.mean, 7500.);
    close(stats.deviation, 2500.);
    assert_eq!(stats.history.len(), 128);
    close(stats.history[0], 10_000.);
    close(stats.history[127], 5000.);
    Ok(())
}

#[test]
fn invalid_preferences_are_atomic_and_unchanged_input_preserves_live_gate() -> Result<(), String> {
    let mut counter = start(dc())?;
    counter.sample(0, 1.);
    for invalid in [
        CounterSettings {
            gate_seconds: Some(0.0009),
            ..dc()
        },
        CounterSettings {
            gate_seconds: Some(100.01),
            ..dc()
        },
        CounterSettings {
            gate_seconds: Some(f64::NAN),
            ..dc()
        },
        CounterSettings {
            level_volts: -2.51,
            ..dc()
        },
        CounterSettings {
            sensitivity_percent: 100.1,
            ..dc()
        },
    ] {
        assert!(counter.configure(invalid).is_err());
        assert!(
            Settings {
                counter: invalid,
                ..Settings::default()
            }
            .validate()
            .is_err()
        );
    }
    counter.configure(dc())?;
    counter.connect(true);
    assert!(counter.control(CounterControl::Clear).is_err());
    pulses(&mut counter, 0, 100 * US, 30 * US, 1.);
    close(reading(&counter)?.frequency_hz, 10_000.);
    counter.sample(MS + 1, f64::NAN);
    assert!(counter.panel().reading.is_none());
    counter.control(CounterControl::Off)?;
    assert_eq!(counter.panel().state, CounterState::Off);
    Ok(())
}

#[test]
fn counter_preferences_do_not_restart_outputs_or_use_the_probe_as_a_shunt() -> Result<(), String> {
    let mut device = generator(1)?;
    device.set_enabled(0, true, 0)?;
    device.set_enabled(1, true, 0)?;
    let mut next = device.settings().clone();
    next.counter = dc();
    device.configure(next, MS / 4)?;
    close(source(&device, 0, MS / 4)?, 0.5);
    let channels = device
        .drives(MS / 4)?
        .iter()
        .map(|d| d.connection.channel().channel)
        .collect::<Vec<_>>();
    assert_eq!(channels, [1, 11, 2, 12]);
    device.copy_channel(0, MS / 4)?;
    device.track(Track::Normal, MS / 4)?;
    assert_eq!(device.settings().counter, dc());
    let mut next = device.settings().clone();
    next.channels[0].mode = Mode::Burst;
    next.channels[0].burst.trigger = Trigger::Manual;
    device.configure(next, MS)?;
    device.trigger(0, MS)?;
    let mut next = device.settings().clone();
    next.counter.statistics = true;
    device.configure(next, MS + MS / 4)?;
    close(source(&device, 1, MS + MS / 4)?, 0.5);
    assert_eq!(device.timing(MS + MS / 4)[0].state, State::Running);
    let mut json = serde_json::to_value(device.settings()).map_err(|why| why.to_string())?;
    assert_eq!(json["counter"]["coupling"], "dc");
    assert!(json["counter"].get("state").is_none());
    json.as_object_mut().ok_or("settings")?.remove("counter");
    let old: Settings = serde_json::from_value(json).map_err(|why| why.to_string())?;
    assert_eq!(old.counter, CounterSettings::default());
    Ok(())
}
