use super::modulation::running;
use super::*;

fn sum(source: Shape) -> Channel {
    Channel {
        amplitude_vpp: 2.,
        load_ohms: Some(50.),
        offset_volts: 0.125,
        sum: Sum {
            enabled: true,
            source,
            frequency_hz: 3000.,
            ratio_percent: 25.,
        },
        ..Channel::default()
    }
}

#[test]
fn two_tones_apply_load_scaling_and_offset_once_and_can_be_switched_independently()
-> Result<(), String> {
    let mut d = running(sum(Shape::Sine))?;
    let mut bins = [0.; 5];
    let mut mean = 0.;
    for i in 0..64_u32 {
        let v = matched(&d, u64::from(i) * MS / 64)?;
        mean += v / 64.;
        for (bin, order) in bins.iter_mut().zip(1..=5) {
            let phase = TAU * f64::from(i * order) / 64.;
            *bin = v.mul_add(phase.sin() / 32., *bin);
        }
    }
    close(mean, 0.125);
    for (got, want) in bins.into_iter().zip([1., 0., 0.25, 0., 0.]) {
        close(got, want);
    }
    assert_eq!(d.max_step_ps()?, Some(5_208_333));
    close(matched(&d, MS / 4)?, 0.875);
    close(d.preview()[0].volts[128], 0.875);
    let mut settings = d.settings().clone();
    settings.channels[0].sum.enabled = false;
    d.configure(settings, MS / 4)?;
    close(matched(&d, MS / 4)?, 1.125);
    assert_eq!(d.max_step_ps()?, Some(MS / 64));
    Ok(())
}

#[test]
fn summing_uses_all_five_source_shapes_and_clips_at_the_terminal_rails() -> Result<(), String> {
    for (shape, value) in [
        (Shape::Square, -1.),
        (Shape::Ramp, 0.),
        (Shape::Arbitrary, -1.),
    ] {
        let d = running(sum(shape))?;
        close(matched(&d, MS / 4)?, 0.25_f64.mul_add(value, 1.125));
    }
    let noise = running(sum(Shape::Noise))?;
    let v = matched(&noise, MS / 4)?;
    assert!((0.875..=1.375).contains(&v));
    close(matched(&noise, MS / 4)?, v);
    let mut c = sum(Shape::Sine);
    c.sum.frequency_hz = 1000.;
    c.sum.ratio_percent = 100.;
    c.amplitude_vpp = 6.;
    let d = running(c)?;
    close(matched(&d, MS / 4)?, 5.);
    assert!(d.preview()[0].clipped);
    Ok(())
}

#[test]
fn sum_requires_continuous_frequency_playback_and_a_supported_source() {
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
            ..sum(Shape::Sine)
        };
        assert_eq!(
            c.validate().is_ok(),
            !matches!(shape, Shape::Dc | Shape::Noise)
        );
        let source = sum(shape);
        assert_eq!(
            source.validate().is_ok(),
            matches!(
                shape,
                Shape::Sine | Shape::Square | Shape::Ramp | Shape::Noise | Shape::Arbitrary
            )
        );
    }
    for mode in [Mode::Modulation, Mode::Burst, Mode::Sweep] {
        assert!(
            Channel {
                mode,
                ..sum(Shape::Sine)
            }
            .validate()
            .is_err()
        );
    }
    let mut c = sum(Shape::Ramp);
    c.sum.frequency_hz = 500_001.;
    assert!(c.validate().is_err());
    c.sum.frequency_hz = 500_000.;
    c.sum.ratio_percent = 101.;
    assert!(c.validate().is_err());
    c.sum.ratio_percent = 0.;
    assert!(c.validate().is_ok());
    c.shape = Shape::Arbitrary;
    c.sample_rate_hz = Some(1e6);
    assert!(c.validate().is_err());
}
