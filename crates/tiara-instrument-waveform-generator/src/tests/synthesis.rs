use super::*;

#[test]
fn harmonic_bins_follow_order_selection_amplitude_and_relative_phase() -> Result<(), String> {
    let mut d = generator(1)?;
    let mut settings = Settings::default();
    settings.channels[0].shape = Shape::Harmonic;
    settings.channels[0].load_ohms = Some(50.);
    settings.channels[0].phase_degrees = 15.;
    for (order, h) in (2..=8).zip(&mut settings.channels[0].harmonics.orders) {
        h.enabled = matches!(order, 3 | 8);
        h.amplitude_vpp = 0.1 * f64::from(order);
        h.phase_degrees = f64::from(order) * 10.;
    }
    for (selection, active) in [
        (Selection::Even, vec![2, 4, 6, 8]),
        (Selection::Odd, vec![3, 5, 7]),
        (Selection::All, (2..=8).collect()),
        (Selection::Custom, vec![3, 8]),
    ] {
        settings.channels[0].harmonics.selection = selection;
        d.configure(settings.clone(), 0)?;
        d.set_enabled(0, true, 0)?;
        let mut bins = [(0., 0.); 9];
        for i in 0..64_u32 {
            let volts = matched(&d, u64::from(i) * MS / 64)?;
            for (order, (sin, cos)) in (1..=9).zip(&mut bins) {
                let phase = TAU * f64::from(i * order) / 64.;
                *sin = volts.mul_add(phase.sin() / 32., *sin);
                *cos = volts.mul_add(phase.cos() / 32., *cos);
            }
        }
        for (order, (sin, cos)) in (1..=9).zip(bins) {
            let n = f64::from(order);
            let (peak, phase) = if order == 1 {
                (0.5, 15_f64.to_radians())
            } else if active.contains(&order) {
                (0.05 * n, (25. * n).to_radians())
            } else {
                (0., 0.)
            };
            close(sin, peak * phase.cos());
            close(cos, peak * phase.sin());
        }
    }
    Ok(())
}

#[test]
fn harmonic_ceilings_and_fixed_rms_contributions_limit_atomic_edits() -> Result<(), String> {
    let mut c = Channel {
        shape: Shape::Harmonic,
        frequency_hz: 25e6 / 8.,
        ..Channel::default()
    };
    c.validate()?;
    c.frequency_hz += 1.;
    assert!(c.validate().is_err());
    c.harmonics.selection = Selection::Custom;
    c.frequency_hz = 10e6;
    c.validate()?;
    c.harmonics.orders[0].amplitude_vpp = 2.;
    assert!(c.apply_entry(Entry::RmsVolts(0.5)).is_err());
    c.apply_entry(Entry::RmsVolts(1.))?;
    close(c.amplitude_vpp, 2.);
    c.frequency_hz += 1.;
    assert!(c.validate().is_err());
    c.frequency_hz = 1e3;
    c.harmonics.orders[5].amplitude_vpp = f64::NAN;
    assert!(c.validate().is_err());
    c.harmonics.orders[5].amplitude_vpp = 0.;
    c.harmonics.orders[5].phase_degrees = 361.;
    assert!(c.validate().is_err());
    Ok(())
}

#[test]
fn indexed_noise_is_bounded_repeatable_and_channel_local() -> Result<(), String> {
    let mut d = generator(1)?;
    let mut settings = Settings::default();
    for channel in &mut settings.channels {
        channel.shape = Shape::Noise;
        channel.load_ohms = Some(50.);
        channel.amplitude_vpp = 2.;
        channel.offset_volts = 0.25;
    }
    d.configure(settings.clone(), 0)?;
    d.set_enabled(0, true, 0)?;
    d.set_enabled(1, true, 0)?;
    assert_eq!(d.max_step_ps()?, Some(20_000));
    let [a, b] = d.preview();
    assert_ne!(a, b);
    let mut low = 0;
    let mut high = 0;
    for (i, &sample) in (0..).zip(&a.volts) {
        assert!((-0.75..=1.25).contains(&sample));
        low += i32::from(sample < -0.5);
        high += i32::from(sample > 1.);
        let tick = i * 20_000;
        close(matched(&d, tick)?, sample);
        close(matched(&d, tick + 19_999)?, sample);
        close(matched(&d, tick)?, sample);
    }
    assert!(low > 5 && high > 5);
    let before = source(&d, 1, MS)?;
    settings.channels[0].noise_seed = 99;
    d.configure(settings, MS)?;
    close(source(&d, 1, MS)?, before);
    assert_ne!(d.preview()[0], a);
    assert_eq!(d.preview()[1], b);
    d.sync(2 * MS)?;
    close(matched(&d, 2 * MS)?, d.preview()[0].volts[0]);
    Ok(())
}
