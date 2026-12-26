use super::*;

fn output(
    kind: BurstKind,
    trigger: Trigger,
    falling: bool,
    shape: Shape,
) -> Result<Generator, String> {
    let mut device = generator(1)?;
    let mut settings = Settings::default();
    let wave = &mut settings.channels[0];
    wave.mode = Mode::Burst;
    wave.shape = shape;
    wave.burst = Burst {
        kind,
        trigger,
        falling,
        idle: Idle::Bottom,
        ..Burst::default()
    };
    device.configure(settings, 0)?;
    device.set_enabled(0, true, 0)?;
    Ok(device)
}

#[test]
fn manual_delay_and_exact_two_cycles_return_to_the_selected_idle() -> Result<(), String> {
    let mut device = output(BurstKind::Finite, Trigger::Manual, false, Shape::Square)?;
    let mut settings = device.settings().clone();
    let wave = &mut settings.channels[0];
    wave.burst.delay_seconds = 0.0005;
    wave.burst.idle = Idle::Center;
    wave.burst_cycles = 2;
    wave.burst_period_seconds = 1e-6; // ignored on manual trigger
    device.configure(settings, 0)?;
    let display = &device.preview()[0];
    close(display.duration_seconds, 0.0045);
    close(display.volts[0], 0.);
    close(display.volts[2], 0.5);
    assert_eq!(device.timing(0)[0].state, State::Waiting);
    assert!(device.trigger(2, 0).is_err());
    device.trigger(0, MS / 2)?;
    assert!(device.trigger(0, MS / 2 + 1).is_err());
    assert!(device.trigger(0, MS / 2 - 1).is_err());
    assert_eq!(
        device.integration_ticks(MS / 2, 10 * MS)?,
        [MS - 1, MS, 3 * MS - 1, 3 * MS]
    );
    for (tick, state, v) in [
        (MS - 1, State::Delay, 0.),
        (MS, State::Running, 0.5),
        (2 * MS - 1, State::Running, -0.5),
        (2 * MS, State::Running, 0.5),
        (3 * MS - 1, State::Running, -0.5),
        (3 * MS, State::Waiting, 0.),
        (12 * MS, State::Waiting, 0.),
    ] {
        assert_eq!(device.timing(tick)[0].state, state);
        close(source(&device, 0, tick)?, v);
    }
    device.trigger(0, 12 * MS)?;
    assert_eq!(device.timing(12 * MS)[0].state, State::Delay);
    Ok(())
}

#[test]
fn both_gate_polarities_complete_the_current_cycle_and_reopening_preserves_phase()
-> Result<(), String> {
    for low in [false, true] {
        let mut device = output(BurstKind::Gated, Trigger::External, low, Shape::Sine)?;
        assert_eq!(
            device.timing(0)[0].state,
            if low { State::Running } else { State::Waiting }
        );
        device.set_external(0, !low, 0)?;
        device.set_external(0, low, MS / 4)?;
        assert_eq!(device.timing(MS / 4)[0].state, State::Finishing);
        close(source(&device, 0, MS / 4)?, 0.5);
        assert_eq!(device.integration_ticks(MS / 4, 2 * MS)?, [MS - 1, MS]);
        device.set_external(0, !low, MS / 2)?;
        assert_eq!(device.timing(MS)[0].state, State::Running);
        close(source(&device, 0, 3 * MS / 4)?, -0.5);
        device.set_external(0, low, MS + 1)?;
        assert_eq!(device.timing(2 * MS - 1)[0].state, State::Finishing);
        assert_eq!(device.timing(2 * MS)[0].state, State::Waiting);
        close(source(&device, 0, 2 * MS)?, -0.5);
        device.set_external(0, !low, 3 * MS)?;
        device.set_external(0, low, 4 * MS)?;
        assert_eq!(device.timing(4 * MS)[0].state, State::Waiting);
    }
    Ok(())
}

#[test]
fn gated_noise_stops_immediately_and_infinite_burst_runs_until_reset() -> Result<(), String> {
    let mut noise = output(BurstKind::Gated, Trigger::External, false, Shape::Noise)?;
    assert_eq!(noise.max_step_ps()?, None);
    noise.set_external(0, true, 0)?;
    assert!(noise.max_step_ps()?.is_some());
    close(source(&noise, 0, 0)?, noise.preview()[0].volts[0]);
    noise.set_external(0, false, 1234)?;
    assert_eq!(noise.max_step_ps()?, None);
    assert_eq!(noise.timing(1234)[0].state, State::Waiting);
    close(source(&noise, 0, 1234)?, -0.5);
    let mut device = output(BurstKind::Infinite, Trigger::External, true, Shape::Pulse)?;
    assert!(device.integration_ticks(0, MS)?.is_empty());
    device.set_external(0, true, 0)?;
    device.set_external(0, false, MS)?;
    assert_eq!(device.timing(200 * MS)[0].state, State::Running);
    close(source(&device, 0, 200 * MS + MS / 4)?, 0.5);
    assert!(
        device
            .integration_ticks(200 * MS, 201 * MS)?
            .contains(&(200 * MS + 6250))
    );
    device.set_external(0, true, 201 * MS)?;
    device.reset();
    assert_eq!(device.timing(0)[0].state, State::Off);
    assert!(!device.timing(0)[0].external_high);
    assert!(device.set_external(0, true, 0).is_err());
    device.set_enabled(0, true, 0)?;
    assert_eq!(device.timing(0)[0].state, State::Waiting);
    Ok(())
}

