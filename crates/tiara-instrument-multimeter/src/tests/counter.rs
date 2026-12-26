use super::*;

fn counter(mode: Mode) -> Result<Meter, String> {
    Meter::new(
        port(1, leads("hi", "lo"))?,
        Settings {
            mode,
            ..Settings::default()
        },
    )
}

fn sample(
    meter: &Meter,
    n: u32,
    step: u64,
    wave: impl Fn(u32) -> f64,
) -> Result<Vec<Frame>, String> {
    let mut clock = Clock::new(CIRCUIT);
    (0..n)
        .map(|i| {
            clock.capture(
                u64::from(i) * step,
                [(meter.connection(), Sample::Volts(wave(i)))],
            )
        })
        .collect()
}

#[test]
fn reciprocal_counter_uses_actual_sine_and_divider_edges_across_windows() -> Result<(), String> {
    let mut hz = counter(Mode::Frequency)?;
    let mut period = counter(Mode::Period)?;
    let sine = sample(&hz, 384, 7_812_500, |i| {
        (TAU * f64::from(i) / 128.0).sin().mul_add(0.5, -4.0)
    })?;
    assert_eq!(hz.update(&sine[..128])?, Reading::Waiting);
    value(hz.update(&sine[128..])?, 1000.0, Unit::Hertz);
    value(period.update(&sine)?, 1.0 / 1000.0, Unit::Seconds);
    assert!(hz.update(&sine).is_err());
    hz.reset();
    period.reset();
    // A 1 kHz pulse train clocks a toggle flip-flop. Only the divided
    // output is wired to HI, with the same sample interval as its source.
    let mut divider = false;
    let mut clock = Clock::new(CIRCUIT);
    let mut frames = Vec::new();
    let input = port(2, leads("driver", "lo"))?;
    for i in 0..768_u64 {
        let pulse = i % 128 < 32;
        if i % 128 == 0 {
            divider = !divider;
        }
        frames.push(clock.capture(
            i * 7_812_500,
            [
                (&input, Sample::Volts(if pulse { 5.0 } else { 0.0 })),
                (
                    hz.connection(),
                    Sample::Volts(if divider { 3.3 } else { 0.0 }),
                ),
            ],
        )?);
    }
    for chunk in frames.chunks(128) {
        hz.update(chunk)?;
        period.update(chunk)?;
    }
    value(hz.reading(), 1000.0 / 2.0, Unit::Hertz);
    value(period.reading(), 2.0 / 1000.0, Unit::Seconds);
    let mut source = Meter::new(
        input,
        Settings {
            mode: Mode::Frequency,
            ..Settings::default()
        },
    )?;
    value(source.update(&frames)?, 1000.0, Unit::Hertz);
    source.set_hold(true);
    let mut other = counter(Mode::Period)?;
    let pulse = sample(&other, 128, 1000, |i| if i % 16 < 4 { 1.0 } else { 0.0 })?;
    value(other.update(&pulse)?, 16e-9, Unit::Seconds);
    value(source.reading(), 1000.0, Unit::Hertz);
    Ok(())
}

#[test]
fn counter_refuses_dc_short_windows_and_undersampling() -> Result<(), String> {
    for rate in [0_u32, 2, 4, 256] {
        let mut meter = counter(Mode::Frequency)?;
        let frames = sample(&meter, 128, 1000, |i| {
            if rate == 0 || i % rate < rate / 2 {
                1.0
            } else {
                0.0
            }
        })?;
        assert_eq!(meter.update(&frames)?, Reading::Waiting);
        meter.set_hold(true);
        assert!(!meter.is_held());
        assert_eq!(meter.statistics().count, 0);
    }
    Ok(())
}
