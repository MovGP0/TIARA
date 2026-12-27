use super::*;

mod calibration;
mod defaults;
mod memory;
mod panel;
mod profile;
mod range;
mod representation;
mod sorting;

fn feed(device: &mut Meter, card: &str, stable: bool) -> Result<Display, String> {
    let test = device.request();
    let result = solve(std::slice::from_ref(&test), &[card]).map_err(|why| format!("{why:?}"))?;
    Ok(device.update_with_stability(&test, &result, stable)?)
}
use std::f64::consts::TAU;
use tiara_circuit::spice_netlist::Netlist;
use tiara_simulation::instrument::{CircuitId, ImpedanceError, InstrumentId};

const CIRCUIT: CircuitId = CircuitId(11);

fn meter(instance: u64, node: &str) -> Result<Meter, String> {
    let channel = ChannelId {
        instrument: InstrumentId {
            circuit: CIRCUIT,
            instance,
        },
        channel: 0,
    };
    let connection = CIRCUIT.connect(
        channel,
        Port::Terminals([Some(node.into()), Some("0".into())]),
    )?;
    Ok(Meter::new(connection)?)
}

fn solve(
    requests: &[ImpedanceTest],
    cards: &[&str],
) -> Result<BTreeMap<ChannelId, PortImpedance>, ImpedanceError> {
    CIRCUIT.test_impedances(requests, |_| {
        Ok(Netlist {
            lines: cards.iter().map(|line| (*line).to_owned()).collect(),
            ..Netlist::default()
        })
    })
}

fn read(meter: &Meter, cards: &[&str]) -> Result<Measurement, String> {
    let test = meter.request();
    let results = solve(std::slice::from_ref(&test), cards).map_err(|why| format!("{why:?}"))?;
    Ok(meter.measurement(&test, &results)?)
}

fn ac(meter: &Meter, cards: &[&str]) -> Result<Parameters, String> {
    match read(meter, cards)? {
        Measurement::Ac(value) => Ok(value),
        other => Err(format!("Expected AC parameters, got {other:?}")),
    }
}

fn check(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-9 * expected.abs().max(1e-12),
        "{actual} != {expected}"
    );
}

#[test]
fn ideal_components_at_each_frequency_have_the_correct_sign_and_loss() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    let defaults = device.settings();
    assert_eq!(defaults.function, Function::Auto);
    assert_eq!(defaults.frequency, Frequency::Khz1);
    assert_eq!(defaults.model, Model::Series);
    let mut cycle = Frequency::Hz100;
    for (frequency, hz) in Frequency::ALL
        .into_iter()
        .zip([100.0, 120.0, 1000.0, 10000.0, 100_000.0])
    {
        assert_eq!(cycle, frequency);
        cycle = cycle.next();
        device.configure(Settings {
            frequency,
            ..defaults
        });
        check(
            device.request().frequency_hz.ok_or("Missing frequency")?,
            hz,
        );
        let omega = TAU * hz;
        let resistor = ac(&device, &["R1 a 0 2k"])?;
        check(resistor.magnitude_ohms, 2000.0);
        check(resistor.phase_degrees, 0.0);
        assert!(resistor.dissipation.is_none());
        let coil = ac(&device, &["L1 a 0 3m"])?;
        let cap = ac(&device, &["C1 a 0 10n"])?;
        check(coil.magnitude_ohms, omega * 0.003);
        check(cap.magnitude_ohms, 1.0 / (omega * 1e-8));
        check(coil.phase_degrees, 90.0);
        check(cap.phase_degrees, -90.0);
        for model in [Model::Series, Model::Parallel] {
            check(coil.primary(Function::Inductance, model).ok_or("L")?, 0.003);
            check(cap.primary(Function::Capacitance, model).ok_or("C")?, 1e-8);
            check(
                resistor.primary(Function::Resistance, model).ok_or("R")?,
                2000.0,
            );
            assert!(cap.primary(Function::Inductance, model).is_none());
            assert!(coil.primary(Function::Capacitance, model).is_none());
        }
        for reactive in [coil, cap] {
            assert!(reactive.quality.is_none());
            check(reactive.dissipation.ok_or("D")?, 0.0);
            assert!(reactive.parallel.ohms.is_none());
        }
    }
    assert_eq!(cycle, Frequency::Hz100);
    Ok(())
}

