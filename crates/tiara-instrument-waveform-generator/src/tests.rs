use super::*;
use std::f64::consts::{FRAC_2_PI, TAU};
use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};
use tiara_circuit::spice_netlist::{Netlist, TransientInitialState};
use tiara_simulation::instrument::{
    Acquisition, CircuitId, DcCircuit, InstrumentId, Sample, TransientOptions,
};

mod burst;
mod counter;
mod coupling;
mod entries;
mod keying;
mod modulation;
mod sum;
mod sweep;
mod sync_output;
mod synthesis;
mod timing;
mod tracking;

const CIRCUIT: CircuitId = CircuitId(37);
const MS: u64 = 1_000_000_000;

fn connect(instance: u64, channel: u16, node: &str) -> Result<Connection, String> {
    let instrument = InstrumentId {
        circuit: CIRCUIT,
        instance,
    };
    CIRCUIT.connect(
        ChannelId {
            instrument,
            channel,
        },
        Port::Terminals([Some(node.into()), Some("0".into())]),
    )
}

pub fn generator(instance: u64) -> Result<Generator, String> {
    Generator::new([
        connect(instance, 1, "input")?,
        connect(instance, 2, "second")?,
    ])
}

fn netlist(lines: &[&str]) -> Netlist {
    Netlist {
        lines: lines.iter().map(|s| (*s).into()).collect(),
        ..Netlist::default()
    }
}

fn close(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-10, "{got} vs {want}");
}

fn source(output: &Generator, channel: usize, at_ps: u64) -> Result<f64, String> {
    let id = output.connections()[channel].channel();
    output
        .drives(at_ps)?
        .iter()
        .find_map(|drive| match drive.element {
            DcElement::Amperes(i) if drive.connection.channel() == id => Some(-i * 50.0),
            _ => None,
        })
        .ok_or_else(|| "Missing source".into())
}

fn matched(device: &Generator, at_ps: u64) -> Result<f64, String> {
    let mut circuit = DcCircuit::new(CIRCUIT, netlist(&["Rload input 0 50", "R2 second 0 50"]));
    let result = circuit.apply(&device.drives(at_ps)?)?;
    Ok(result
        .terminal(device.connections()[0].channel())
        .ok_or("Missing terminal")?
        .volts)
}

#[test]
fn actual_termination_and_requested_load_are_distinct() -> Result<(), String> {
    let mut device = generator(1)?;
    let mut settings = Settings::default();
    settings.channels[0].phase_degrees = 90.0;
    settings.channels[0].offset_volts = 1.0;
    settings.channels[0].load_ohms = Some(50.0);
    device.configure(settings.clone(), 0)?;
    assert!(device.drives(0)?.is_empty());
    device.set_enabled(0, true, 0)?;
    let drives = device.drives(0)?;
    assert_eq!(drives.len(), 2);
    let load = 1.0 + 0.5;
    let open = load * (1.0 + 50.0 / 50.0);
    close(source(&device, 0, 0)?, open);
    for ohms in [50, 1000] {
        let mut circuit = DcCircuit::new(CIRCUIT, netlist(&[&format!("Rload input 0 {ohms}")]));
        let result = circuit.apply(&drives)?;
        let actual = result
            .terminal(device.connections()[0].channel())
            .ok_or("Missing terminal")?;
        close(
            actual.volts,
            open * f64::from(ohms) / (50.0 + f64::from(ohms)),
        );
    }
    let preview = device.preview();
    assert!(!preview[0].clipped);
    close(preview[0].volts[0], load);
    settings.channels[0].amplitude_vpp = 12.0;
    device.configure(settings.clone(), 0)?;
    assert!(device.preview()[0].clipped);
    close(source(&device, 0, 0)?, 10.0);
    close(device.preview()[0].volts[0], 5.0);
    settings.channels[0].frequency_hz = 20e6;
    settings.channels[0].offset_volts = 0.0;
    device.configure(settings, 0)?;
    close(source(&device, 0, 0)?, 5.0);
    Ok(())
}

