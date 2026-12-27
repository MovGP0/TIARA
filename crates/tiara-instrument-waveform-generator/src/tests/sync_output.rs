use super::*;

const US: u64 = 1_000_000;

fn ports() -> Result<[Connection; 2], String> {
    Ok([connect(1, 4, "s1")?, connect(1, 5, "s2")?])
}

fn wired(ch: Channel) -> Result<Generator, String> {
    let mut device = generator(1)?;
    device.configure(
        Settings {
            channels: [ch, Channel::default()],
            ..Settings::default()
        },
        0,
    )?;
    device.connect_sync(ports()?)?;
    device.set_enabled(0, true, 0)?;
    Ok(device)
}

fn ttl(device: &Generator, i: u16, t: u64) -> Result<Option<f64>, String> {
    Ok(device
        .drives(t)?
        .iter()
        .find_map(|drive| match drive.element {
            DcElement::Amperes(current) if drive.connection.channel().channel == 4 + i => {
                Some(-50. * current)
            }
            _ => None,
        }))
}

fn check(device: &Generator, values: &[(u64, bool)]) -> Result<(), String> {
    for &(tick, high) in values {
        assert_eq!(
            ttl(device, 0, tick)?,
            Some(if high { 5. } else { 0. }),
            "tick {tick}"
        );
    }
    Ok(())
}

#[test]
fn legacy_generator_without_sync_pairs_and_invalid_connections_remain_safe() -> Result<(), String> {
    let mut device = generator(1)?;
    let mut json = serde_json::to_value(Settings::default()).map_err(|why| why.to_string())?;
    let outputs = json
        .as_object_mut()
        .ok_or("settings")?
        .remove("syncOutputs")
        .ok_or("sync")?;
    assert_eq!(outputs[0]["enabled"], true);
    assert_eq!(outputs[1]["delaySeconds"], 0.);
    assert!(serde_json::from_value::<SyncOutput>(serde_json::json!({"typo":1})).is_err());
    let old: Settings = serde_json::from_value(json).map_err(|why| why.to_string())?;
    assert_eq!(old.sync_outputs, [SyncOutput::default(); 2]);
    device.configure(old, 0)?;
    device.set_enabled(0, true, 0)?;
    assert_eq!(device.sync_connected(), [false, false]);
    assert_eq!(device.drives(0)?.len(), 2);
    assert!(device.integration_ticks(0, MS)?.is_empty());
    let [a, b] = ports()?;
    let open = CIRCUIT.connect(a.channel(), Port::Terminals([Some("s1".into()), None]))?;
    let short = connect(1, 5, "0")?;
    device.connect_sync([open, short])?;
    assert_eq!(device.sync_connected(), [false, false]);
    device.connect_sync(ports()?)?;
    assert!(
        device
            .connect_sync([connect(2, 4, "s1")?, b.clone()])
            .is_err()
    );
    assert!(device.connect_sync([b.clone(), a.clone()]).is_err());
    let bad = CIRCUIT.connect(a.channel(), Port::Digital(1))?;
    assert!(device.connect_sync([bad, b]).is_err());
    assert_eq!(device.sync_connected(), [true, true]);
    check(&device, &[(0, true)])?;
    assert_eq!(ttl(&device, 1, 0)?, None);
    Ok(())
}

#[test]
fn physical_drives_have_independent_fifty_ohm_shunts_and_preserve_switches() -> Result<(), String> {
    let mut device = wired(Channel::default())?;
    device.set_enabled(1, true, 0)?;
    let drives = device.drives(0)?;
    let ids = drives
        .iter()
        .map(|d| d.connection.channel().channel)
        .collect::<Vec<_>>();
    assert_eq!(ids, [1, 11, 4, 14, 2, 12, 5, 15]);
    let mut circuit = DcCircuit::new(
        CIRCUIT,
        netlist(&[
            "R1 input 0 1k",
            "R2 second 0 1k",
            "R3 s1 0 50",
            "R4 s2 0 950",
        ]),
    );
    let frame = circuit.apply(&drives)?;
    for (port, volts) in ports()?.iter().zip([2.5, 4.75]) {
        close(
            frame.terminal(port.channel()).ok_or("sync port")?.volts,
            volts,
        );
    }
    device.set_sync_output(
        0,
        SyncOutput {
            enabled: false,
            inverted: true,
            delay_seconds: 0.,
        },
    )?;
    check(&device, &[(0, false), (MS / 2, false)])?;
    assert_eq!(ttl(&device, 1, 0)?, Some(5.));
    device.set_enabled(0, false, MS)?;
    assert_eq!(ttl(&device, 0, MS)?, None);
    assert_eq!(ttl(&device, 1, MS)?, Some(5.));
    Ok(())
}

