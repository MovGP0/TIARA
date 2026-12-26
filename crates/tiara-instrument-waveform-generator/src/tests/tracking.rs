use super::{coupling::deviation, *};

#[test]
fn copying_deep_copies_both_directions_without_switching_outputs() -> Result<(), String> {
    let mut device = generator(1)?;
    let mut setup = Settings::default();
    let ch = &mut setup.channels[0];
    ch.shape = Shape::Arbitrary;
    ch.samples = vec![0.8, -0.1, 0., 0.4, -0.9, 0.2, 0.5, -1.];
    ch.sample_rate_hz = Some(8e3);
    ch.load_ohms = Some(50.);
    ch.offset_volts = 1.;
    device.configure(setup, 0)?;
    device.set_enabled(1, true, 0)?;
    device.copy_channel(0, MS)?;
    assert_eq!(device.enabled(), [false, true]);
    let [a, b] = &device.settings().channels;
    assert_eq!(a, b);
    close(source(&device, 1, MS)?, 2.8);
    let mut edit = device.settings().clone();
    edit.channels[1].samples[0] = -0.2;
    device.configure(edit, MS)?;
    close(device.settings().channels[0].samples[0], 0.8);
    device.copy_channel(1, MS + MS / 8)?;
    close(device.settings().channels[0].samples[0], -0.2);
    assert_eq!(device.enabled(), [false, true]);
    close(source(&device, 1, MS + MS / 8)?, 1.9);
    assert!(device.copy_channel(2, 2 * MS).is_err());
    assert!(device.copy_channel(0, 0).is_err());
    Ok(())
}

#[test]
fn inverted_tracking_negates_offset_clipping_and_asymmetric_waveforms() -> Result<(), String> {
    let mut device = generator(1)?;
    let mut setup = Settings::default();
    let ch = &mut setup.channels[0];
    ch.shape = Shape::Ramp;
    ch.duty_percent = 25.;
    ch.offset_volts = 4.;
    ch.amplitude_vpp = 16.;
    device.configure(setup, 0)?;
    device.set_enabled(0, true, 0)?;
    device.track(Track::Invert, MS / 8)?;
    assert_eq!(device.enabled(), [true, false]);
    device.set_enabled(1, true, MS / 4)?;
    close(source(&device, 0, MS / 4)?, 10.);
    close(source(&device, 1, MS / 4)?, -10.);
    close(source(&device, 1, MS)?, 4.);
    let [a, b] = device.preview();
    assert!(a.clipped && b.clipped);
    assert_eq!(a.volts.len(), b.volts.len());
    for (x, y) in a.volts.iter().zip(&b.volts) {
        close(*x, -*y);
    }
    device.track(Track::Normal, MS + MS / 4)?;
    close(source(&device, 1, MS + MS / 4)?, 10.);
    let mut next = device.settings().clone();
    next.channels[0].offset_volts = 1.;
    device.configure(next, MS + MS / 4)?;
    close(source(&device, 1, MS + MS / 4)?, 9.);
    assert_eq!(device.settings().channels[0], device.settings().channels[1]);
    device.track(Track::Off, MS + MS / 2)?;
    let mut next = device.settings().clone();
    next.channels[0].offset_volts = 0.;
    device.configure(next, MS + MS / 2)?;
    close(source(&device, 1, 2 * MS)?, -7.);
    close(source(&device, 0, 2 * MS)?, -8.);
    Ok(())
}

fn triggered(kind: BurstKind, trigger: Trigger, shape: Shape) -> Result<Generator, String> {
    let mut device = generator(1)?;
    let mut settings = Settings::default();
    let wave = &mut settings.channels[0];
    wave.mode = Mode::Burst;
    wave.burst = Burst {
        kind,
        trigger,
        ..Burst::default()
    };
    wave.shape = shape;
    device.configure(settings, 0)?;
    device.track(Track::Normal, 0)?;
    device.set_enabled(1, true, 0)?;
    Ok(device)
}

