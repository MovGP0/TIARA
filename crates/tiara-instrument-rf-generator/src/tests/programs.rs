use super::*;

fn step(manner: Manner, down: bool, triangle: bool, logarithmic: bool) -> Settings {
    Settings {
        frequency_hz: 1e6,
        stop_hz: 4e6,
        sweep: true,
        program: Some(Box::new(Sweep {
            manner,
            down,
            triangle,
            sequence: Sequence::Step {
                points: 3,
                dwell_seconds: 0.02,
                stop_dbm: 10.,
                logarithmic,
            },
        })),
        ..Settings::default()
    }
}

fn volts(source: &Generator, time: u64) -> Result<f64, String> {
    let DcElement::Amperes(amps) = source.drives(time)?[0].element else {
        return Err("Missing RF current".into());
    };
    Ok(-amps * OUTPUT_OHMS / 2.)
}

#[test]
fn logarithmic_down_triangle_holds_each_endpoint_and_delivers_matched_power() -> Result<(), String>
{
    let mut device = generator(1)?;
    let mut circuit = DcCircuit::new(
        CIRCUIT,
        Netlist {
            lines: vec!["Rload in 0 50".into()],
            ..Netlist::default()
        },
    );
    device.configure(step(Manner::Both, true, true, true), 0)?;
    device.set_enabled(true, 100)?;
    for (index, hz, peak_ps, watts) in [
        (0_u64, 4e6, 62_500, 0.01),
        (1, 2e6, 125_000, 1e-3),
        (2, 1e6, 250_000, 1e-4),
        (3, 2e6, 125_000, 1e-3),
        (4, 4e6, 62_500, 0.01),
    ] {
        let start = 100 + index * 20_000_000_000;
        close(device.frequency_hz(start)?, hz);
        close(device.frequency_hz(start + 19_999_999_999)?, hz);
        let solution = circuit.apply(&device.drives(start + peak_ps)?)?;
        let peak = solution
            .terminal(device.connection().channel())
            .ok_or("Missing terminal")?
            .volts;
        close(peak * peak / 100., watts);
    }
    close(device.frequency_hz(200_000_000_000)?, 4e6);
    Ok(())
}

#[test]
fn single_axis_steps_and_unequal_list_times_preserve_carrier_phase() -> Result<(), String> {
    let mut device = generator(1)?;
    device.configure(step(Manner::Frequency, false, false, false), 0)?;
    close(device.frequency_hz(20_000_000_000)?, 2.5e6);
    close(device.level_dbm(40_000_000_000)?, -10.);
    device.configure(step(Manner::Level, false, false, false), 0)?;
    close(device.frequency_hz(40_000_000_000)?, 1e6);
    close(device.level_dbm(40_000_000_000)?, 10.);
    assert!(step(Manner::Level, false, false, true).validate().is_err());
    let mut settings = step(Manner::Both, false, false, false);
    let list = |last| Sequence::List {
        rows: vec![
            Point {
                frequency_hz: 10_012.5,
                level_dbm: -10.,
                dwell_seconds: 0.02,
            },
            Point {
                frequency_hz: 20e3,
                level_dbm: 0.,
                dwell_seconds: 0.03,
            },
            Point {
                frequency_hz: last,
                level_dbm: -20.,
                dwell_seconds: 0.04,
            },
        ],
    };
    let plan = settings.program.as_mut().ok_or("Missing plan")?;
    plan.sequence = list(1.5e9 + 1.);
    assert!(settings.validate().is_err());
    settings.program.as_mut().ok_or("Missing plan")?.sequence = list(1.5e9);
    device.configure(settings, 0)?;
    device.set_enabled(true, 0)?;
    // The first point contributes 200.25 turns before the level step.
    close(volts(&device, 20_000_000_000)?, 0.1_f64.sqrt());
    close(device.frequency_hz(49_999_999_999)?, 20e3);
    close(device.frequency_hz(50_000_000_000)?, 1.5e9);
    Ok(())
}