#[test]
fn delay_and_polarity_use_carrier_clock_without_rearming_outputs() -> Result<(), String> {
    let mut device = wired(Channel::default())?;
    let output = SyncOutput {
        delay_seconds: 0.00025,
        ..SyncOutput::default()
    };
    device.set_sync_output(0, output)?;
    check(
        &device,
        &[
            (0, false),
            (MS / 4 - 1, false),
            (MS / 4, true),
            (3 * MS / 4 - 1, true),
            (3 * MS / 4, false),
            (5 * MS / 4, true),
        ],
    )?;
    let ticks = device.integration_ticks(0, 5 * MS / 4)?;
    assert_eq!(
        ticks,
        [
            MS / 4 - 1,
            MS / 4,
            3 * MS / 4 - 1,
            3 * MS / 4,
            5 * MS / 4 - 1,
            5 * MS / 4
        ]
    );
    close(source(&device, 0, MS / 4)?, 0.5);
    device.set_sync_output(
        0,
        SyncOutput {
            inverted: true,
            ..output
        },
    )?;
    check(&device, &[(MS / 4, false), (3 * MS / 4, true)])?;
    close(source(&device, 0, MS / 4)?, 0.5);
    device.sync(MS)?;
    check(&device, &[(MS, true), (5 * MS / 4, false)])?;
    device.set_sync_output(
        0,
        SyncOutput {
            delay_seconds: 0.001,
            ..output
        },
    )?;
    check(&device, &[(2 * MS - 1, false), (2 * MS, true)])?;
    Ok(())
}

#[test]
fn high_frequency_square_and_pulse_follow_duty_and_actual_midpoint_crossings() -> Result<(), String>
{
    let mut square = wired(Channel {
        shape: Shape::Square,
        frequency_hz: 100_000.,
        duty_percent: 25.,
        ..Channel::default()
    })?;
    check(&square, &[(0, true), (5 * US - 1, true), (5 * US, false)])?;
    let mut settings = square.settings().clone();
    settings.channels[0].frequency_hz = 1e6;
    square.configure(settings, 0)?;
    check(
        &square,
        &[(0, true), (US / 4 - 1, true), (US / 4, false), (US, true)],
    )?;
    square.set_sync_output(
        0,
        SyncOutput {
            delay_seconds: 100e-9,
            ..SyncOutput::default()
        },
    )?;
    check(
        &square,
        &[
            (US / 10 - 1, false),
            (US / 10, true),
            (US / 2, true),
            (3 * US / 5, false),
        ],
    )?;
    let pulse = wired(Channel {
        shape: Shape::Pulse,
        frequency_hz: 1e6,
        duty_percent: 25.,
        rise_seconds: 100e-9,
        fall_seconds: 40e-9,
        ..Channel::default()
    })?;
    // 10–90 % rise 100 ns implies 50 % at 62.5 ns.
    check(
        &pulse,
        &[
            (0, false),
            (62_499, false),
            (62_500, true),
            (312_499, true),
            (312_500, false),
        ],
    )?;
    let ticks = pulse.integration_ticks(0, US)?;
    for t in [62_499, 62_500, 312_499, 312_500] {
        assert!(ticks.contains(&t));
    }
    Ok(())
}

