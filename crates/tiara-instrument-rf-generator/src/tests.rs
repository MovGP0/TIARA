use super::*;
mod lf;
mod programs;
use tiara_circuit::spice_netlist::Netlist;
use tiara_simulation::{
    fourier::transform,
    instrument::{CircuitId, DcCircuit, InstrumentId},
};

const CIRCUIT: CircuitId = CircuitId(8);

fn generator(instance: u64) -> Result<Generator, String> {
    let channel = ChannelId {
        instrument: InstrumentId {
            circuit: CIRCUIT,
            instance,
        },
        channel: 1,
    };
    Generator::new(CIRCUIT.connect(
        channel,
        Port::Terminals([Some("in".into()), Some("0".into())]),
    )?)
}

fn close(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-10, "{got} vs {want}");
}

#[test]
fn matched_load_receives_calibrated_power_and_disabled_rf_is_absent() -> Result<(), String> {
    let mut device = generator(1)?;
    let mut circuit = DcCircuit::new(
        CIRCUIT,
        Netlist {
            lines: vec!["Rload in 0 50".into()],
            ..Netlist::default()
        },
    );
    assert!(device.drives(0)?.is_empty());
    device.set_enabled(true, 0)?;
    for (dbm, watts) in [(-30.0, 1e-6), (0.0, 1e-3), (20.0, 0.1)] {
        device.configure(
            Settings {
                level_dbm: dbm,
                ..Settings::default()
            },
            0,
        )?;
        let solution = circuit.apply(&device.drives(250_000)?)?;
        let peak = solution
            .terminal(device.connection().channel())
            .ok_or("Missing RF output")?
            .volts;
        close(peak * peak / (2.0 * 50.0), watts);
    }
    device.set_enabled(false, 500_000)?;
    assert!(device.drives(500_000)?.is_empty());
    Ok(())
}

#[test]
fn coherent_am_has_an_independent_carrier_and_two_sidebands() -> Result<(), String> {
    let settings = Settings {
        frequency_hz: 1e6,
        modulation_hz: 62.5e3,
        modulation_enabled: true,
        depth_percent: 40.0,
        level_dbm: 0.0,
        ..Settings::default()
    };
    let samples = (0..1024)
        .map(|i| {
            let ps = f64::from(i) * 62_500.;
            settings.voltage(ps, settings.carrier_phase(ps), settings.level_dbm, true) / 2.0
        })
        .collect::<Vec<_>>();
    let bins = transform(&samples, 0.0, 1024.0 / 16e6, false)?.harmonics;
    let carrier = (50.0_f64 * 1e-3).sqrt();
    close(bins[64].frequency, 1e6);
    close(bins[64].rms, carrier);
    for sideband in [60, 68] {
        close(bins[sideband].rms, carrier * 0.4 / 2.0);
    }
    let mut device = generator(1)?;
    device.configure(settings, 0)?;
    assert!(!device.enabled());
    assert!(device.drives(1)?.is_empty());
    Ok(())
}

#[test]
fn gigahertz_phase_survives_the_full_clock_range() -> Result<(), String> {
    let mut device = generator(1)?;
    device.set_enabled(true, 0)?;
    for sweep in [false, true] {
        device.configure(
            Settings {
                frequency_hz: if sweep { 1e9 } else { 1.5e9 },
                stop_hz: 1.5e9,
                sweep,
                sweep_seconds: 500.0,
                ..Settings::default()
            },
            0,
        )?;
        let peak = 2.0 * SQRT_2 * device.settings().matched_rms_volts();
        if sweep {
            // At 250 s the ramp has completed whole cycles. Its instantaneous
            // frequency is 1.25 GHz and its slope is 1 MHz/s.
            for offset in [1_u32, 127, 723_456_789] {
                let turns = f64::from(offset % 800) / 800.0;
                let quadratic = f64::from(offset).powi(2) * 5e-19;
                let t = 250_000_000_000_000.0 + f64::from(offset);
                close(
                    device.settings().voltage(
                        t,
                        device.settings().carrier_phase(t),
                        device.settings().level_dbm,
                        true,
                    ) / peak,
                    (TAU * (turns + quadratic)).sin(),
                );
            }
        }
        // The sweep adds an integer number of turns before the 1.5 GHz
        // hold. Its tail and the fixed tone both turn 3 times per 2000 ps.
        for start in [1_000_000_000_000_000, LAST_TICK - 2000] {
            for tick in start..=start + 2000 {
                let turns = u32::try_from(tick % 2000).map_err(|why| why.to_string())?;
                let expected = (TAU * f64::from(turns * 3) / 2000.0).sin();
                let DcElement::Amperes(current) = device.drives(tick)?[0].element else {
                    return Err("Missing RF source".into());
                };
                close(-current * OUTPUT_OHMS / peak, expected);
            }
        }
    }
    Ok(())
}

#[test]
fn sweep_holds_the_endpoint_and_resets_independently() -> Result<(), String> {
    let mut device = generator(1)?;
    let other = generator(2)?;
    device.configure(
        Settings {
            sweep: true,
            ..Settings::default()
        },
        0,
    )?;
    device.set_enabled(true, 100)?;
    close(device.frequency_hz(100)?, 1e6);
    close(device.frequency_hz(5_000_000_100)?, 1.5e6);
    close(device.frequency_hz(10_000_000_100)?, 2e6);
    close(device.frequency_hz(20_000_000_100)?, 2e6);
    device.sync(20_000_000_100)?;
    close(device.frequency_hz(20_000_000_100)?, 1e6);
    assert!(device.drives(100).is_err());
    assert!(device.drives(LAST_TICK + 1).is_err());
    assert!(!other.enabled());
    assert!(device.reconnect(other.connection().clone()).is_err());
    assert!(
        Settings {
            frequency_hz: 1.6e9,
            ..Settings::default()
        }
        .validate()
        .is_err()
    );
    assert!(
        Settings {
            level_dbm: f64::NAN,
            ..Settings::default()
        }
        .validate()
        .is_err()
    );
    Ok(())
}
