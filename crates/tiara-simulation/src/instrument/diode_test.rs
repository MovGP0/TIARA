//! Isolated, current-driven junction test. The temporary source lives only
//! for the duration of a solve and never enters a schematic or live clock.

use super::{ChannelId, CircuitId, Connection, DcCircuit, DcDrive, DcElement, Port};
use crate::spice_netlist::Netlist;
use std::collections::{BTreeMap, BTreeSet};

impl CircuitId {
    /// Solve the forward drop of one isolated generic junction per port.
    /// Reverse and open probes have no forward reading. A short is zero volts.
    ///
    /// # Errors
    /// Rejects foreign or coupled probes, compound diode networks and failed DC solves.
    pub fn test_diodes(
        self,
        junctions: &[[String; 2]],
        probes: &[Connection],
    ) -> Result<BTreeMap<ChannelId, Option<f64>>, String> {
        let mut nodes = BTreeSet::new();
        for [anode, cathode] in junctions {
            for node in [anode, cathode] {
                if anode != cathode && node != "0" && !nodes.insert(node) {
                    return Err("Diode test requires isolated junctions".into());
                }
            }
        }
        let mut readings = BTreeMap::new();
        let mut driven = BTreeSet::new();
        for probe in probes {
            let channel = probe.channel();
            if channel.instrument.circuit != self || readings.contains_key(&channel) {
                return Err("Foreign or duplicate diode probe".into());
            }
            let volts = match probe.terminals()? {
                [Some(a), Some(k)] if a == k => Some(0.0),
                [Some(a), Some(k)] => {
                    let pair = if a < k { (a, k) } else { (k, a) };
                    if !driven.insert(pair) {
                        return Err(
                            "Diode test signal interference. Disconnect the other meter.".into(),
                        );
                    }
                    if junctions.iter().any(|[hi, lo]| hi == a && lo == k) {
                        Some(self.forward_drop(channel)?)
                    } else {
                        None
                    }
                }
                _ => None,
            };
            readings.insert(channel, volts);
        }
        Ok(readings)
    }

    fn forward_drop(self, channel: ChannelId) -> Result<f64, String> {
        // Choose K as the local reference even for a floating DUT.
        let mut circuit = DcCircuit::new(
            self,
            Netlist {
                lines: vec!["Dtest anode 0 D".into()],
                ..Netlist::default()
            },
        );
        let source = DcDrive {
            connection: self.connect(
                channel,
                Port::Terminals([Some("anode".into()), Some("0".into())]),
            )?,
            // Positive drive current is drawn from HI. Inject it instead.
            element: DcElement::Amperes(-1e-3),
        };
        let drop = circuit
            .apply(&[source])?
            .terminal(channel)
            .ok_or("Missing diode reading")?
            .volts;
        if !drop.is_finite() || drop < 0.0 {
            return Err("Invalid forward diode drop".into());
        }
        Ok(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{dc_solver::diode, instrument::InstrumentId};

    #[test]
    fn polarized_drive_solves_a_junction_and_distinguishes_open_and_short() -> Result<(), String> {
        let id = CircuitId(7);
        let port = |n, hi: &str, lo: &str| {
            id.connect(
                ChannelId {
                    instrument: InstrumentId {
                        circuit: id,
                        instance: n,
                    },
                    channel: 1,
                },
                Port::Terminals([Some(hi.into()), Some(lo.into())]),
            )
        };
        let forward = port(1, "a", "k")?;
        let reverse = port(2, "k", "a")?;
        let short = port(3, "a", "a")?;
        let open = port(4, "a", "loose")?;
        let fixture = [["a".to_owned(), "k".to_owned()]];
        let result = id.test_diodes(&fixture, &[forward.clone(), short.clone(), open.clone()])?;
        let drop = result[&forward.channel()].ok_or("Forward junction was open")?;
        assert!((diode::current(drop) - 1e-3).abs() < 1e-9, "{drop}");
        assert_eq!(result[&short.channel()], Some(0.0));
        assert_eq!(result[&open.channel()], None);
        assert_eq!(
            id.test_diodes(&fixture, std::slice::from_ref(&reverse))?[&reverse.channel()],
            None
        );
        assert!(id.test_diodes(&fixture, &[forward, reverse]).is_err());
        assert!(
            id.test_diodes(
                &[fixture[0].clone(), ["k".into(), "third".into()]],
                &[short]
            )
            .is_err()
        );
        Ok(())
    }
}