#[test]
fn ramp_uses_offset_crossings_and_harmonic_and_point_playback_follow_fundamental()
-> Result<(), String> {
    let ramp = wired(Channel {
        shape: Shape::Ramp,
        frequency_hz: 500e3,
        duty_percent: 20.,
        offset_volts: 4.,
        ..Channel::default()
    })?;
    check(
        &ramp,
        &[
            (0, false),
            (US / 5 - 1, false),
            (US / 5, true),
            (6 * US / 5 - 1, true),
            (6 * US / 5, false),
        ],
    )?;
    for (shape, sample_rate_hz) in [
        (Shape::Harmonic, None),
        (Shape::Arbitrary, Some(8e6)),
        (Shape::Sine, None),
    ] {
        let device = wired(Channel {
            shape,
            sample_rate_hz,
            frequency_hz: if sample_rate_hz.is_some() { 1000. } else { 1e6 },
            phase_degrees: 90.,
            ..Channel::default()
        })?;
        check(
            &device,
            &[
                (0, true),
                (US / 4 - 1, true),
                (US / 4, false),
                (3 * US / 4, true),
            ],
        )?;
    }
    Ok(())
}

#[test]
fn external_routes_and_nonperiodic_carriers_have_no_driver_or_shunt() -> Result<(), String> {
    for wave in [
        Channel {
            shape: Shape::Noise,
            ..Channel::default()
        },
        Channel {
            shape: Shape::Dc,
            ..Channel::default()
        },
        Channel {
            mode: Mode::Modulation,
            modulation: Modulation {
                source: Source::External,
                ..Modulation::default()
            },
            ..Channel::default()
        },
        Channel {
            mode: Mode::Sweep,
            sweep: Sweep {
                trigger: Trigger::External,
                ..Sweep::default()
            },
            ..Channel::default()
        },
        Channel {
            mode: Mode::Burst,
            burst: Burst {
                trigger: Trigger::External,
                ..Burst::default()
            },
            ..Channel::default()
        },
        Channel {
            mode: Mode::Burst,
            burst: Burst {
                trigger: Trigger::External,
                kind: BurstKind::Gated,
                ..Burst::default()
            },
            ..Channel::default()
        },
    ] {
        assert!(!wave.sync_available());
        assert!(!wave.sync_delay_allowed());
        let mut device = wired(wave)?;
        assert_eq!(device.drives(0)?.len(), 2);
        assert!(device.set_sync_output(0, SyncOutput::default()).is_err());
        device.set_sync_output(
            0,
            SyncOutput {
                enabled: false,
                ..SyncOutput::default()
            },
        )?;
        let mut next = device.settings().clone();
        next.sync_outputs[0].enabled = true;
        assert!(device.configure(next, 0).is_err());
        assert_eq!(ttl(&device, 0, 0)?, None);
    }
    Ok(())
}

#[test]
fn a_stopped_counter_still_reserves_ch2_until_switched_off() -> Result<(), String> {
    let mut device = wired(Channel::default())?;
    device.set_enabled(1, true, 0)?;
    let mut counter = Counter::default();
    counter.connect(true);
    for command in [
        CounterControl::Run,
        CounterControl::Single,
        CounterControl::Stop,
    ] {
        counter.control(command)?;
        device.set_counter_enabled(counter.enabled());
        assert_eq!(device.sync_available(), [true, false]);
        assert_eq!(ttl(&device, 0, 0)?, Some(5.));
        assert_eq!(ttl(&device, 1, 0)?, None);
        assert!(device.set_sync_output(1, SyncOutput::default()).is_err());
    }
    counter.control(CounterControl::Off)?;
    device.set_counter_enabled(counter.enabled());
    assert_eq!(ttl(&device, 1, 0)?, Some(5.));
    Ok(())
}