#[test]
fn phase_switching_and_rewiring_are_local_to_each_output() -> Result<(), String> {
    let mut first = generator(1)?;
    let mut second = generator(2)?;
    first.set_enabled(0, true, 0)?;
    first.set_enabled(1, true, MS / 4)?;
    close(source(&first, 0, MS / 4)?, 0.5);
    close(source(&first, 1, MS / 4)?, 0.0);
    assert_eq!(first.max_step_ps()?, Some(MS / 64));
    let mut settings = Settings::default();
    settings.channels[0].amplitude_vpp = 4.0;
    settings.channels[1].frequency_hz = 2000.0;
    first.configure(settings, MS / 4)?;
    close(source(&first, 0, MS / 4)?, 2.0);
    close(source(&first, 1, MS / 4 + MS / 8)?, 0.5);
    first.sync(MS / 2)?;
    close(source(&first, 0, MS / 2)?, 0.0);
    close(source(&first, 1, MS / 2 + MS / 8)?, 0.5);
    second.set_enabled(0, true, 0)?;
    close(source(&second, 0, MS / 4)?, 0.5);
    first.set_enabled(0, false, MS)?;
    assert_eq!(first.drives(MS)?.len(), 2);
    let mut changed = first.connections().clone();
    changed[1] = connect(1, 2, "moved")?;
    first.reconnect(changed)?;
    assert!(first.drives(MS)?.is_empty());
    assert!(first.reconnect(second.connections().clone()).is_err());
    second.reset();
    assert_eq!(second.enabled(), [false, false]);
    assert!(second.max_step_ps()?.is_none());
    Ok(())
}

#[test]
fn sweep_integrates_frequency_and_burst_holds_offset_between_trains() -> Result<(), String> {
    let mut device = generator(1)?;
    let mut settings = Settings::default();
    settings.channels[0].mode = Mode::Sweep;
    settings.channels[0].sweep_seconds = 0.001;
    settings.channels[1].mode = Mode::Burst;
    settings.channels[1].shape = Shape::Square;
    settings.channels[1].offset_volts = 1.0;
    settings.channels[1].duty_percent = 25.0;
    device.configure(settings, 0)?;
    device.set_enabled(0, true, 0)?;
    device.set_enabled(1, true, 0)?;
    for (tick, cycles) in [
        (MS / 2, 1250.0 * 0.0005),
        (MS + MS / 2, 1500.0_f64.mul_add(0.001, 1250.0 * 0.0005)),
    ] {
        close(source(&device, 0, tick)?, (cycles * TAU).sin() / 2.0);
    }
    for (tick, expected) in [
        (0, 1.5),
        (MS / 4, 0.5),
        (MS, 1.0),
        (9 * MS, 1.0),
        (10 * MS, 1.5),
        (30 * MS, 1.5),
    ] {
        close(source(&device, 1, tick)?, expected);
    }
    Ok(())
}