#[test]
fn idle_levels_use_carrier_phase_and_load_compensation() -> Result<(), String> {
    let mut device = output(BurstKind::Finite, Trigger::Manual, false, Shape::Sine)?;
    let mut settings = device.settings().clone();
    let ch = &mut settings.channels[0];
    ch.phase_degrees = 90.;
    ch.offset_volts = 1.;
    ch.amplitude_vpp = 2.;
    ch.load_ohms = Some(50.);
    ch.burst.idle_point = 8192;
    for (idle, volts) in [
        (Idle::First, 2.),
        (Idle::Center, 1.),
        (Idle::Top, 2.),
        (Idle::Bottom, 0.),
        (Idle::Point, 0.),
    ] {
        settings.channels[0].burst.idle = idle;
        device.configure(settings.clone(), 0)?;
        close(source(&device, 0, 0)?, volts * 2.);
    }
    Ok(())
}

#[test]
fn linked_period_expands_internal_spacing_and_delay_shifts_the_entire_train() -> Result<(), String>
{
    let mut device = output(BurstKind::Finite, Trigger::Internal, false, Shape::Square)?;
    let mut settings = device.settings().clone();
    let wave = &mut settings.channels[0];
    wave.burst.delay_seconds = 0.05;
    wave.apply_entry(Entry::PeriodSeconds(0.02))?;
    close(wave.burst_period_seconds, 0.020_001);
    let before = wave.clone();
    assert!(wave.apply_entry(Entry::PeriodSeconds(500.)).is_err());
    assert_eq!(*wave, before);
    device.configure(settings, 0)?;
    let start = 50 * MS;
    let next = start + 20 * MS + 1_000_000;
    assert_eq!(device.timing(start - 1)[0].state, State::Delay);
    assert_eq!(device.timing(start)[0].state, State::Running);
    assert_eq!(device.timing(next - 1)[0].state, State::Waiting);
    assert_eq!(device.timing(next)[0].state, State::Running);
    close(source(&device, 0, next)?, 0.5);
    Ok(())
}

#[test]
fn legacy_profiles_keep_long_periodic_trains_with_no_transient_state() -> Result<(), String> {
    let mut old = serde_json::to_value(Settings::default()).map_err(|e| e.to_string())?;
    let wave = old["channels"][0].as_object_mut().ok_or("no channel")?;
    wave.remove("sweep");
    wave.remove("burst");
    wave.insert("mode".into(), "burst".into());
    wave.insert("burstCycles".into(), 1_000_000.into());
    wave.insert("frequencyHz".into(), 1e6.into());
    wave.insert("burstPeriodSeconds".into(), 2.0.into());
    let restored: Settings = serde_json::from_value(old).map_err(|e| e.to_string())?;
    restored.validate()?;
    assert_eq!(restored.channels[0].burst, Burst::default());
    assert_eq!(restored.channels[0].sweep, Sweep::default());
    let json = serde_json::to_value(&restored).map_err(|e| e.to_string())?;
    assert!(json["channels"][0].get("externalHigh").is_none());
    assert_eq!(json["channels"][0]["burstCycles"], 1_000_000);
    let mut device = generator(7)?;
    device.configure(restored, 0)?;
    device.set_enabled(0, true, 0)?;
    assert_eq!(device.timing(1000 * MS - 1)[0].state, State::Running);
    assert_eq!(device.timing(1000 * MS)[0].state, State::Waiting);
    assert_eq!(device.timing(2000 * MS)[0].state, State::Running);
    Ok(())
}

#[test]
fn timing_changes_clear_only_the_affected_trigger_and_levels_leave_runs_alone() -> Result<(), String>
{
    let mut device = output(BurstKind::Infinite, Trigger::Manual, false, Shape::Sine)?;
    let mut settings = device.settings().clone();
    settings.channels[1] = settings.channels[0].clone();
    settings.channels[1].burst.trigger = Trigger::External;
    device.configure(settings.clone(), 0)?;
    device.set_enabled(1, true, 0)?;
    device.trigger(0, 0)?;
    device.set_external(1, true, 0)?;
    settings.channels[0].amplitude_vpp = 2.;
    settings.channels[1].offset_volts = 1.;
    device.configure(settings.clone(), MS / 4)?;
    close(source(&device, 0, MS / 4)?, 1.);
    close(source(&device, 1, MS / 4)?, 1.5);
    settings.channels[0].burst.delay_seconds = 0.1;
    device.configure(settings, MS / 2)?;
    let snapshot = device.timing(MS / 2);
    assert_eq!(snapshot[0].state, State::Waiting);
    assert_eq!(snapshot[1].state, State::Running);
    assert!(snapshot[1].external_high);
    device.set_enabled(1, false, MS)?;
    device.set_enabled(1, true, MS)?;
    assert_eq!(device.timing(MS)[1].state, State::Waiting);
    assert!(!device.timing(MS)[1].external_high);
    Ok(())
}

#[test]
fn burst_validation_enforces_source_carrier_and_delay_rules() {
    let gated = Burst {
        kind: BurstKind::Gated,
        trigger: Trigger::External,
        ..Burst::default()
    };
    for burst in [
        Burst {
            trigger: Trigger::Manual,
            ..gated
        },
        Burst {
            delay_seconds: 0.01,
            ..gated
        },
        Burst {
            kind: BurstKind::Infinite,
            ..Burst::default()
        },
        Burst {
            idle_point: 16384,
            ..Burst::default()
        },
        Burst {
            delay_seconds: 100.01,
            ..Burst::default()
        },
    ] {
        assert!(
            Channel {
                mode: Mode::Burst,
                burst,
                ..Channel::default()
            }
            .validate()
            .is_err()
        );
    }
    assert!(output(BurstKind::Finite, Trigger::Manual, false, Shape::Noise).is_err());
    assert!(output(BurstKind::Infinite, Trigger::Manual, false, Shape::Sine).is_ok());
}
