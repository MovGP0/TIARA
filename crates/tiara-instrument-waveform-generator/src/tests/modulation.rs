use super::*;

pub(super) fn carrier(kind: ModulationKind) -> Channel {
    Channel {
        mode: Mode::Modulation,
        modulation: Modulation {
            kind,
            rate_hz: 250.,
            ..Modulation::default()
        },
        amplitude_vpp: 2.,
        load_ohms: Some(50.),
        ..Channel::default()
    }
}

pub(super) fn running(channel: Channel) -> Result<Generator, String> {
    let mut device = generator(1)?;
    device.configure(
        Settings {
            channels: [channel, Channel::default()],
            ..Settings::default()
        },
        0,
    )?;
    device.set_enabled(0, true, 0)?;
    Ok(device)
}

#[test]
fn am_envelope_scales_signed_inputs_and_suppresses_the_carrier() -> Result<(), String> {
    let mut c = carrier(ModulationKind::Am);
    c.phase_degrees = 90.;
    for (depth, suppressed, expected) in [
        (0., false, [0.5, 0.5, 0.5, 0.5]),
        (100., false, [0.5, 1., 0.5, 0.]),
        (120., false, [0.5, 1.1, 0.5, -0.1]),
        (100., true, [0., 1., 0., -1.]),
    ] {
        c.modulation.suppressed = suppressed;
        c.modulation.depth_percent = depth;
        let d = running(c.clone())?;
        let preview = &d.preview()[0];
        close(preview.duration_seconds, 8e-3);
        for (i, sample) in (0_usize..).zip(expected) {
            close(matched(&d, i as u64 * MS)?, sample);
            close(preview.volts[i * 128], sample);
        }
    }
    c.modulation.source = Source::External;
    c.modulation.external_volts = vec![5., -2.5];
    let d = running(c)?;
    for (t, sample) in [(0, 1.), (MS, -0.5), (2 * MS, 1.)] {
        close(matched(&d, t)?, sample);
    }
    Ok(())
}

#[test]
fn changing_an_external_level_preserves_phase_but_changing_the_rate_restarts() -> Result<(), String>
{
    let mut c = carrier(ModulationKind::Am);
    c.modulation.source = Source::External;
    c.modulation.external_volts = vec![5.];
    let mut d = running(c)?;
    let mut settings = d.settings().clone();
    close(matched(&d, MS / 4)?, 1.);
    settings.channels[0].modulation.external_volts[0] = 0.;
    d.configure(settings.clone(), MS / 4)?;
    close(matched(&d, MS / 4)?, 0.5);
    settings.channels[0].modulation.external_rate_hz = 2000.;
    d.configure(settings, MS / 4)?;
    close(matched(&d, MS / 4)?, 0.);
    Ok(())
}

#[test]
fn fm_allows_one_extra_kilohertz_with_reduced_sine_amplitude() -> Result<(), String> {
    let mut c = carrier(ModulationKind::Fm);
    c.frequency_hz = 25e6;
    c.amplitude_vpp = 4.;
    c.phase_degrees = 90.;
    let limited = running(c.clone())?;
    assert!(limited.preview()[0].clipped);
    close(matched(&limited, 0)?, 1.);
    c.modulation.deviation_hz = 1001.;
    assert!(c.validate().is_err());
    c.frequency_hz -= 1.;
    close(matched(&running(c.clone())?, 0)?, 1.);
    c.modulation.deviation_hz = 1.;
    close(matched(&running(c)?, 0)?, 2.);
    Ok(())
}

#[test]
fn pwm_needs_only_carrier_resolution_for_a_fast_table() -> Result<(), String> {
    let mut c = carrier(ModulationKind::Pwm);
    c.shape = Shape::Pulse;
    c.modulation.waveform = ModWave::Arbitrary;
    c.modulation.rate_hz = 1e6;
    c.samples = vec![1.; 16_384];
    let d = running(c)?;
    assert_eq!(d.max_step_ps()?, Some(MS / 64));
    close(d.preview()[0].duration_seconds, 0.002);
    close(matched(&d, 3 * MS / 5)?, 1.);
    Ok(())
}