#[test]
fn lossy_series_and_parallel_networks_match_their_analytical_equivalents() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    for frequency in Frequency::ALL {
        device.configure(Settings {
            frequency,
            ..Settings::default()
        });
        let omega = TAU * frequency.hertz();
        for (part, kind, nominal, x) in [
            ("L1 b 0 10m", Function::Inductance, 0.01, omega * 0.01),
            (
                "C1 b 0 1u",
                Function::Capacitance,
                1e-6,
                -1.0 / (omega * 1e-6),
            ),
        ] {
            let r = 100.0;
            let p = ac(&device, &["R1 a b 100", part])?;
            check(p.primary(kind, Model::Series).ok_or("series")?, nominal);
            check(p.primary(Function::Esr, Model::Parallel).ok_or("ESR")?, r);
            check(p.secondary(Secondary::Quality).ok_or("Q")?, x.abs() / r);
            check(p.secondary(Secondary::Dissipation).ok_or("D")?, r / x.abs());
            check(
                p.secondary(Secondary::Phase).ok_or("phase")?,
                (x / r).atan().to_degrees(),
            );
            check(p.parallel.ohms.ok_or("Rp")?, r + x * x / r);
            let factor = (r / x).mul_add(r / x, 1.0);
            check(
                p.primary(kind, Model::Parallel).ok_or("parallel")?,
                if kind == Function::Inductance {
                    nominal * factor
                } else {
                    nominal / factor
                },
            );
            let parallel = part.replace(" b ", " a ");
            let q = ac(&device, &["R1 a 0 100", &parallel])?;
            check(q.primary(kind, Model::Parallel).ok_or("parallel")?, nominal);
            check(q.series.ohms.ok_or("Rs")?, r * x * x / x.mul_add(x, r * r));
        }
    }
    Ok(())
}

#[test]
fn dc_and_ac_instances_do_not_share_settings_or_accept_stale_results() -> Result<(), String> {
    let mut dc = meter(1, "a")?;
    let mut ac = meter(2, "b")?;
    dc.configure(Settings {
        function: Function::Dcr,
        ..Settings::default()
    });
    let requests = [dc.request(), ac.request()];
    assert_eq!(requests[0].frequency_hz, None);
    assert_eq!(requests[1].frequency_hz, Some(1000.0));
    let results = solve(&requests, &["R1 a 0 500", "C1 b 0 1u"]).map_err(|e| format!("{e:?}"))?;
    let Measurement::DcOhms(r) = dc.measurement(&requests[0], &results)? else {
        return Err("Expected DCR".into());
    };
    check(r, 500.0);
    assert!(matches!(
        ac.measurement(&requests[1], &results)?,
        Measurement::Ac(_)
    ));
    assert!(dc.measurement(&requests[1], &results).is_err());
    ac.configure(Settings {
        frequency: Frequency::Hz120,
        ..Settings::default()
    });
    assert!(ac.measurement(&requests[1], &results).is_err());
    assert!(dc.measurement(&requests[0], &BTreeMap::new()).is_err());
    assert_eq!(read(&dc, &["C1 a 0 1u"])?, Measurement::Open);
    assert_eq!(read(&dc, &["L1 a 0 1m"])?, Measurement::Short);
    assert!(matches!(
        solve(&requests, &["V1 a 0 5"]),
        Err(ImpedanceError::Network(_))
    ));
    assert!(matches!(
        solve(&requests, &["D1 a 0 D"]),
        Err(ImpedanceError::Network(_))
    ));
    Ok(())
}
