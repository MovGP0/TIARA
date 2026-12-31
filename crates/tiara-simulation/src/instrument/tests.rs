use super::*;
use timing::Transition;

mod acquisition;
mod currents;
mod drive;
mod impedance;
mod point;
mod transient;
mod window;

const CIRCUIT: CircuitId = CircuitId(7);
const OTHER: CircuitId = CircuitId(8);

fn id(circuit: CircuitId, instance: u64, channel: u16) -> ChannelId {
    ChannelId {
        instrument: InstrumentId { circuit, instance },
        channel,
    }
}

fn pair() -> Port {
    Port::Terminals([Some("in".into()), Some("0".into())])
}

#[test]
fn one_instant_aligns_independent_instances_and_channels() -> Result<(), String> {
    let v = CIRCUIT.connect(id(CIRCUIT, 1, 0), pair())?;
    let i = CIRCUIT.connect(id(CIRCUIT, 1, 1), Port::Branch("Vprobe".into()))?;
    let d = CIRCUIT.connect(id(CIRCUIT, 2, 0), Port::Digital(4))?;
    let mut clock = Clock::new(CIRCUIT);
    for (tick, level) in (0_u32..).zip(PulseLevel::ALL) {
        let edge = Transition {
            at_ps: u64::from(tick) * 50,
            level,
        };
        let seconds = f64::from(tick) * 50e-12;
        let frame = clock.capture(
            picoseconds(seconds)?,
            [
                (&v, Sample::Volts(-2.5)),
                (&i, Sample::Amperes(-2.5 / 1000.0)),
                (&d, Sample::Digital(edge.level)),
            ],
        )?;
        assert_eq!(frame.at_ps(), edge.at_ps);
        assert_eq!(frame.sample(v.channel()), Some(Sample::Volts(-2.5)));
        assert_eq!(frame.sample(i.channel()), Some(Sample::Amperes(-0.0025)));
        assert_eq!(frame.sample(d.channel()), Some(Sample::Digital(level)));
        assert_eq!(frame.sample(id(OTHER, 1, 0)), None);
    }
    Ok(())
}

#[test]
fn bindings_preserve_polarity_open_leads_and_circuit_ownership() -> Result<(), String> {
    let channel = id(CIRCUIT, 1, 0);
    assert!(OTHER.connect(channel, pair()).is_err());
    for name in ["", " ", "two nodes", "node\n"] {
        assert!(CIRCUIT.connect(channel, Port::Branch(name.into())).is_err());
        assert!(
            CIRCUIT
                .connect(channel, Port::Terminals([Some(name.into()), None]))
                .is_err()
        );
    }
    let v = CIRCUIT.connect(channel, pair())?;
    assert_eq!(v.port(), &pair());
    let open = CIRCUIT.connect(channel, Port::Terminals([None, Some("0".into())]))?;
    let mut clock = Clock::new(CIRCUIT);
    let sample = Sample::Volts(0.0);
    assert!(clock.capture(0, [(&open, sample)]).is_err());
    assert!(Clock::new(OTHER).capture(0, [(&v, sample)]).is_err());
    clock.capture(0, [(&v, sample)])?;
    Ok(())
}

#[test]
fn rejection_does_not_consume_a_tick_or_publish_partial_data() -> Result<(), String> {
    let v = CIRCUIT.connect(id(CIRCUIT, 1, 0), pair())?;
    let i = CIRCUIT.connect(id(CIRCUIT, 2, 0), Port::Branch("Vs".into()))?;
    let mut clock = Clock::new(CIRCUIT);
    let valid = (&v, Sample::Volts(0.0));
    assert!(clock.capture(0, []).is_err());
    assert!(clock.capture(0, [valid, valid]).is_err());
    assert!(clock.capture(0, [valid, (&i, Sample::Volts(1.0))]).is_err());
    assert!(
        clock
            .capture(0, [(&v, Sample::Digital(PulseLevel::High))])
            .is_err()
    );
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(clock.capture(0, [(&v, Sample::Volts(value))]).is_err());
        assert!(
            clock
                .capture(0, [valid, (&i, Sample::Amperes(value))])
                .is_err()
        );
    }
    let frame = clock.capture(0, [(&i, Sample::Amperes(0.0))])?;
    assert_eq!(frame.sample(v.channel()), None);
    Ok(())
}

#[test]
fn seconds_and_digital_ticks_use_the_same_precision_and_bounds() -> Result<(), String> {
    for invalid in [-1e-16, f64::NAN, f64::INFINITY, 10_000.0] {
        assert!(picoseconds(invalid).is_err());
    }
    let v = CIRCUIT.connect(id(CIRCUIT, 1, 0), pair())?;
    let mut clock = Clock::new(CIRCUIT);
    let samples = [(&v, Sample::Volts(0.0))];
    let first = clock.capture(picoseconds(1.6e-12)?, samples)?;
    assert_eq!(first.at_ps(), 2);
    for tick in [1, 2, picoseconds(2.4e-12)?, 1 << 53, u64::MAX] {
        assert!(clock.capture(tick, samples).is_err());
    }
    clock.capture((1 << 53) - 1, samples)?;
    Ok(())
}