#[test]
fn internal_rate_endpoints_and_external_ac_dc_coupling_are_distinct() -> Result<(), String> {
    let mut source = generator(1)?;
    let mut s = Settings {
        modulation_enabled: true,
        depth_percent: 100.,
        ..Settings::default()
    };
    for mode in [Modulation::Am, Modulation::Fm, Modulation::Pm] {
        s.modulation = mode;
        for (wave, high) in [(Wave::Sine, 100e3), (Wave::Square, 20e3)] {
            s.analog.waveform = wave;
            for (rate, accepted) in [
                (9.999, false),
                (10., true),
                (high, true),
                (high + 0.001, false),
            ] {
                s.modulation_hz = rate;
                assert_eq!(s.validate().is_ok(), accepted);
            }
        }
    }
    s.modulation = Modulation::Am;
    s.modulation_hz = 10e3;
    source.configure(s.clone(), 0)?;
    source.set_enabled(true, 0)?;
    let peak = s.matched_rms_volts() * SQRT_2;
    close(volts(&source, 250_000)?, 2. * peak);
    close(volts(&source, 50_250_000)?, 0.);
    for (coupling, multiplier) in [(Coupling::Ac, 1.5), (Coupling::Dc, 2.)] {
        s.analog.external = Some(External {
            waveform: Wave::Square,
            frequency_hz: 1e3,
            volts_pp: 0.5,
            offset_volts: 0.25,
            coupling,
        });
        source.configure(s.clone(), 0)?;
        close(volts(&source, 250_000)?, peak * multiplier);
    }
    Ok(())
}

#[test]
fn fm_integrates_deviation_and_pm_offsets_the_angle() -> Result<(), String> {
    let mut source = generator(1)?;
    let mut s = Settings {
        modulation_enabled: true,
        modulation: Modulation::Fm,
        deviation_hz: 50e3,
        analog: Analog {
            waveform: Wave::Square,
            external: None,
        },
        ..Settings::default()
    };
    let peak = s.matched_rms_volts() * SQRT_2;
    source.configure(s.clone(), 0)?;
    source.set_enabled(true, 0)?;
    // Count RF zero crossings during both constant-frequency halves.
    for (offset, expected) in [(0_u64, 1.05e6), (50_000_000, 0.95e6)] {
        let mut crossings = Vec::new();
        let mut prior = volts(&source, offset)?;
        for i in 1_u32..5000 {
            let value = volts(&source, offset + u64::from(i) * 10_000)?;
            if prior < 0. && value >= 0. {
                crossings.push(f64::from(i) - value / (value - prior));
            }
            prior = value;
        }
        let measured = 40. / ((crossings[40] - crossings[0]) * 1e-8);
        assert!((measured - expected).abs() < 1.);
    }
    s.modulation = Modulation::Pm;
    source.configure(s, 0)?;
    close(volts(&source, 0)?, peak);
    close(volts(&source, 50_000_000)?, -peak);
    Ok(())
}

