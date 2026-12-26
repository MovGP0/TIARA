use super::*;
use tiara_circuit::spice_netlist::Netlist;
use tiara_simulation::instrument::{CircuitId, DcCircuit, InstrumentId};

mod limits;
mod terminals;

const CIRCUIT: CircuitId = CircuitId(4);
const MS: u64 = 1_000_000_000;

fn input(instance: u64, terminal: Option<&str>) -> Result<[Connection; 1], String> {
    let instrument = InstrumentId {
        circuit: CIRCUIT,
        instance,
    };
    Ok([CIRCUIT.connect(
        ChannelId {
            instrument,
            channel: 1,
        },
        Port::Terminals([terminal.map(str::to_owned), Some("0".into())]),
    )?])
}

fn settle(load: &mut Load, at_ps: u64, volts: f64, ohms: f64) -> Result<Reading, String> {
    let lines = if ohms > 0.0 {
        vec![format!("V1 hi 0 {volts}"), format!("R1 hi a {ohms}")]
    } else {
        vec![format!("V1 a 0 {volts}")]
    };
    let mut circuit = DcCircuit::new(
        CIRCUIT,
        Netlist {
            lines,
            ..Netlist::default()
        },
    );
    for _ in 0..8 {
        let solution = circuit.apply(&load.drives(at_ps)?)?;
        if !load.observe(at_ps, |id| solution.terminal(id))? {
            return Ok(load.readings()[0]);
        }
    }
    Err("Unsettled electronic load".into())
}

fn close(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-8, "{got} vs {want}");
}

#[test]
fn sparse_roll_keeps_eighty_hours_and_individual_picoseconds() -> Result<(), String> {
    use waveform::{Control, View};
    let mut load = Load::new(input(1, Some("a"))?)?;
    load.set_all(true)?;
    load.display(Control::Enabled(true))?;
    load.display(Control::View(View {
        seconds: 288_000.,
        ..View::default()
    }))?;
    let edge = 1_u64 << 53;
    let span = 80 * 3600 * 1000 * MS;
    for tick in [0, edge - 1, edge, edge + 1, span] {
        assert_eq!(load.next_event(tick), None);
        settle(&mut load, tick, 5., 1.)?;
    }
    let panel = load.waveform();
    assert_eq!(panel.samples.len(), 5);
    assert_eq!(panel.samples[4].at_ps - panel.samples[0].at_ps, span);
    let rows = serde_json::json!(&panel.samples);
    assert_eq!(rows[1]["atPs"], edge - 1);
    assert_eq!(rows[2]["atPs"], edge.to_string());
    assert_eq!(rows[3]["atPs"], (edge + 1).to_string());
    assert_eq!(rows[4]["atPs"], span.to_string());
    assert!(load.drives(span - 1).is_err());
    let mut frozen = load.clone();
    frozen.display(Control::Paused(true))?;
    for tick in [span + 1, span + edge, span + edge + 1] {
        settle(&mut load, tick, 6., 1.)?;
        settle(&mut frozen, tick, 6., 1.)?;
    }
    assert_eq!(frozen.waveform().samples, panel.samples);
    assert_eq!(load.waveform().samples[0].at_ps, edge + 1);
    assert!(load.drives(LAST_TICK + 1).is_err());
    Ok(())
}

#[test]
fn thevenin_source_settles_at_each_analytical_operating_point() -> Result<(), String> {
    let mut load = Load::new(input(1, Some("a"))?)?;
    load.set_all(true)?;
    let source = 12.0_f64;
    let r = 2.0;
    let watts = 5.0;
    let high_v = source.midpoint(source.mul_add(source, -4.0 * r * watts).sqrt());
    for (tick, (mode, state, current)) in (0..).zip([
        (Mode::Cc, State::Cc, 1.0),
        (Mode::Cv, State::Cv, (source - 5.0) / r),
        (Mode::Cr, State::Cr, source / (r + 10.0)),
        (Mode::Cp, State::Cp, watts / high_v),
    ]) {
        load.configure(Settings {
            mode,
            ..Settings::default()
        })?;
        let actual = settle(&mut load, tick, source, r)?;
        assert_eq!(actual.state, state);
        let v = current.mul_add(-r, source);
        close(actual.volts, v);
        close(actual.amperes, current);
        close(actual.watts, v * current);
        close(actual.ohms.ok_or("Missing resistance")?, v / current);
    }
    Ok(())
}