#[test]
fn invalid_controls_and_timestamps_are_atomic() -> Result<(), String> {
    let mut device = generator(1)?;
    device.set_enabled(0, true, MS)?;
    assert!(device.set_enabled(2, true, MS).is_err());
    assert!(device.drives(MS - 1).is_err());
    assert!(device.sync(LAST_TICK + 1).is_err());
    for invalid in [
        Channel {
            frequency_hz: 0.0,
            ..Channel::default()
        },
        Channel {
            shape: Shape::Ramp,
            frequency_hz: 500_001.0,
            ..Channel::default()
        },
        Channel {
            shape: Shape::Pulse,
            duty_percent: 0.0,
            ..Channel::default()
        },
        Channel {
            amplitude_vpp: f64::INFINITY,
            ..Channel::default()
        },
        Channel {
            offset_volts: f64::NAN,
            ..Channel::default()
        },
        Channel {
            phase_degrees: -361.0,
            ..Channel::default()
        },
        Channel {
            load_ohms: Some(0.0),
            ..Channel::default()
        },
        Channel {
            samples: vec![0.0; 7],
            ..Channel::default()
        },
        Channel {
            samples: vec![1.01; 8],
            ..Channel::default()
        },
        Channel {
            mode: Mode::Burst,
            burst_cycles: 11,
            ..Channel::default()
        },
        Channel {
            mode: Mode::Sweep,
            shape: Shape::Dc,
            ..Channel::default()
        },
    ] {
        let changed = Channel {
            amplitude_vpp: 4.0,
            ..Channel::default()
        };
        assert!(
            device
                .configure(
                    Settings {
                        channels: [changed, invalid],
                        ..Settings::default()
                    },
                    MS * 2
                )
                .is_err()
        );
        assert_eq!(device.settings(), &Settings::default());
        close(source(&device, 0, MS + MS / 4)?, 0.5);
    }
    let saved = serde_json::to_value(device.settings()).map_err(|why| why.to_string())?;
    assert_eq!(saved["channels"][0]["amplitudeVpp"], 1.0);
    assert!(saved["channels"][0].get("enabled").is_none());
    assert_eq!(
        serde_json::from_value::<Settings>(saved).map_err(|why| why.to_string())?,
        Settings::default()
    );
    Ok(())
}

#[test]
fn shaped_drives_charge_an_rc_through_the_output_impedance() -> Result<(), String> {
    for shape in [
        Shape::Sine,
        Shape::Square,
        Shape::Pulse,
        Shape::Ramp,
        Shape::Arbitrary,
    ] {
        let mut device = generator(1)?;
        let output = connect(2, 1, "out")?;
        let mut settings = Settings::default();
        settings.channels[0] = Channel {
            shape,
            frequency_hz: 500.0,
            amplitude_vpp: 2.0,
            samples: vec![0.0, 1.0, 1.0, 1.0, 0.0, -1.0, -1.0, -1.0],
            ..Channel::default()
        };
        device.configure(settings, 0)?;
        device.set_enabled(0, true, 0)?;
        let mut host = Acquisition::transient(
            CIRCUIT,
            netlist(&["R1 input out 950", "C1 out 0 1u"]),
            None,
            TransientOptions {
                initial_state: TransientInitialState::Zero,
                integration: Some(TransientIntegration {
                    method: TransientIntegrationMethod::Trapezoidal,
                    order: 2,
                }),
                max_step_seconds: Some(1e-6),
            },
        )?;
        // Each prepare call holds the selected drive for one interval. The
        // capacitor approaches that sample with tau=(950+50) ohms * 1 uF.
        let dt = 1.0 / 500.0 / 64.0;
        let decay = (-dt / ((950.0 + 50.0) * 1e-6_f64)).exp();
        let mut expected = 0.0;
        for i in 0..=64_u32 {
            let at = u64::from(i) * 2 * MS / 64;
            let phase = f64::from(i % 64) / 64.0;
            let sine = (phase * TAU).sin();
            let input = match shape {
                Shape::Sine => sine,
                Shape::Square => {
                    if i % 64 < 32 {
                        1.0
                    } else {
                        -1.0
                    }
                }
                Shape::Pulse => {
                    if (1..=32).contains(&(i % 64)) {
                        1.0
                    } else {
                        -1.0
                    }
                }
                Shape::Ramp => (phase - 0.5).abs().mul_add(-4.0, 1.0),
                Shape::Arbitrary => (2.0 * sine.asin() * FRAC_2_PI).clamp(-1.0, 1.0),
                Shape::Dc | Shape::Noise | Shape::Harmonic => unreachable!(),
            };
            if i > 0 {
                expected = (expected - input).mul_add(decay, input);
            }
            let reply = host
                .prepare(at, device.drives(at)?, vec![output.clone()])
                .execute();
            let Some(Sample::Volts(actual)) = host.finish(reply)?.sample(output.channel()) else {
                return Err("Missing capacitor sample".into());
            };
            assert!(
                (actual - expected).abs() < 2e-5,
                "{shape:?} at {at}: {actual} vs {expected}"
            );
        }
    }
    Ok(())
}
