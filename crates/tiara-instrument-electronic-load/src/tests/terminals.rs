use super::*;

fn sense(nodes: [&str; 2]) -> Result<Connection, String> {
    CIRCUIT.connect(
        ChannelId {
            instrument: InstrumentId {
                circuit: CIRCUIT,
                instance: 1,
            },
            channel: 2,
        },
        Port::Terminals(nodes.map(|n| Some(n.to_owned()))),
    )
}

// The source has 1 ohm output resistance. Each force lead adds another
// 0.5 ohm. Remote S+ measures the output before either lead drop.
fn run(load: &mut Load, tick: u64) -> Result<Reading, String> {
    let mut dc = DcCircuit::new(
        CIRCUIT,
        Netlist {
            lines: ["V1 hi 0 10", "R1 hi dut 1", "R2 dut a 0.5", "R3 b 0 0.5"]
                .map(str::to_owned)
                .to_vec(),
            ..Netlist::default()
        },
    );
    for _ in 0..12 {
        let drives = load.drives(tick)?;
        if drives.len() == 2 {
            assert_eq!(drives[1].element, DcElement::Amperes(0.));
        }
        let point = dc.apply(&drives)?;
        if !load.observe(tick, |id| point.terminal(id))? {
            return Ok(load.readings()[0]);
        }
    }
    Err("Sense feedback failed to converge".into())
}

fn wired() -> Result<Load, String> {
    let force = CIRCUIT.connect(
        ChannelId {
            instrument: InstrumentId {
                circuit: CIRCUIT,
                instance: 1,
            },
            channel: 1,
        },
        Port::Terminals([Some("a".into()), Some("b".into())]),
    )?;
    Load::new([force])
}

#[test]
fn remote_regulation_excludes_both_power_leads_but_respects_local_compliance() -> Result<(), String>
{
    let mut load = wired()?;
    load.set_sense(sense(["dut", "0"])?)?;
    for (tick, (mode, expected)) in (0..).zip([
        (Mode::Cc, 1.),
        (Mode::Cr, 10. / (4. + 1.)),
        (Mode::Cv, (10. - 8.) / 1.),
        // I = 2 A on the stable branch gives (10 V − 2 A × 1 Ω) × 2 A = 16 W.
        (Mode::Cp, 2.),
    ]) {
        let s = Settings {
            remote_sense: true,
            mode,
            ohms: 4.,
            volts: 8.,
            watts: 16.,
            ..Settings::default()
        };
        load.configure(s.clone())?;
        load.set_all(true)?;
        let read = run(&mut load, tick)?;
        close(read.amperes, expected);
        close(read.volts, 10. - expected);
        close(read.watts, expected * (10. - expected));
        assert!(
            load.configure(Settings {
                remote_sense: false,
                ..s
            })
            .is_err()
        );
        load.set_all(false)?;
    }
    load.configure(Settings::default())?;
    load.set_all(true)?;
    let local = run(&mut load, 5)?;
    close(local.volts, 8.);
    close(local.amperes, 1.);
    Ok(())
}

#[test]
fn missing_reversed_and_rewired_sense_cannot_drive_an_unchecked_load() -> Result<(), String> {
    let mut load = wired()?;
    load.configure(Settings {
        remote_sense: true,
        ..Settings::default()
    })?;
    assert!(load.set_all(true).is_err());
    assert!(load.drives(0)?.is_empty());
    load.set_sense(sense(["dut", "dut"])?)?;
    assert!(load.set_all(true).is_err());
    load.set_sense(sense(["dut", "0"])?)?;
    load.set_all(true)?;
    load.set_sense(sense(["0", "dut"])?)?;
    assert!(!load.enabled()[0]);
    load.set_all(true)?;
    assert_eq!(run(&mut load, 0)?.trip, Some(Trip::Reverse));
    assert!(!load.enabled()[0]);
    Ok(())
}

#[test]
fn short_temporarily_draws_up_to_44_a_and_restores_the_original_mode() -> Result<(), String> {
    let mut load = Load::new(input(1, Some("a"))?)?;
    assert!(load.set_short(true).is_err());
    let original = Settings {
        mode: Mode::Cr,
        ..Settings::default()
    };
    load.configure(original.clone())?;
    load.set_all(true)?;
    load.set_short(true)?;
    assert!(load.configure(Settings::default()).is_err());
    let limited = settle(&mut load, 0, 3., 0.1)?;
    assert_eq!(limited.state, State::Short);
    close(limited.amperes, 3. / (0.1 + MIN_OHMS));
    close(settle(&mut load, 1, 3., 0.02)?.amperes, 44.);
    assert_eq!(load.settings(), original);
    load.set_short(false)?;
    close(settle(&mut load, 2, 3., 0.1)?.amperes, 3. / 10.1);
    load.set_all(false)?;
    load.configure(Settings {
        amperes: 40.,
        ..Settings::default()
    })?;
    load.set_all(true)?;
    close(settle(&mut load, 3, 3., 0.02)?.amperes, 40.);
    assert!(
        load.configure(Settings {
            amperes: 44.,
            ..Settings::default()
        })
        .is_err()
    );
    load.configure(Settings {
        ocp_amperes: Some(10.),
        ..Settings::default()
    })?;
    load.set_short(true)?;
    assert_eq!(settle(&mut load, 4, 3., 0.1)?.trip, Some(Trip::Ocp));
    assert!(!load.shorted());
    assert!(load.drives(5)?.is_empty());
    Ok(())
}

#[test]
fn shutdown_captures_remote_voltage_and_force_current_at_the_same_tick() -> Result<(), String> {
    let mut load = wired()?;
    load.set_sense(sense(["dut", "0"])?)?;
    load.configure(Settings {
        remote_sense: true,
        ..Settings::default()
    })?;
    load.set_all(true)?;
    let settled = run(&mut load, 0)?;
    let local = settled.amperes.mul_add(-(0.5 + 0.5), settled.volts);
    load.source_shutdown(1, |id| {
        Some(if id.channel == 1 {
            TerminalReading {
                volts: local,
                amperes: settled.amperes,
            }
        } else {
            TerminalReading {
                volts: settled.volts,
                amperes: 0.,
            }
        })
    });
    let (tick, sample) = load.shutdown.ok_or("Missing pre-trip sample")?;
    assert_eq!(tick, 1);
    close(sample.volts * sample.amperes, (10. - 1.) * 1.);
    Ok(())
}
