use std::collections::{BTreeMap, BTreeSet};

use super::{ChannelId, CircuitId, Connection};
use crate::ac_solver::{ImpedanceNetwork, PortImpedance};
use crate::dc_solver::Error;
use crate::spice_netlist::Netlist;

#[derive(Debug, Clone)]
pub struct ImpedanceTest {
    pub connection: Connection,
    /// None selects DC resistance. An AC test needs positive, finite hertz.
    pub frequency_hz: Option<f64>,
}

#[derive(Debug)]
pub enum ImpedanceError {
    Deck(String),
    Network(Error),
    Coupled(ChannelId),
    Channel(ChannelId, String),
}

impl CircuitId {
    /// Read one port of an already prepared nodal solution.
    ///
    /// # Errors
    /// Refuses a foreign or unsuitable port and unsolvable networks.
    pub fn nodal_impedance(
        self,
        network: &ImpedanceNetwork,
        connection: &Connection,
    ) -> Result<PortImpedance, String> {
        if connection.channel.instrument.circuit != self {
            return Err("The instrument belongs to another circuit".into());
        }
        network
            .measure(connection.terminals()?)
            .map_err(|why| why.to_string())
    }

    /// Drive isolated ports, preparing a single network per distinct test frequency.
    /// Each network must isolate the entire set of meters, even across frequencies.
    ///
    /// # Errors
    /// Rejects invalid channels, powered networks, coupling or a failed solve
    /// without returning a partial set of readings.
    pub fn test_impedances(
        self,
        tests: &[ImpedanceTest],
        mut deck: impl FnMut(Option<f64>) -> Result<Netlist, String>,
    ) -> Result<BTreeMap<ChannelId, PortImpedance>, ImpedanceError> {
        let mut channels = BTreeSet::new();
        let mut terminals = Vec::with_capacity(tests.len());
        let mut order = Vec::with_capacity(tests.len());
        for (index, test) in tests.iter().enumerate() {
            let channel = test.connection.channel;
            let invalid = |why| ImpedanceError::Channel(channel, why);
            if channel.instrument.circuit != self || !channels.insert(channel) {
                return Err(invalid("Foreign or duplicate instrument channel".into()));
            }
            if test
                .frequency_hz
                .is_some_and(|hz| !hz.is_finite() || hz <= 0.0)
            {
                return Err(invalid("Invalid impedance test frequency".into()));
            }
            terminals.push(test.connection.terminals().map_err(invalid)?);
            order.push(index);
        }
        let hz = |i: usize| tests[i].frequency_hz.unwrap_or_default();
        order.sort_by(|&a, &b| hz(a).total_cmp(&hz(b)));
        let mut readings = BTreeMap::new();
        for group in order.chunk_by(|&a, &b| hz(a).to_bits() == hz(b).to_bits()) {
            let frequency = tests[group[0]].frequency_hz;
            let netlist = deck(frequency).map_err(ImpedanceError::Deck)?;
            let network = ImpedanceNetwork::for_active_meter(&netlist, frequency)
                .map_err(ImpedanceError::Network)?;
            if let Some(i) = network.coupled_meter(&terminals) {
                return Err(ImpedanceError::Coupled(tests[i].connection.channel));
            }
            for &i in group {
                let channel = tests[i].connection.channel;
                let reading = network
                    .measure(terminals[i])
                    .map_err(|why| ImpedanceError::Channel(channel, why.to_string()))?;
                readings.insert(channel, reading);
            }
        }
        Ok(readings)
    }
}
