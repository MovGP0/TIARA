use super::*;
use tiara_simulation::instrument::{
    ChannelId, CircuitId, Connection, InstrumentId, Port, TerminalReading,
};

fn channel(number: u16) -> Result<Connection, String> {
    let circuit = CircuitId(37);
    let instrument = InstrumentId {
        circuit,
        instance: 1,
    };
    circuit.connect(
        ChannelId {
            instrument,
            channel: number,
        },
        Port::Terminals([Some(format!("out{number}")), Some("0".into())]),
    )
}

fn supply() -> Result<Supply, String> {
    let mut device = Supply::new([channel(1)?, channel(2)?, channel(3)?])?;
    device.set_all(true)?;
    Ok(device)
}

fn sample(device: &mut Supply, tick: u64, ohms: f64) -> Result<(), String> {
    let again = device.observe(tick, |id| {
        let load = [ohms, 20., 50.][usize::from(id.channel - 1)];
        Some(TerminalReading {
            volts: 5.,
            amperes: -5. / load,
        })
    })?;
    assert!(!again);
    Ok(())
}

fn analyze(
    device: &mut Supply,
    channel: u8,
    quantity: Quantity,
    first: u32,
    last: u32,
) -> Result<Analysis, String> {
    device.record(Control::Analyze(Window {
        channel,
        quantity,
        start_seconds: first,
        end_seconds: last,
    }))?;
    device
        .recorder()
        .analysis
        .ok_or_else(|| "No statistics".into())
}

#[test]
fn irregular_polling_preserves_the_clock_and_all_three_channels() -> Result<(), String> {
    let mut device = supply()?;
    let origin = 123_456;
    device.record(Control::Start(2))?;
    assert_eq!(device.next_record(origin), Some(origin));
    sample(&mut device, origin, 10.)?;
    let first = origin + 2 * PS_PER_SECOND;
    assert_eq!(device.next_record(origin + 1), Some(first));
    for tick in [
        origin + 1,
        origin + 543_210,
        first - 1,
        first,
        first,
        first + 12,
    ] {
        sample(&mut device, tick, 10.)?;
    }
    let snapshot = device.recorder();
    assert_eq!(snapshot.samples.len(), 1);
    assert_eq!(snapshot.samples[0].seconds, 2);
    for (sample, ohms) in snapshot.samples[0].channels.iter().zip([10., 20., 50.]) {
        assert!((sample.volts - 5.).abs() < 1e-12);
        assert!((sample.amperes - 5. / ohms).abs() < 1e-12);
        assert!((sample.watts - 25. / ohms).abs() < 1e-12);
    }
    assert_eq!(snapshot, device.recorder());
    assert!(device.record(Control::Clear).is_err());
    assert!(device.record(Control::Start(3)).is_err());
    assert!(analyze(&mut device, 1, Quantity::Current, 2, 2).is_err());
    assert_eq!(snapshot, device.recorder());
    device.set_enabled(2, false)?;
    sample(&mut device, origin + 4 * PS_PER_SECOND, 20.)?;
    sample(&mut device, origin + 6 * PS_PER_SECOND, 20.)?;
    device.record(Control::Stop)?;
    assert_eq!(device.next_record(0), None);
    assert_eq!(
        device.recorder().samples[2].channels[2],
        Measurement::default()
    );
    let stepped = analyze(&mut device, 1, Quantity::Power, 2, 4)?;
    assert_eq!(stepped.count, 2);
    assert!((stepped.mean - f64::midpoint(2.5, 1.25)).abs() < 1e-12);
    let expected_variance = (1.25_f64 / 2.).powi(2);
    assert!((stepped.variance - expected_variance).abs() < 1e-12);
    assert!((stepped.range - 1.25).abs() < 1e-12);
    let fixed = analyze(&mut device, 2, Quantity::Current, 2, 6)?;
    assert!((fixed.mean - 0.25).abs() < 1e-12);
    assert!(fixed.variance.abs() < 1e-12);
    assert_eq!(fixed.count, 3);
    let one = analyze(&mut device, 3, Quantity::Voltage, 4, 4)?;
    assert_eq!(one.count, 1);
    assert!(one.mean.abs() < 1e-12);
    let report = device.recorder();
    for (ch, a, b) in [
        (0, 2, 6),
        (4, 2, 6),
        (1, 0, 2),
        (1, 3, 3),
        (2, 4, 2),
        (3, 4, 7),
    ] {
        assert!(analyze(&mut device, ch, Quantity::Power, a, b).is_err());
        assert_eq!(device.recorder(), report);
    }
    Ok(())
}