#[test]
fn all_internal_modulations_follow_the_modulator_including_pwm() -> Result<(), String> {
    for kind in [
        ModulationKind::Am,
        ModulationKind::Fm,
        ModulationKind::Pm,
        ModulationKind::Pwm,
        ModulationKind::Ask,
        ModulationKind::Fsk,
        ModulationKind::Psk,
    ] {
        let wave = Channel {
            mode: Mode::Modulation,
            shape: if kind == ModulationKind::Pwm {
                Shape::Pulse
            } else {
                Shape::Sine
            },
            modulation: Modulation {
                kind,
                rate_hz: 100_000.,
                ..Modulation::default()
            },
            ..Channel::default()
        };
        assert!(wave.sync_available());
        assert!(!wave.sync_delay_allowed());
        let device = wired(wave)?;
        check(
            &device,
            &[
                (0, true),
                (5 * US - 1, true),
                (5 * US, false),
                (10 * US, true),
            ],
        )?;
        let ticks = device.integration_ticks(0, 10 * US)?;
        for expected in [5 * US - 1, 5 * US, 10 * US - 1, 10 * US] {
            assert!(ticks.contains(&expected), "{kind:?} missing {expected}");
        }
        assert!(
            device
                .max_step_ps()?
                .is_some_and(|step| step <= 10 * US / 8)
        );
    }
    Ok(())
}

#[test]
fn sweep_half_repeat_differs_from_an_explicit_linear_log_or_step_mark() -> Result<(), String> {
    for (kind, marker_hz, fall) in [
        (SweepKind::Log, None, 4 * MS),
        (SweepKind::Linear, Some(3000.), 3 * MS),
        (SweepKind::Log, Some(3000.), 4 * MS),
        (SweepKind::Step, Some(4700.), 3 * MS),
    ] {
        let wave = Channel {
            mode: Mode::Sweep,
            frequency_hz: 1000.,
            stop_hz: 9000.,
            sweep_seconds: 0.004,
            sweep: Sweep {
                kind,
                marker_hz,
                start_hold_seconds: 0.002,
                stop_hold_seconds: 0.001,
                return_seconds: 0.001,
                points: 3,
                ..Sweep::default()
            },
            ..Channel::default()
        };
        // Three equal step dwells put the closest point, 5 kHz, at
        // 2 ms + 4 ms / 3. Count the first tick on or after the boundary.
        let fall = if kind == SweepKind::Step {
            2 * MS + (4 * MS).div_ceil(3)
        } else {
            fall
        };
        let device = wired(wave)?;
        check(
            &device,
            &[
                (0, true),
                (fall - 1, true),
                (fall, false),
                (8 * MS - 1, false),
                (8 * MS, true),
            ],
        )?;
        let ticks = device.integration_ticks(0, 8 * MS)?;
        for t in [fall - 1, fall, 8 * MS - 1, 8 * MS] {
            assert!(ticks.contains(&t));
        }
    }
    Ok(())
}

#[test]
fn manual_scan_and_burst_stop_driving_high_until_the_next_trigger() -> Result<(), String> {
    for wave in [
        Channel {
            mode: Mode::Sweep,
            sweep_seconds: 0.004,
            sweep: Sweep {
                trigger: Trigger::Manual,
                ..Sweep::default()
            },
            ..Channel::default()
        },
        Channel {
            mode: Mode::Burst,
            burst_cycles: 2,
            burst: Burst {
                trigger: Trigger::Manual,
                ..Burst::default()
            },
            ..Channel::default()
        },
    ] {
        let mut device = wired(wave)?;
        check(&device, &[(0, false), (MS, false)])?;
        device.trigger(0, MS)?;
        check(
            &device,
            &[
                (MS, true),
                (3 * MS - 1, true),
                (3 * MS, false),
                (13 * MS, false),
            ],
        )?;
        device.trigger(0, 13 * MS)?;
        check(&device, &[(13 * MS, true)])?;
    }
    Ok(())
}

#[test]
fn delayed_burst_envelopes_and_infinite_basic_sync_share_the_analog_origin() -> Result<(), String> {
    let mut device = wired(Channel {
        mode: Mode::Burst,
        burst_cycles: 2,
        burst: Burst {
            delay_seconds: 0.001,
            ..Burst::default()
        },
        ..Channel::default()
    })?;
    check(
        &device,
        &[
            (MS - 1, false),
            (MS, true),
            (3 * MS - 1, true),
            (3 * MS, false),
            (11 * MS, true),
        ],
    )?;
    let mut changed = device.settings().clone();
    changed.channels[0].burst.kind = BurstKind::Infinite;
    changed.channels[0].burst.trigger = Trigger::Manual;
    device.configure(changed, 12 * MS)?;
    device.trigger(0, 12 * MS)?;
    check(
        &device,
        &[
            (13 * MS - 1, false),
            (13 * MS, true),
            (13 * MS + MS / 2, false),
            (15 * MS, true),
        ],
    )?;
    Ok(())
}

