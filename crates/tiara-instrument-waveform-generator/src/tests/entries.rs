use super::*;

#[test]
fn period_and_voltage_entries_hold_the_other_level_fixed() -> Result<(), String> {
    let mut c = Channel::default();
    c.apply_entry(Entry::PeriodSeconds(0.002))?;
    close(c.frequency_hz, 500.);
    c.apply_entry(Entry::HighVolts(2.5))?;
    close(c.amplitude_vpp, 3.);
    close(c.offset_volts, 1.);
    c.apply_entry(Entry::LowVolts(0.5))?;
    close(c.amplitude_vpp, 2.);
    close(c.offset_volts, 1.5);
    assert_eq!(
        serde_json::json!(Entry::HighVolts(2.5)),
        serde_json::json!({"highVolts":2.5})
    );
    for invalid in [
        Entry::LowVolts(3.),
        Entry::HighVolts(f64::NAN),
        Entry::Dbm(0.),
        Entry::RmsVolts(-1.),
        Entry::PeriodSeconds(0.),
        Entry::WidthSeconds(1.),
    ] {
        let before = c.clone();
        assert!(c.apply_entry(invalid).is_err());
        assert_eq!(c, before);
    }
    Ok(())
}

#[test]
fn rms_and_dbm_preserve_matched_sine_and_square_voltages_and_offset() -> Result<(), String> {
    for (shape, rms) in [(Shape::Sine, 2_f64.sqrt()), (Shape::Square, 2.)] {
        let mut settings = Settings::default();
        settings.channels[0] = Channel {
            shape,
            amplitude_vpp: 4.,
            load_ohms: Some(50.),
            offset_volts: 0.25,
            ..Channel::default()
        };
        let mut d = generator(1)?;
        d.configure(settings.clone(), 0)?;
        d.set_enabled(0, true, 0)?;
        let dbm = 10. * (rms.powi(2) / 0.05).log10();
        close(settings.channels[0].rms_volts().ok_or("Missing RMS")?, rms);
        close(settings.channels[0].dbm().ok_or("Missing power")?, dbm);
        for entry in [Entry::RmsVolts(rms), Entry::Dbm(dbm)] {
            settings.channels[0].amplitude_vpp = 1.;
            settings.channels[0].apply_entry(entry)?;
            d.configure(settings.clone(), 0)?;
            close(matched(&d, MS / 4)?, 2.25);
            close(matched(&d, 3 * MS / 4)?, -1.75);
        }
        let ch = &mut settings.channels[0];
        ch.load_ohms = Some(100.);
        close(
            ch.dbm().ok_or("Missing power")?,
            (-10_f64).mul_add(2_f64.log10(), dbm),
        );
        ch.load_ohms = None;
        assert!(ch.dbm().is_none());
        assert!(ch.apply_entry(Entry::Dbm(0.)).is_err());
    }
    Ok(())
}

#[test]
fn ac_rms_removes_the_mean_and_integrates_each_playback_shape() -> Result<(), String> {
    let mut c = Channel {
        shape: Shape::Square,
        duty_percent: 25.,
        amplitude_vpp: 2.,
        ..Channel::default()
    };
    close(
        c.rms_volts().ok_or("Missing square RMS")?,
        3_f64.sqrt() / 2.,
    );
    c.shape = Shape::Ramp;
    close(c.rms_volts().ok_or("Missing ramp RMS")?, 1. / 3_f64.sqrt());
    c.shape = Shape::Pulse;
    c.rise_seconds = 80e-6;
    c.fall_seconds = 40e-6;
    // 15% of each period is spent on ramps, with mean square 1/3;
    // the rest is at ±1 V. The mean is −0.5 V.
    close(
        c.rms_volts().ok_or("Missing pulse RMS")?,
        (0.85_f64 + 0.15 / 3. - 0.25).sqrt(),
    );
    c.shape = Shape::Arbitrary;
    c.samples = [0., 1.].repeat(4);
    close(
        c.rms_volts().ok_or("Missing triangle RMS")?,
        1. / 12_f64.sqrt(),
    );
    c.sample_rate_hz = Some(1e6);
    close(c.rms_volts().ok_or("Missing point RMS")?, 0.5);
    c.samples.fill(0.3);
    close(c.rms_volts().ok_or("Missing zero RMS")?, 0.);
    assert!(c.apply_entry(Entry::RmsVolts(1.)).is_err());
    for shape in [Shape::Noise, Shape::Dc] {
        c.shape = shape;
        assert!(c.rms_volts().is_none());
        assert!(c.fundamental_hz().is_none());
        assert!(c.apply_entry(Entry::PeriodSeconds(0.1)).is_err());
    }
    Ok(())
}

#[test]
fn legacy_channels_default_to_ten_ns_edges_and_frequency_playback() -> Result<(), String> {
    let mut object = serde_json::json!(Channel::default());
    let channel = object.as_object_mut().ok_or("Missing channel")?;
    for key in [
        "riseSeconds",
        "fallSeconds",
        "sampleRateHz",
        "noiseSeed",
        "harmonics",
        "modulation",
        "sum",
    ] {
        channel.remove(key);
    }
    let old: Channel = serde_json::from_value(object).map_err(|why| why.to_string())?;
    assert_eq!(old, Channel::default());
    Ok(())
}