#[test]
fn pulse_edges_trigger_delay_gate_and_off_state_use_exact_ticks() -> Result<(), String> {
    let mut device = generator(1)?;
    let mut s = Settings {
        modulation: Modulation::Pulse,
        modulation_enabled: true,
        pulse: Pulse {
            period_seconds: 1e-6,
            width_seconds: 300e-9,
            output: true,
            ..Pulse::default()
        },
        ..Settings::default()
    };
    device.configure(s.clone(), 0)?;
    assert!(device.drives(250_000)?.is_empty());
    assert_eq!(device.pulse_status(250_000)?.output, Some(true));
    device.set_enabled(true, 0)?;
    let peak = s.matched_rms_volts() * SQRT_2;
    close(volts(&device, 250_000)?, peak);
    close(volts(&device, 750_000)?, 0.);
    assert!(device.pulse_status(299_999)?.gate);
    assert!(!device.pulse_status(300_000)?.gate);
    assert!(device.pulse_status(1_000_000)?.gate);
    s.pulse.trigger = Trigger::External;
    device.configure(s.clone(), 0)?;
    device.event(Event::TriggerIn(true), 100)?;
    assert!(!device.pulse_status(10_099)?.gate);
    assert!(device.pulse_status(10_100)?.gate);
    device.event(Event::TriggerIn(true), 10_200)?;
    assert!(!device.pulse_status(310_100)?.gate);
    assert!(device.event(Event::Key, 10_201).is_err());
    s.pulse.trigger = Trigger::Gate;
    device.configure(s.clone(), 1_000_000)?;
    close(volts(&device, 1_250_000)?, 0.);
    device.event(Event::TriggerIn(true), 1_250_000)?;
    close(volts(&device, 1_250_000)?, peak);
    s.pulse.external = true;
    device.configure(s, 1_250_000)?;
    device.event(Event::PulseIn(true), 1_250_000)?;
    close(volts(&device, 1_750_000)?, -peak);
    assert_eq!(device.pulse_status(1_750_000)?.output, None);
    assert!(device.event(Event::PulseIn(false), 0).is_err());
    Ok(())
}

#[test]
fn pulse_monitor_keeps_pending_falling_edge_and_manual_triggers_fire_once() -> Result<(), String> {
    let mut device = generator(1)?;
    let mut s = Settings {
        modulation: Modulation::Pulse,
        modulation_enabled: true,
        pulse: Pulse {
            trigger: Trigger::External,
            inverse: true,
            width_seconds: 10e-9,
            ..Pulse::default()
        },
        ..Settings::default()
    };
    device.configure(s.clone(), 0)?;
    device.event(Event::TriggerIn(true), 0)?;
    assert!(!device.pulse_status(10_000)?.gate);
    device.event(Event::TriggerIn(false), 20_000)?;
    s.pulse.output = true;
    device.configure(s.clone(), 25_000)?;
    assert_eq!(device.pulse_status(29_999)?.output, Some(false));
    assert_eq!(device.pulse_status(30_000)?.output, Some(true));
    assert_eq!(device.pulse_status(40_000)?.output, Some(false));
    for (trigger, event, time) in [
        (Trigger::Key, Event::Key, 50_000),
        (Trigger::Bus, Event::Bus, 100_000),
    ] {
        s.pulse.trigger = trigger;
        device.configure(s.clone(), time)?;
        assert!(!device.pulse_status(time)?.gate);
        device.event(event, time)?;
        assert!(device.pulse_status(time)?.gate);
        assert!(!device.pulse_status(time + 10_000)?.gate);
        assert!(!device.pulse_status(time + 100_000_000)?.gate);
    }
    Ok(())
}

#[test]
fn pulse_width_off_time_and_modulated_sweep_limits_are_enforced() {
    let mut s = Settings {
        modulation: Modulation::Pulse,
        modulation_enabled: true,
        ..Settings::default()
    };
    for (period, width, valid) in [
        (40., 10., true),
        (40., 30., true),
        (40., 31., false),
        (39., 10., false),
        (50., 9., false),
    ] {
        s.pulse.period_seconds = period * 1e-9;
        s.pulse.width_seconds = width * 1e-9;
        assert_eq!(s.validate().is_ok(), valid);
    }
    for (kind, boundary) in [
        (Modulation::Pulse, 0.05),
        (Modulation::Am, 0.03),
        (Modulation::Pm, 0.2),
        (Modulation::Fm, 0.2),
    ] {
        let mut settings = step(Manner::Both, false, false, false);
        settings.modulation_enabled = true;
        settings.modulation = kind;
        for (dwell, valid) in [(boundary, true), (boundary - 0.001, false)] {
            settings.program = Some(Box::new(Sweep {
                manner: Manner::Both,
                down: false,
                triangle: false,
                sequence: Sequence::Step {
                    points: 2,
                    dwell_seconds: dwell,
                    stop_dbm: 0.,
                    logarithmic: false,
                },
            }));
            assert_eq!(settings.validate().is_ok(), valid);
        }
    }
}
