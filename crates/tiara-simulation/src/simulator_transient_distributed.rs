//! Initial constraints for coupled windings and unenergized lossless lines.
use super::{BTreeSet, Error, InitialSample, Netlist, temporary_name, unsupported};
use crate::spice_commands::parse_number;

pub(super) fn prepare(
    netlist: &Netlist,
    index: usize,
    name: &str,
    sample: &mut InitialSample,
    used_names: &mut BTreeSet<String>,
) -> Result<(), Error> {
    let fields = netlist.lines[index]
        .split(';')
        .next()
        .unwrap_or_default()
        .split_ascii_whitespace()
        .collect::<Vec<_>>();
    if name.starts_with(['K', 'k']) {
        let invalid = || unsupported(name, "an unresolved or singular winding pair");
        let [_, first, second, factor] = fields.as_slice() else {
            return Err(invalid());
        };
        if first.eq_ignore_ascii_case(second) || !parse_number(factor).is_ok_and(|k| k.abs() < 1.0)
        {
            return Err(invalid());
        }
        for winding in [first, second] {
            if !winding.starts_with(['L', 'l'])
                || netlist
                    .lines
                    .iter()
                    .filter_map(|line| line.split_whitespace().next())
                    .filter(|device| device.eq_ignore_ascii_case(winding))
                    .count()
                    != 1
            {
                return Err(invalid());
            }
        }
        // Mutual inductance relates derivatives. At t=0 each winding is
        // replaced by its own prescribed current. Keep K on the main deck.
        if sample.bias.is_none() {
            sample.deck.lines[index].clear();
        }
        return Ok(());
    }

    let invalid = || {
        unsupported(
            name,
            "a transmission line other than an unenergized Z0/TD line",
        )
    };
    let [_, a, b, c, d, first, second] = fields.as_slice() else {
        return Err(invalid());
    };
    if sample.bias.is_some() {
        return Err(unsupported(
            name,
            "a clamped operating point with distributed line history",
        ));
    }
    let parameter = |key: &str| {
        [first, second]
            .into_iter()
            .filter_map(|word| word.split_once('='))
            .find(|(kind, _)| kind.eq_ignore_ascii_case(key))
            .and_then(|(_, value)| parse_number(value).ok())
            .filter(|value| *value > 0.0)
            .ok_or_else(invalid)
    };
    let impedance = parameter("Z0")?;
    parameter("TD")?;
    // Both incident waves are zero before the first propagation delay.
    // Each port independently presents its characteristic impedance.
    let near = temporary_name(used_names, name, 'R')?;
    let far = temporary_name(used_names, name, 'R')?;
    sample.deck.lines[index] = format!("{near} {a} {b} {impedance:e}");
    sample
        .deck
        .lines
        .push(format!("{far} {c} {d} {impedance:e}"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulator::Simulator;
    use crate::spice_netlist::{Analysis, TransientInitialState};

    fn deck(lines: &[&str], state: TransientInitialState) -> Netlist {
        Netlist {
            title: "Coupled storage".into(),
            lines: lines.iter().map(|line| (*line).to_owned()).collect(),
            asking: Some(Analysis::TransientConfigured {
                step: "1u".into(),
                stop: "20u".into(),
                start: "0".into(),
                max_step: Some("100n".into()),
                initial_state: state,
                integration: None,
            }),
            ..Netlist::default()
        }
    }

    #[test]
    fn embedded_storage_binds_parameters_and_refuses_unresolved_models() {
        let state = TransientInitialState::Saved;
        let circuit = hierarchy(state);
        let (prepared, _) = super::super::prepare(&circuit, state).unwrap();
        assert!(
            prepared
                .lines
                .iter()
                .any(|line| line.starts_with("CXTIARA_START_")
                    && line.trim_end().ends_with(" OUT 0 1e-6"))
        );
        assert!(
            prepared
                .lines
                .iter()
                .any(|line| line == ".IC V(0,OUT)=-2.5e-1")
        );
        for (line, name) in [
            ("Xmissing a 0 Unknown", "XMISSING"),
            (".include other.lib", ".INCLUDE"),
            ("Xbroken a 0 Cell PARAMS: missing=1", "XBROKEN"),
        ] {
            let mut invalid = circuit.clone();
            invalid.lines.push(line.into());
            let error = super::super::prepare(&invalid, state).err().unwrap();
            assert!(error.to_string().contains(name), "{error}");
        }
    }

    fn hierarchy(state: TransientInitialState) -> Netlist {
        deck(
            &[
                "V1 in 0 1",
                "Xdriver in OUT 0 Stage PARAMS: v=0.25",
                ".SUBCKT Stage a b g PARAMS: v=0",
                "Rdrive a b 1k",
                "Xstorage g b Cell PARAMS: preset={v}",
                ".ENDS Stage",
                ".SUBCKT Cell ref out PARAMS: preset=0",
                "C1 out ref 1u IC={preset}",
                ".ENDS Cell",
            ],
            state,
        )
    }

    #[test]
    fn installed_external_hierarchical_rc_uses_saved_zero_and_clamped_bias_modes() {
        let Some(simulator) = Simulator::found() else {
            return;
        };
        for (state, initial) in [
            (TransientInitialState::Saved, 0.25),
            (TransientInitialState::Zero, 0.0),
            (TransientInitialState::OperatingPoint, 0.5),
        ] {
            let mut circuit = hierarchy(state);
            if state == TransientInitialState::OperatingPoint {
                circuit.lines.push(".TIARA_INITIAL IC1 OUT 0 0.5".into());
            }
            let result = simulator.run(&circuit).unwrap();
            let volts = result.column("V(OUT)").unwrap();
            let amps = result.column("I(RXTIARA_START_1_RDRIVE)").unwrap();
            assert_eq!(volts.len(), 21);
            for (i, row) in result.rows.iter().enumerate() {
                let expected = (-row[0] / 1e-3).exp().mul_add(initial - 1.0, 1.0);
                let tolerance = if i == 0 { 1e-9 } else { 1e-5 };
                assert!((volts[i] - expected).abs() < tolerance, "{state:?} {row:?}");
                assert!(
                    amps[i].mul_add(1000.0, expected - 1.0).abs() < tolerance,
                    "{state:?} {row:?}"
                );
            }
        }
    }

    #[test]
    fn unresolved_windings_and_unverified_line_histories_are_named() {
        for (line, name) in [
            ("Kbad L1 L2 0.5", "Kbad"),
            ("Tbad a 0 b 0 Z0=50 TD=1n IC=1,0,0,0", "Tbad"),
            ("Tbad a 0 b 0 Z0=0 TD=1n", "Tbad"),
        ] {
            let state = TransientInitialState::Saved;
            let error = super::super::prepare(&deck(&[line], state), state)
                .err()
                .unwrap();
            assert!(error.to_string().contains(name), "{error}");
        }
    }

    #[test]
    fn installed_external_coupled_inductors_decay_in_common_and_differential_modes() {
        let Some(simulator) = Simulator::found() else {
            return;
        };
        for (preset, sign, tau) in [("1", 1.0, 0.0015), ("-1", -1.0, 0.0005)] {
            let circuit = deck(
                &[
                    "R1 a 0 1",
                    "R2 b 0 1",
                    "L1 a 0 1m IC=1",
                    &format!("L2 b 0 1m IC={preset}"),
                    "K1 L1 L2 0.5",
                ],
                TransientInitialState::Saved,
            );
            let table = simulator.run(&circuit).unwrap();
            for (name, factor) in [
                ("V(A)", -1.0),
                ("V(B)", -sign),
                ("I(L1)", 1.0),
                ("I(L2)", sign),
            ] {
                let values = table.column(name).unwrap();
                for (i, row) in table.rows.iter().enumerate() {
                    let expected = factor * (-row[0] / tau).exp();
                    assert!((values[i] - expected).abs() < 1e-5, "{name} {row:?}");
                }
            }
        }
    }

    #[test]
    fn installed_external_matched_line_delays_the_far_end_by_one_flight() {
        let Some(simulator) = Simulator::found() else {
            return;
        };
        for state in [TransientInitialState::Saved, TransientInitialState::Zero] {
            let circuit = deck(
                &[
                    "V1 in 0 1",
                    "R1 in a 50",
                    "T1 a 0 b 0 Z0=50 TD=10u",
                    "R2 b 0 50",
                ],
                state,
            );
            let table = simulator.run(&circuit).unwrap();
            for (name, magnitude, far) in [
                ("V(A)", 0.5, false),
                ("V(B)", 0.5, true),
                ("I(R1)", 0.01, false),
                ("I(R2)", 0.01, true),
            ] {
                let values = table.column(name).unwrap();
                assert_eq!(values.len(), 21);
                for (i, &actual) in values.iter().enumerate() {
                    if far && i == 10 {
                        continue;
                    }
                    let expected = if far && i < 10 { 0.0 } else { magnitude };
                    assert!((actual - expected).abs() < 1e-8, "{name} at {i}: {actual}");
                }
            }
        }
    }
}