#[test]
fn current_limit_retry_and_protection_only_record_settled_outputs() -> Result<(), String> {
    let mut device = supply()?;
    sample(&mut device, 0, 20.)?;
    let mut settings = device.settings();
    settings.channels[1].ocp_amperes = Some(0.1);
    device.configure(settings)?;
    device.record(Control::Start(1))?;
    let limit = PS_PER_SECOND;
    let unsettled = TerminalReading {
        volts: 5.,
        amperes: -2.,
    };
    assert!(device.observe(limit, |_| Some(unsettled))?);
    assert!(device.recorder().samples.is_empty());
    let limited = TerminalReading {
        volts: 2.,
        amperes: -1.,
    };
    // The second solve reaches CC, at which point CH2's OCP disconnects it.
    // Only the third solve has the final set of connected outputs.
    assert!(device.observe(limit, |_| Some(limited))?);
    assert!(device.recorder().samples.is_empty());
    assert!(!device.observe(limit, |_| Some(limited))?);
    let report = device.recorder();
    assert_eq!(report.samples.len(), 1);
    assert_eq!(report.samples[0].channels[1], Measurement::default());
    assert!((report.samples[0].channels[0].watts - 2.).abs() < 1e-12);
    Ok(())
}

#[test]
fn stops_at_internal_capacity_and_preserves_record_on_reset() -> Result<(), String> {
    let mut device = supply()?;
    sample(&mut device, 0, 50.)?;
    device.record(Control::Start(1))?;
    for index in 1..=2048 {
        sample(&mut device, index * PS_PER_SECOND, 50.)?;
    }
    let report = device.recorder();
    assert_eq!(report.stop, Some(Stop::Full));
    assert!(!report.running);
    assert_eq!(report.samples.len(), CAPACITY);
    device.reset();
    assert_eq!(device.recorder(), report);
    device.record(Control::Clear)?;
    assert!(device.recorder().samples.is_empty());
    Ok(())
}

#[test]
fn maximum_period_samples_stay_independent_one_picosecond_apart() -> Result<(), String> {
    let mut first = supply()?;
    let mut second = supply()?;
    let origin = (1_u64 << 53) - 1;
    let period = 99_999 * PS_PER_SECOND;
    for (recorder, tick) in [(&mut first, origin), (&mut second, origin + 1)] {
        sample(recorder, tick, 10.)?;
        recorder.record(Control::Start(99_999))?;
    }
    for n in 1..=2 {
        let due = origin + n * period;
        assert_eq!(first.next_event(due - 1), Some(due));
        assert_eq!(second.next_event(due - 1), Some(due + 1));
        sample(&mut first, due - 1, 10.)?;
        sample(&mut first, due, 10.)?;
        sample(&mut second, due, 20.)?;
        assert_eq!(
            first.recorder().samples.len(),
            second.recorder().samples.len() + 1
        );
        sample(&mut second, due + 1, 20.)?;
        let report = first.recorder();
        let row = report.samples.last().ok_or("Missing due sample")?;
        assert_eq!(row.at_ps, due);
        assert_eq!(u64::from(row.seconds), n * 99_999);
        assert_eq!(serde_json::json!(row)["atPs"], due.to_string());
        assert_eq!(
            second.recorder().samples.last().map(|r| r.at_ps),
            Some(due + 1)
        );
    }
    first.record(Control::Stop)?;
    let stats = analyze(&mut first, 1, Quantity::Current, 99_999, 199_998)?;
    assert_eq!(stats.count, 2);
    assert!((stats.mean - 0.5).abs() < 1e-12);
    assert!(second.recorder().running);
    Ok(())
}

#[test]
fn period_validation_clock_limit_and_missed_sample_are_explicit() -> Result<(), String> {
    let mut device = supply()?;
    assert!(device.record(Control::Start(0)).is_err());
    assert!(device.record(Control::Start(100_000)).is_err());
    sample(&mut device, LAST_TICK - PS_PER_SECOND, 10.)?;
    device.record(Control::Start(99_999))?;
    assert_eq!(device.recorder().period_seconds, 99_999);
    assert_eq!(device.recorder().stop, Some(Stop::ClockLimit));
    device.record(Control::Start(1))?;
    assert_eq!(device.next_record(0), Some(LAST_TICK));
    sample(&mut device, LAST_TICK, 10.)?;
    assert_eq!(device.recorder().samples.len(), 1);
    assert_eq!(device.recorder().stop, Some(Stop::ClockLimit));
    let mut other = supply()?;
    other.record(Control::Start(1))?;
    sample(&mut other, 0, 10.)?;
    assert!(other.capture(PS_PER_SECOND).is_err());
    assert!(sample(&mut other, 2 * PS_PER_SECOND, 10.).is_err());
    assert!(other.recorder().samples.is_empty());
    Ok(())
}