#[test]
fn ch1_manual_trigger_drives_ch2_alone_and_staggered_switches_join_the_same_run()
-> Result<(), String> {
    let mut device = triggered(BurstKind::Finite, Trigger::Manual, Shape::Sine)?;
    assert_eq!(device.timing(0)[0].state, State::Off);
    assert_eq!(device.timing(0)[1].state, State::Waiting);
    assert!(device.trigger(1, MS).is_err());
    device.trigger(0, MS)?;
    assert_eq!(device.timing(MS)[1].state, State::Running);
    close(source(&device, 1, MS + MS / 4)?, 0.5);
    device.set_enabled(0, true, MS + MS / 4)?;
    close(source(&device, 0, MS + MS / 4)?, 0.5);
    device.set_enabled(1, false, MS + MS / 2)?;
    close(source(&device, 0, MS + 3 * MS / 4)?, -0.5);
    device.set_enabled(1, true, MS + 3 * MS / 4)?;
    assert_eq!(device.timing(2 * MS)[1].state, State::Waiting);
    device.trigger(0, 2 * MS)?;
    let mut ports = device.connections().clone();
    ports[0] = connect(1, 1, "moved")?;
    device.reconnect(ports)?;
    assert_eq!(device.enabled(), [false, true]);
    close(source(&device, 1, 2 * MS + MS / 4)?, 0.5);
    device.reset();
    assert_eq!(device.enabled(), [false, false]);
    assert_eq!(device.settings().track, Track::Normal);
    device.set_enabled(1, true, 0)?;
    assert_eq!(device.timing(0)[1].state, State::Waiting);
    Ok(())
}

#[test]
fn tracked_gate_shares_edges_and_completes_the_last_pulse_on_both_channels() -> Result<(), String> {
    let mut device = triggered(BurstKind::Gated, Trigger::External, Shape::Pulse)?;
    assert!(device.set_external(1, true, 0).is_err());
    device.set_external(0, true, MS)?;
    assert!(device.integration_ticks(MS, 2 * MS)?.contains(&(MS + 6250)));
    device.set_enabled(0, true, MS + MS / 8)?;
    let both = device.timing(MS + MS / 8);
    assert_eq!(both[0], both[1]);
    assert!(both[1].external_high);
    device.set_external(0, false, MS + MS / 4)?;
    let finishing = device.timing(MS + MS / 4);
    assert_eq!(finishing[0].state, State::Finishing);
    assert_eq!(finishing[0], finishing[1]);
    let ticks = device.integration_ticks(MS + MS / 4, 3 * MS)?;
    assert!(ticks.contains(&(2 * MS - 1)));
    assert!(ticks.contains(&(2 * MS)));
    assert_eq!(device.timing(2 * MS)[1].state, State::Waiting);
    Ok(())
}

#[test]
fn tracking_cannot_bypass_ch2_lock_or_conflicting_metadata_in_saved_settings() -> Result<(), String>
{
    let mut device = generator(1)?;
    device.track(Track::Invert, MS)?;
    let saved = device.settings().clone();
    assert!(device.couple(Axis::Phase, deviation(15.), MS).is_err());
    assert!(device.copy_channel(1, MS).is_err());
    assert!(device.track(Track::Off, 0).is_err());
    let mut other = saved.clone();
    other.channels[1].frequency_hz = 300.;
    assert!(other.validate().is_err());
    assert!(device.configure(other, MS).is_err());
    let mut bypass = saved.clone();
    bypass.track = Track::Off;
    assert!(device.configure(bypass, MS).is_err());
    let mut conflict = saved.clone();
    conflict.coupling.phase = deviation(0.);
    assert!(conflict.validate().is_err());
    assert_eq!(device.settings(), &saved);
    let json = serde_json::to_string(&saved).map_err(|why| why.to_string())?;
    let restored: Settings = serde_json::from_str(&json).map_err(|why| why.to_string())?;
    let mut next = generator(2)?;
    next.configure(restored, 0)?;
    next.set_enabled(1, true, 0)?;
    close(source(&next, 1, MS / 4)?, -0.5);
    Ok(())
}
