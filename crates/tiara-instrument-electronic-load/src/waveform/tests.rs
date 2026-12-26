use super::*;

fn reading(amperes: f64) -> Reading {
    Reading {
        state: State::Cc,
        volts: 5.,
        amperes,
        watts: 5. * amperes,
        ohms: (amperes > 0.).then_some(5. / amperes),
        trip: None,
    }
}

#[test]
fn pause_only_freezes_the_selected_display_and_marks_missing_data() -> Result<(), String> {
    let mut w = Waveform::default();
    let s = Settings::default();
    w.observe(0, reading(1.));
    assert!(w.history.is_none());
    assert!(w.control(Control::Paused(true), &s).is_err());
    w.control(Control::Enabled(true), &s)?;
    w.observe(10, reading(1.));
    w.observe(10, reading(2.));
    let before = w.panel().samples;
    assert_eq!(before.len(), 1);
    let mut other = w.clone();
    w.control(Control::Paused(true), &s)?;
    w.observe(20, reading(2.));
    other.observe(20, reading(2.));
    assert_eq!(w.panel().samples, before);
    assert_eq!(other.panel().samples.len(), 2);
    w.control(Control::Paused(false), &s)?;
    w.observe(30, reading(3.));
    assert!(w.panel().samples[1].gap);
    w.observe(1, reading(4.));
    assert_eq!(w.panel().samples.len(), 1);
    w.control(Control::Enabled(false), &s)?;
    assert!(w.history.is_none());
    Ok(())
}

#[test]
fn fast_and_roll_windows_clip_by_time_even_while_paused() -> Result<(), String> {
    let mut w = Waveform::default();
    let mut settings = Settings::default();
    let fast = View {
        mode: Mode::Fast,
        seconds: 0.002,
        quantity: Quantity::Voltage,
    };
    assert!(w.control(Control::View(fast), &settings).is_err());
    w.control(Control::Enabled(true), &settings)?;
    w.control(
        Control::View(View {
            seconds: 288_000.,
            ..View::default()
        }),
        &settings,
    )?;
    for tick in [0, 1, 1_000_000_000, 2_000_000_001] {
        w.observe(tick, reading(1.));
    }
    w.control(Control::Paused(true), &settings)?;
    settings.dynamic = true;
    w.control(Control::View(fast), &settings)?;
    assert_eq!(w.panel().samples.len(), 3);
    assert_eq!(w.panel().samples[0].at_ps, 1);
    assert!(
        w.control(
            Control::View(View {
                quantity: Quantity::Power,
                ..fast
            }),
            &settings
        )
        .is_err()
    );
    assert!(
        w.control(
            Control::View(View {
                seconds: 0.003,
                ..fast
            }),
            &settings
        )
        .is_err()
    );
    settings.dynamic = false;
    w.reconfigure(&settings);
    assert_eq!(w.panel().view.mode, Mode::Roll);
    assert_eq!(w.panel().samples.len(), 4);
    assert!(
        w.control(
            Control::View(View {
                seconds: 7.,
                ..View::default()
            }),
            &settings
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn dense_scroll_keeps_extrema_across_compression_and_drops_expired_points() -> Result<(), String> {
    let mut w = Waveform::default();
    w.control(Control::Enabled(true), &Settings::default())?;
    for tick in 0..8192 {
        w.observe(tick, reading(if tick == 131 { 5. } else { 1. }));
    }
    let points = w.panel().samples;
    assert!(points.len() <= LIMIT);
    assert!(points.iter().any(|p| p.at_ps == 131));
    assert!(points.windows(2).all(|pair| pair[0].at_ps < pair[1].at_ps));
    let span = picoseconds(8.)?;
    w.observe(span + 131, reading(1.));
    assert_eq!(w.panel().samples[0].at_ps, 131);
    w.observe(span + 132, reading(1.));
    assert!(w.panel().samples[0].at_ps > 131);
    Ok(())
}