#[test]
fn fm_integrates_each_internal_wave_and_the_fraction_of_an_arbitrary_segment() -> Result<(), String>
{
    let mut c = carrier(ModulationKind::Fm);
    c.modulation.deviation_hz = 250.;
    // At 1 ms the carrier has advanced exactly one cycle. The modulator
    // has advanced a quarter-cycle, and deviation/rate = 1.
    for (waveform, area) in [
        (ModWave::Sine, 1. / TAU),
        (ModWave::Square, 0.25),
        (ModWave::Triangle, -0.125),
        (ModWave::UpRamp, -0.1875),
        (ModWave::DownRamp, 0.1875),
    ] {
        c.modulation.waveform = waveform;
        let d = running(c.clone())?;
        close(matched(&d, MS)?, (TAU * area).sin());
        close(matched(&d, 4 * MS)?, 0.);
    }
    c.modulation.waveform = ModWave::Arbitrary;
    c.samples = [0., 1.].repeat(4);
    let d = running(c.clone())?;
    // The first half-step area is a triangle of height 1/2 and base 1/16.
    close(matched(&d, MS / 4)?, (TAU * (0.25 + 1. / 64.)).sin());
    // Each repetition adds half a turn to the carrier.
    close(matched(&d, 4 * MS + MS / 4)?, -matched(&d, MS / 4)?);
    c.samples = vec![0.25; 16_384];
    let d = running(c)?;
    close(matched(&d, MS)?, (TAU / 16.).sin());
    Ok(())
}

#[test]
fn external_fm_is_history_independent_and_pm_is_relative_to_start_phase() -> Result<(), String> {
    let mut c = carrier(ModulationKind::Fm);
    c.modulation.source = Source::External;
    c.modulation.external_volts = vec![5., -2.5];
    c.modulation.deviation_hz = 250.;
    c.phase_degrees = 30.;
    let d = running(c.clone())?;
    // 1.25 cycles then 0.875 cycles; a retry at an earlier time reuses
    // exactly the same programmed phase and consumes no state.
    for (i, cycles) in [(2, 2.125), (1, 1.25), (3, 3.375), (1, 1.25), (4, 4.25)] {
        close(matched(&d, i * MS)?, (TAU * (cycles + 1. / 12.)).sin());
    }
    c.modulation.kind = ModulationKind::Pm;
    let d = running(c)?;
    close(matched(&d, 0)?, 120_f64.to_radians().sin());
    close(matched(&d, MS)?, (-15_f64).to_radians().sin());
    Ok(())
}

#[test]
fn pwm_samples_at_the_rising_edge_and_preserves_a_complete_pulse_between_updates()
-> Result<(), String> {
    let mut c = carrier(ModulationKind::Pwm);
    c.shape = Shape::Pulse;
    c.rise_seconds = 40e-6;
    c.fall_seconds = 80e-6;
    c.modulation.rate_hz = 500.;
    c.modulation.waveform = ModWave::Square;
    c.modulation.external_rate_hz = 2000.;
    c.modulation.external_volts = vec![5., -5., -5., 5.];
    for input in [Source::Internal, Source::External] {
        c.modulation.source = input;
        let d = running(c.clone())?;
        let view = &d.preview()[0];
        let times = view.times_seconds.as_ref().ok_or("Missing PWM corners")?;
        // Widths are 700 and 300 µs. Their falling midpoints lag the
        // rising edge by a further 25 µs due to the leading ramp.
        for us in [25_u32, 725, 1025, 1325] {
            let at = u64::from(us) * 1_000_000;
            close(matched(&d, at)?, 0.);
            let index = times
                .iter()
                .position(|time| (time / 1e-6 - f64::from(us)).abs() < 1e-7)
                .ok_or("Missing midpoint")?;
            close(view.volts[index], 0.);
        }
        close(matched(&d, 600_000_000)?, 1.);
        close(matched(&d, 1_600_000_000)?, -1.);
    }
    c.modulation.width_deviation_seconds = 400e-6;
    assert!(c.validate().is_err()); // 100 µs × 0.625 cannot accommodate an 80 µs edge.
    c.modulation.width_deviation_seconds = 500e-6;
    assert!(c.validate().is_err());
    Ok(())
}

