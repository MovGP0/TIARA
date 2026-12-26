use super::*;

fn wired() -> Result<(Generator, ChannelId), String> {
    let mut device = generator(1)?;
    assert!(device.set_lf_enabled(true, 0).is_err());
    let channel = ChannelId {
        channel: 2,
        ..device.connection().channel()
    };
    device.reconnect_lf(CIRCUIT.connect(
        channel,
        Port::Terminals([Some("lf".into()), Some("0".into())]),
    )?)?;
    device.set_lf_enabled(true, 0)?;
    Ok((device, channel))
}

#[test]
fn lf_and_rf_share_time_but_preserve_independent_phase_and_enable() -> Result<(), String> {
    let (mut device, lf) = wired()?;
    let rf = device.connection().channel();
    let mut circuit = DcCircuit::new(
        CIRCUIT,
        Netlist {
            lines: vec!["Rrf in 0 50".into(), "Rlf lf 0 50".into()],
            ..Netlist::default()
        },
    );
    let mut settings = device.settings().clone();
    settings.lf.frequency_hz = 200_000.;
    settings.lf.volts = 3.;
    device.configure(settings.clone(), 0)?;
    assert_eq!(device.max_step_ps()?, Some(78_125));
    let solo = circuit.apply(&device.drives(1_250_000)?)?;
    close(solo.terminal(lf).ok_or("Missing LF")?.volts, 3.);
    device.set_enabled(true, 1_250_000)?;
    assert_eq!(device.max_step_ps()?, Some(15_625));
    close(
        device.lowest_hz(1_250_000)?.ok_or("Missing rate")?,
        200_000.,
    );
    let both = circuit.apply(&device.drives(1_500_000)?)?;
    close(
        both.terminal(rf).ok_or("Missing RF")?.volts,
        (2. * 50. * 1e-4_f64).sqrt(),
    );
    close(
        both.terminal(lf).ok_or("Missing LF")?.volts,
        3. * (0.3 * TAU).sin(),
    );
    device.sync(2_000_000)?;
    close(
        circuit
            .apply(&device.drives(3_750_000)?)?
            .terminal(lf)
            .ok_or("Missing LF")?
            .volts,
        -3.,
    );
    settings.lf.waveform = Wave::Square;
    settings.lf.frequency_hz = 20_000.;
    device.configure(settings, 4_000_000)?;
    for (tick, want) in [(4_250_000, 3.), (29_250_000, -3.)] {
        let both = circuit.apply(&device.drives(tick)?)?;
        close(both.terminal(rf).ok_or("Missing RF")?.volts, 0.1);
        close(both.terminal(lf).ok_or("Missing LF")?.volts, want);
    }
    device.reconnect_lf(CIRCUIT.connect(lf, Port::Terminals([None, None]))?)?;
    assert!(!device.lf_enabled() && device.enabled());
    assert!(device.set_lf_enabled(true, 30_000_000).is_err());
    device.reset();
    assert!(!device.driving());
    Ok(())
}

#[test]
fn signed_dc_is_matched_and_invalid_changes_leave_lf_live() -> Result<(), String> {
    let (mut device, lf) = wired()?;
    let mut circuit = DcCircuit::new(
        CIRCUIT,
        Netlist {
            lines: vec!["Rlf lf 0 100".into()],
            ..Netlist::default()
        },
    );
    let mut settings = device.settings().clone();
    settings.lf.frequency_hz = 0.;
    for dc in [-3., 0., 3.] {
        settings.lf.volts = dc;
        device.configure(settings.clone(), 10)?;
        assert_eq!(device.max_step_ps()?, None);
        assert_eq!(device.lowest_hz(10)?, None);
        let sample = circuit.apply(&device.drives(10)?)?;
        close(
            sample.terminal(lf).ok_or("Missing LF")?.volts,
            2. * dc * 100. / 150.,
        );
    }
    assert!(device.set_lf_enabled(false, 9).is_err());
    for (waveform, frequency_hz, volts) in [
        (Wave::Square, 20_001., 1.),
        (Wave::Sine, 200_001., 1.),
        (Wave::Sine, 1., -1.),
        (Wave::Square, 0., -3.1),
        (Wave::Square, -1., 1.),
        (Wave::Sine, 0., 3.1),
    ] {
        let mut bad = settings.clone();
        bad.lf = LowFrequency {
            waveform,
            frequency_hz,
            volts,
        };
        assert!(device.configure(bad, 11).is_err());
        assert_eq!(device.settings().lf, settings.lf);
        assert!(device.lf_enabled());
    }
    Ok(())
}

#[test]
fn old_profile_supplies_defaults_for_new_controls() -> Result<(), serde_json::Error> {
    let mut json = serde_json::to_value(Settings::default())?;
    if let Some(fields) = json.as_object_mut() {
        for name in ["lf", "scan", "level", "train"] {
            assert!(fields.remove(name).is_some());
        }
    }
    let old: Settings = serde_json::from_value(json)?;
    assert_eq!(
        serde_json::to_value(old)?,
        serde_json::to_value(Settings::default())?
    );
    Ok(())
}
