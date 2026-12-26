use super::*;
mod sequence;
mod trigger_cases;
use tiara_circuit::spice_netlist::Netlist;
use tiara_simulation::instrument::{CircuitId, DcCircuit, InstrumentId};

const CIRCUIT: CircuitId = CircuitId(4);

fn ports(instance: u64) -> Result<[Connection; 3], String> {
    let instrument = InstrumentId {
        circuit: CIRCUIT,
        instance,
    };
    let [a, b, c] = [(1, "a", "ref"), (2, "b", "0"), (3, "c", "0")].map(|(channel, hi, lo)| {
        CIRCUIT.connect(
            ChannelId {
                instrument,
                channel,
            },
            Port::Terminals([Some(hi.into()), Some(lo.into())]),
        )
    });
    Ok([a?, b?, c?])
}

fn settle(supply: &mut Supply, at_ps: u64, load: f64) -> Result<(), String> {
    let mut circuit = DcCircuit::new(
        CIRCUIT,
        Netlist {
            lines: vec![
                format!("R1 a ref {load}"),
                "Vref ref 0 7".into(),
                "R2 b 0 20".into(),
                "R3 c 0 50".into(),
            ],
            ..Netlist::default()
        },
    );
    for _ in 0..4 {
        let solution = circuit.apply(&supply.drives(at_ps)?)?;
        if !supply.observe(at_ps, |id| solution.terminal(id))? {
            return Ok(());
        }
    }
    Err("Unsettled supply".into())
}

fn check(reading: Reading, state: State, volts: f64, amperes: f64) {
    assert_eq!(reading.state, state);
    assert!((reading.volts - volts).abs() < 1e-10);
    assert!((reading.amperes - amperes).abs() < 1e-10);
    assert!(volts.mul_add(-amperes, reading.watts).abs() < 1e-10);
}

#[test]
fn three_outputs_follow_both_directions_of_the_crossover() -> Result<(), String> {
    let mut supply = Supply::new(ports(1)?)?;
    let mut settings = Settings::default();
    settings.channels[0].volts = 12.0;
    settings.channels[1].volts = 24.0;
    settings.channels[1].current_limit = 2.0;
    supply.configure(settings)?;
    supply.set_all(true)?;
    for (tick, ohms) in (0..).zip([24.0, 12.0, 6.0, 1.0, 120.0]) {
        settle(&mut supply, tick, ohms)?;
        let [a, b, c] = supply.readings();
        let current = (12.0 / ohms).min(1.0);
        check(
            a,
            if ohms < 12.0 { State::Cc } else { State::Cv },
            ohms * current,
            current,
        );
        check(b, State::Cv, 24.0, 24.0 / 20.0);
        check(c, State::Cv, 5.0, 5.0 / 50.0);
    }
    supply.set_all(false)?;
    assert!(supply.drives(10)?.is_empty());
    assert!(supply.drives(2).is_err());
    Ok(())
}

#[test]
fn trips_latch_per_channel_until_reset() -> Result<(), String> {
    let mut supply = Supply::new(ports(1)?)?;
    let mut settings = Settings::default();
    settings.channels[0].ocp_amperes = Some(0.75);
    settings.channels[1].ovp_volts = Some(4.0);
    supply.configure(settings)?;
    supply.set_all(true)?;
    settle(&mut supply, 0, 1.0)?;
    let [a, b, c] = supply.readings();
    assert_eq!(a.trip, Some(Trip::Ocp));
    assert_eq!(b.trip, Some(Trip::Ovp));
    check(c, State::Cv, 5.0, 5.0 / 50.0);
    assert_eq!(supply.drives(1)?.len(), 1);
    supply.set_all(false)?;
    assert!(supply.set_all(true).is_err());
    assert!(supply.drives(1)?.is_empty());
    supply.reset();
    supply.set_enabled(0, true)?;
    settle(&mut supply, 0, 10.0)?;
    check(supply.readings()[0], State::Cv, 5.0, 5.0 / 10.0);
    Ok(())
}

#[test]
fn disconnected_and_reversed_outputs_do_not_drive() -> Result<(), String> {
    let mut channels = ports(1)?;
    channels[1] = CIRCUIT.connect(channels[1].channel(), Port::Terminals([None, None]))?;
    let mut supply = Supply::new(channels)?;
    supply.set_enabled(1, true)?;
    assert!(supply.drives(0)?.is_empty());
    assert_eq!(supply.readings()[1].state, State::Open);
    supply.set_enabled(0, true)?;
    let before = supply.readings();
    assert!(supply.observe(0, |_| None).is_err());
    assert_eq!(supply.readings(), before);
    assert!(supply.observe(0, |_| Some(TerminalReading {
        volts: 5.0,
        amperes: 0.1
    }))?);
    assert_eq!(supply.readings()[0].trip, Some(Trip::Reverse));
    assert!(supply.drives(0)?.is_empty());
    Ok(())
}

#[test]
fn controls_and_instances_are_independent() -> Result<(), String> {
    let mut supply = Supply::new(ports(1)?)?;
    let other = Supply::new(ports(2)?)?;
    assert!(supply.reconnect(ports(2)?).is_err());
    let mut invalid = Settings::default();
    invalid.channels[2].volts = 5.1;
    assert!(supply.configure(invalid.clone()).is_err());
    invalid.channels[2].volts = 5.0;
    invalid.channels[1].ocp_amperes = Some(f64::NAN);
    assert!(supply.configure(invalid).is_err());
    assert_eq!(supply.settings(), other.settings());
    supply.set_all(true)?;
    assert_eq!(supply.drives(0)?.len(), 3);
    assert!(other.drives(0)?.is_empty());
    assert!(supply.drives(LAST_TICK + 1).is_err());
    let saved = serde_json::to_value(supply.settings()).map_err(|why| why.to_string())?;
    assert_eq!(saved["channels"][0]["currentLimit"], 1.0);
    assert!(saved.get("enabled").is_none());
    Ok(())
}