#[test]
fn regulated_source_never_forces_an_impossible_voltage() -> Result<(), String> {
    let mut load = Load::new(input(1, Some("a"))?)?;
    load.set_all(true)?;
    for (tick, (mode, amps)) in (0..).zip([
        (Mode::Cc, 1.0),
        (Mode::Cr, 0.4),
        (Mode::Cp, 5.0 / 4.0),
        (Mode::Cv, 0.0),
    ]) {
        load.configure(Settings {
            mode,
            ..Settings::default()
        })?;
        let reading = settle(&mut load, tick, 4.0, 0.0)?;
        close(reading.volts, 4.0);
        close(reading.amperes, amps);
    }
    load.configure(Settings {
        mode: Mode::Cv,
        volts: 2.0,
        ..Settings::default()
    })?;
    let limited = settle(&mut load, 10, 4.0, 0.0)?;
    assert_eq!(limited.state, State::Limited);
    close(limited.amperes, 40.0);
    load.configure(Settings::default())?;
    let low = settle(&mut load, 11, 1e-6, 0.0)?;
    assert_eq!(low.state, State::Limited);
    close(low.amperes, 1e-6 * 40.0);
    let zero = settle(&mut load, 12, 0.0, 0.0)?;
    assert_eq!(zero.state, State::Limited);
    assert_eq!(zero.ohms, None);
    Ok(())
}

#[test]
fn repeated_steps_include_both_slew_directions() -> Result<(), String> {
    let mut load = Load::new(input(1, Some("a"))?)?;
    load.configure(Settings {
        dynamic: true,
        slew_amperes_per_second: 2000.0,
        ..Settings::default()
    })?;
    load.set_enabled(0, true)?;
    for (dt, amps) in [
        (0, 1.0),
        (MS, 1.0),
        (MS + MS / 4, 1.5),
        (MS + MS / 2, 2.0),
        (MS * 2, 2.0),
        (MS * 2 + MS / 4, 1.5),
        (MS * 3, 1.0),
    ] {
        close(settle(&mut load, MS + dt, 5.0, 0.0)?.amperes, amps);
    }
    assert!(load.drives(0).is_err());
    load.set_all(false)?;
    assert!(load.drives(MS * 5)?.is_empty());
    Ok(())
}

#[test]
fn reversal_and_overloads_latch_until_reset() -> Result<(), String> {
    let mut load = Load::new(input(1, Some("a"))?)?;
    for (v, trip, settings) in [
        (-1.0, Trip::Reverse, Settings::default()),
        (
            10.0,
            Trip::Ovp,
            Settings {
                ovp_volts: Some(9.0),
                ..Settings::default()
            },
        ),
        (
            10.0,
            Trip::Ocp,
            Settings {
                ocp_amperes: Some(0.9),
                ..Settings::default()
            },
        ),
        (
            10.0,
            Trip::Opp,
            Settings {
                opp_watts: Some(8.0),
                ..Settings::default()
            },
        ),
    ] {
        load.configure(settings)?;
        load.set_all(true)?;
        let reading = settle(&mut load, 0, v, 0.0)?;
        assert_eq!(reading.trip, Some(trip));
        assert!(load.drives(0)?.is_empty());
        assert!(load.set_all(true).is_err());
        load.reset();
    }
    Ok(())
}

#[test]
fn cv_settles_against_a_current_limited_supply() -> Result<(), String> {
    let mut load = Load::new(input(1, Some("a"))?)?;
    load.configure(Settings {
        mode: Mode::Cv,
        volts: 4.0,
        ..Settings::default()
    })?;
    load.set_all(true)?;
    for _ in 0..8 {
        let element = load.drives(0)?[0].element;
        let sample = match element {
            DcElement::Ohms(r) => TerminalReading {
                volts: 5.0_f64.min(r),
                amperes: (5.0 / r).min(1.0),
            },
            _ => TerminalReading {
                volts: 5.0,
                amperes: 0.0,
            },
        };
        if !load.observe(0, |_| Some(sample))? {
            let reading = load.readings()[0];
            close(reading.volts, 4.0);
            close(reading.amperes, 1.0);
            return Ok(());
        }
    }
    Err("Load failed to settle against a 5 V, 1 A source".into())
}

#[test]
fn invalid_settings_and_disconnect_leave_no_sink() -> Result<(), String> {
    let mut load = Load::new(input(1, Some("a"))?)?;
    let other = Load::new(input(2, Some("a"))?)?;
    load.set_all(true)?;
    for invalid in [
        Settings {
            volts: f64::NAN,
            ..Settings::default()
        },
        Settings {
            dynamic: true,
            mode: Mode::Cp,
            ..Settings::default()
        },
        Settings {
            dynamic: true,
            high_seconds: 1e-6,
            slew_amperes_per_second: 1e3,
            ..Settings::default()
        },
    ] {
        assert!(load.configure(invalid).is_err());
    }
    assert_eq!(load.settings(), other.settings());
    assert!(other.drives(0)?.is_empty());
    assert!(load.observe(0, |_| None).is_err());
    assert!(load.reconnect(input(2, None)?).is_err());
    load.reconnect(input(1, None)?)?;
    assert!(load.drives(0)?.is_empty());
    load.set_all(true)?;
    assert_eq!(load.readings()[0].state, State::Open);
    assert!(load.drives(0)?.is_empty());
    let saved = serde_json::to_value(load.settings()).map_err(|why| why.to_string())?;
    assert_eq!(saved["mode"], "cc");
    assert!(saved.get("enabled").is_none());
    Ok(())
}