#[test]
fn invalid_delays_are_atomic_while_carrier_edits_clear_only_obsolete_values() -> Result<(), String>
{
    let mut device = wired(Channel::default())?;
    let delay = SyncOutput {
        delay_seconds: 0.00075,
        ..SyncOutput::default()
    };
    device.set_sync_output(0, delay)?;
    assert!(device.set_sync_output(2, delay).is_err());
    for delay_seconds in [-1e-12, 0.0011, f64::NAN] {
        let bad = SyncOutput {
            delay_seconds,
            ..delay
        };
        assert!(device.set_sync_output(0, bad).is_err());
        let mut settings = device.settings().clone();
        settings.sync_outputs[0] = bad;
        assert!(settings.validate().is_err());
        assert!(device.configure(settings, 0).is_err());
        assert_eq!(device.settings().sync_outputs[0], delay);
    }
    let mut settings = device.settings().clone();
    settings.channels[0].frequency_hz = 500.;
    device.configure(settings, 0)?;
    assert_eq!(device.settings().sync_outputs[0], delay);
    let mut settings = device.settings().clone();
    settings.channels[0].frequency_hz = 2000.;
    device.configure(settings, 0)?;
    assert_eq!(device.settings().sync_outputs[0], SyncOutput::default());
    device.set_sync_output(
        0,
        SyncOutput {
            delay_seconds: 0.0002,
            ..delay
        },
    )?;
    let mut settings = device.settings().clone();
    settings.channels[0].mode = Mode::Burst;
    device.configure(settings, 0)?;
    assert_eq!(device.settings().sync_outputs[0], SyncOutput::default());
    assert!(device.set_sync_output(0, delay).is_err());
    Ok(())
}

#[test]
fn copy_and_inverted_track_keep_independent_sync_polarity_and_delay() -> Result<(), String> {
    let mut device = wired(Channel::default())?;
    let second = SyncOutput {
        enabled: true,
        inverted: true,
        delay_seconds: 0.0002,
    };
    device.set_sync_output(1, second)?;
    device.copy_channel(0, 0)?;
    assert_eq!(device.settings().sync_outputs[1], second);
    device.track(Track::Invert, 0)?;
    device.set_enabled(1, true, 0)?;
    assert_eq!(ttl(&device, 1, MS / 4)?, Some(0.));
    let mut settings = device.settings().clone();
    settings.channels[0].frequency_hz = 10_000.;
    device.configure(settings, 0)?;
    assert_eq!(
        device.settings().sync_outputs[1],
        SyncOutput {
            delay_seconds: 0.,
            ..second
        }
    );
    device.set_sync_output(1, SyncOutput::default())?;
    assert_eq!(ttl(&device, 0, 25 * US)?, ttl(&device, 1, 25 * US)?);
    close(source(&device, 0, 25 * US)?, 0.5);
    close(source(&device, 1, 25 * US)?, -0.5);
    Ok(())
}

#[test]
fn split_windows_retain_absolute_ordinals_for_fractional_ticks_and_bound_work() -> Result<(), String>
{
    let device = wired(Channel {
        frequency_hz: 3e6,
        ..Channel::default()
    })?;
    let ticks = device.integration_ticks(0, US)?;
    assert_eq!(
        ticks,
        [
            166_666, 166_667, 333_333, 333_334, 499_999, 500_000, 666_666, 666_667, 833_333,
            833_334, 999_999, 1_000_000
        ]
    );
    let mut split = device.integration_ticks(0, 456_789)?;
    split.extend(device.integration_ticks(456_789, US)?);
    assert_eq!(split, ticks);
    check(
        &device,
        &[
            (166_666, true),
            (166_667, false),
            (333_333, false),
            (333_334, true),
            (US, true),
        ],
    )?;
    assert!(device.integration_ticks(0, LAST_TICK).is_err());
    Ok(())
}
