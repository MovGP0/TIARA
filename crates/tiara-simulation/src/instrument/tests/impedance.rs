use super::*;
use crate::ac_solver::{ImpedanceNetwork, PortImpedance};
use crate::spice_netlist::Netlist;

fn deck(cards: &[&str]) -> Netlist {
    Netlist {
        lines: cards.iter().map(|line| (*line).to_owned()).collect(),
        ..Netlist::default()
    }
}

fn probe(instance: u64, node: &str, hz: Option<f64>) -> Result<ImpedanceTest, String> {
    Ok(ImpedanceTest {
        method: crate::instrument::ImpedanceMethod::TwoWire,
        connection: CIRCUIT.connect(
            id(CIRCUIT, instance, 0),
            Port::Terminals([Some(node.into()), Some("0".into())]),
        )?,
        frequency_hz: hz,
    })
}

#[test]
fn active_ports_share_decks_and_retain_dc_and_complex_results() -> Result<(), String> {
    use std::f64::consts::TAU;
    let tests = [
        probe(1, "c", Some(120.0))?,
        probe(2, "l", Some(50.0))?,
        probe(3, "r", None)?,
        probe(4, "0", Some(50.0))?,
        probe(5, "isolated", None)?,
    ];
    let mut calls = Vec::new();
    let results = CIRCUIT
        .test_impedances(&tests, |hz| {
            calls.push(hz);
            Ok(deck(&["C1 c 0 10n", "L1 l 0 3m", "R1 r 0 2k"]))
        })
        .map_err(|why| format!("{why:?}"))?;
    assert_eq!(calls, [None, Some(50.0), Some(120.0)]);
    let result = |i| results[&id(CIRCUIT, i, 0)];
    for (i, re, im) in [
        (1, 0.0, -1.0 / (TAU * 120.0 * 1e-8)),
        (2, 0.0, TAU * 50.0 * 0.003),
        (3, 2000.0, 0.0),
    ] {
        let (Some(z), Some(_)) = result(i).quantities() else {
            return Err("Missing finite impedance".into());
        };
        assert!((z.real - re).abs() < 1e-8);
        assert!((z.imaginary - im).abs() < 1e-8);
    }
    assert_eq!(result(4), PortImpedance::Short);
    assert_eq!(result(5), PortImpedance::Open);
    Ok(())
}

#[test]
fn invalid_or_foreign_active_channels_fail_before_preparing_a_deck() -> Result<(), String> {
    let reject = |circuit: CircuitId, tests: &[ImpedanceTest]| {
        assert!(matches!(
            circuit.test_impedances(tests, |_| unreachable!()),
            Err(ImpedanceError::Channel(..))
        ));
    };
    for hz in [-1.0, 0.0, f64::NAN, f64::INFINITY] {
        reject(CIRCUIT, &[probe(1, "c", Some(hz))?]);
    }
    reject(OTHER, &[probe(1, "r", None)?]);
    reject(CIRCUIT, &[probe(1, "r", None)?, probe(1, "l", Some(50.0))?]);
    reject(
        CIRCUIT,
        &[ImpedanceTest {
            method: crate::instrument::ImpedanceMethod::TwoWire,
            connection: CIRCUIT.connect(id(CIRCUIT, 1, 0), Port::Branch("V1".into()))?,
            frequency_hz: None,
        }],
    );
    Ok(())
}

#[test]
fn only_nodal_probes_suppress_sources_and_active_tests_fail_as_a_batch() -> Result<(), String> {
    let powered = deck(&["V1 in 0 10", "R1 in out 1k", "R2 out 0 1k"]);
    let test = probe(1, "out", None)?;
    let network = ImpedanceNetwork::from_netlist(&powered, None).map_err(|e| e.to_string())?;
    let (Some(z), _) = CIRCUIT
        .nodal_impedance(&network, &test.connection)?
        .quantities()
    else {
        return Err("Missing resistance".into());
    };
    assert!((z.real - 500.0).abs() < 1e-10);
    assert!(OTHER.nodal_impedance(&network, &test.connection).is_err());
    let tests = [test, probe(2, "r", Some(1000.0))?];
    assert!(matches!(
        CIRCUIT.test_impedances(&tests, |_| Ok(powered.clone())),
        Err(ImpedanceError::Network(_))
    ));
    assert!(
        matches!(CIRCUIT.test_impedances(&tests, |_| Ok(deck(&["R1 out 0 1k", "R2 r 0 2k", "C1 out r 10n"]))),
        Err(ImpedanceError::Coupled(channel)) if channel == id(CIRCUIT, 2, 0))
    );
    assert!(matches!(
        CIRCUIT.test_impedances(&tests, |_| Ok(deck(&["D1 out 0 D"]))),
        Err(ImpedanceError::Network(_))
    ));
    Ok(())
}
