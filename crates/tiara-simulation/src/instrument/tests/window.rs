use super::*;

#[test]
fn signed_dc_and_ac_statistics_use_the_requested_channel() -> Result<(), String> {
    let v = CIRCUIT.connect(id(CIRCUIT, 1, 0), pair())?;
    let i = CIRCUIT.connect(id(CIRCUIT, 2, 0), Port::Branch("Vsense".into()))?;
    let mut clock = Clock::new(CIRCUIT);
    let mut frames = Vec::new();
    let bias = -1e10;
    for (tick, offset) in [(7, 0.0), (12, 2.0), (17, 0.0), (22, -2.0)] {
        frames.push(clock.capture(
            tick,
            [
                (
                    &v,
                    Sample::Terminal(TerminalReading {
                        volts: bias + offset,
                        amperes: 42.0,
                    }),
                ),
                (&i, Sample::Amperes(-0.5)),
            ],
        )?);
    }
    let voltage = sample_window(&frames, v.channel(), Quantity::Volts)?;
    assert_eq!((voltage.first_ps(), voltage.last_ps()), (7, 22));
    assert!((voltage.mean() - bias).abs() < 1e-6);
    assert!((voltage.ac_rms()? - 2.0 / 2.0_f64.sqrt()).abs() < 1e-6);
    let current = sample_window(&frames, i.channel(), Quantity::Amperes)?;
    assert!((current.mean() + 0.5).abs() < f64::EPSILON);
    assert!(current.ac_rms()?.abs() < f64::EPSILON);
    assert!(sample_window(&frames, v.channel(), Quantity::Amperes).is_err());
    assert!(sample_window(&frames, i.channel(), Quantity::Volts).is_err());
    assert!(sample_window(&frames, id(OTHER, 1, 0), Quantity::Volts).is_err());
    Ok(())
}

#[test]
fn windows_reject_missing_samples_and_nonuniform_time() -> Result<(), String> {
    let connection = CIRCUIT.connect(id(CIRCUIT, 1, 0), pair())?;
    let other = CIRCUIT.connect(id(CIRCUIT, 1, 1), pair())?;
    let window = |frames: &[Frame]| sample_window(frames, connection.channel(), Quantity::Volts);
    let sample =
        |tick, probe: &Connection| Clock::new(CIRCUIT).capture(tick, [(probe, Sample::Volts(1.0))]);
    assert!(window(&[]).is_err());
    let single = window(&[sample(0, &connection)?])?;
    assert!((single.mean() - 1.0).abs() < f64::EPSILON);
    assert!(single.ac_rms().is_err());
    assert!(window(&[sample(0, &connection)?, sample(1, &other)?]).is_err());
    for tick in [0, 1, 3] {
        assert!(
            window(&[
                sample(0, &connection)?,
                sample(1, &connection)?,
                sample(tick, &connection)?
            ])
            .is_err()
        );
    }
    Ok(())
}

#[test]
fn arithmetic_overflow_never_returns_nonfinite_readings() -> Result<(), String> {
    let v = CIRCUIT.connect(id(CIRCUIT, 1, 0), pair())?;
    let mut clock = Clock::new(CIRCUIT);
    let frames = [
        clock.capture(0, [(&v, Sample::Volts(0.0))])?,
        clock.capture(1, [(&v, Sample::Volts(f64::MAX))])?,
        clock.capture(2, [(&v, Sample::Volts(-f64::MAX))])?,
    ];
    let window = |frames: &[Frame]| sample_window(frames, v.channel(), Quantity::Volts);
    assert!(window(&frames[..2])?.ac_rms().is_err());
    assert!(window(&frames[1..]).is_err());
    Ok(())
}