#[test]
fn noise_modulation_repeats_a_seeded_sequence_and_keeps_channel_phase_local() -> Result<(), String>
{
    let mut c = carrier(ModulationKind::Fm);
    c.modulation.waveform = ModWave::Noise;
    c.modulation.deviation_hz = 125.;
    let mut d = running(c.clone())?;
    let rate = 32. * c.modulation.rate_hz;
    let mut turns = 0.;
    for i in 0..64_u32 {
        let v = c.modulation.value(&c, f64::from(i) / rate);
        assert!((-1.0..=1.).contains(&v));
        turns = v.mul_add(125. / rate, turns + 1000. / rate);
        close(matched(&d, u64::from(i + 1) * MS / 8)?, (TAU * turns).sin());
    }
    let before = matched(&d, MS / 8)?;
    let mut settings = d.settings().clone();
    settings.channels[1].frequency_hz = 1e6;
    settings.channels[0].amplitude_vpp = 1.;
    d.configure(settings, MS / 8)?;
    close(matched(&d, MS / 8)?, before / 2.);
    Ok(())
}

#[test]
fn carrier_matrix_and_modulation_limits_reject_bad_edits_before_commit() -> Result<(), String> {
    for kind in [
        ModulationKind::Am,
        ModulationKind::Fm,
        ModulationKind::Pm,
        ModulationKind::Pwm,
        ModulationKind::Ask,
        ModulationKind::Fsk,
        ModulationKind::Psk,
    ] {
        for shape in [
            Shape::Sine,
            Shape::Square,
            Shape::Ramp,
            Shape::Pulse,
            Shape::Arbitrary,
            Shape::Harmonic,
            Shape::Dc,
            Shape::Noise,
        ] {
            let c = Channel {
                shape,
                ..carrier(kind)
            };
            let expected = if kind == ModulationKind::Pwm {
                shape == Shape::Pulse
            } else {
                matches!(
                    shape,
                    Shape::Sine | Shape::Square | Shape::Ramp | Shape::Arbitrary
                )
            };
            assert_eq!(c.validate().is_ok(), expected, "{shape:?}, {kind:?}");
        }
    }
    let mut c = carrier(ModulationKind::Am);
    c.modulation.rate_hz = 0.002;
    c.modulation.external_rate_hz = 1e6;
    let mut d = running(c)?;
    let old = d.settings().clone();
    for invalid in [
        Modulation {
            rate_hz: 1e-3,
            ..Modulation::default()
        },
        Modulation {
            external_rate_hz: 1e6 + 1.,
            ..Modulation::default()
        },
        Modulation {
            depth_percent: 120.1,
            ..Modulation::default()
        },
        Modulation {
            external_volts: vec![5.01],
            ..Modulation::default()
        },
        Modulation {
            bits: vec![],
            ..Modulation::default()
        },
        Modulation {
            kind: ModulationKind::Fm,
            deviation_hz: 1001.,
            ..Modulation::default()
        },
        Modulation {
            kind: ModulationKind::Pm,
            deviation_degrees: 361.,
            ..Modulation::default()
        },
    ] {
        let mut next = old.clone();
        next.channels[0].modulation = invalid;
        assert!(d.configure(next, MS).is_err());
        assert_eq!(d.settings(), &old);
    }
    Ok(())
}
