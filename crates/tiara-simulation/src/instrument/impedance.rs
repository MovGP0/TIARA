use std::collections::{BTreeMap, BTreeSet};

use super::{ChannelId, CircuitId, Connection};
use crate::ac_solver::{ImpedanceNetwork, PortImpedance};
use crate::dc_solver::{Error, Part, ends_of, uncharged_parts};
use crate::spice_netlist::Netlist;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImpedanceMethod {
    TwoWire,
    /// Only the force port supplies a current. Sense is an ideal voltmeter.
    Kelvin {
        sense: Connection,
    },
    Capacitance,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImpedanceTest {
    pub connection: Connection,
    pub method: ImpedanceMethod,
    /// None selects DC resistance. An AC test needs positive, finite hertz.
    pub frequency_hz: Option<f64>,
}

impl ImpedanceTest {
    fn validate_method(&self) -> Result<(), String> {
        match &self.method {
            ImpedanceMethod::TwoWire => Ok(()),
            ImpedanceMethod::Kelvin { sense } => {
                if self.frequency_hz.is_some()
                    || sense.channel.instrument != self.connection.channel.instrument
                    || sense.channel == self.connection.channel
                {
                    return Err(
                        "Kelvin sensing requires a separate channel on the same DC meter".into(),
                    );
                }
                if sense.terminals()?.contains(&None)
                    || self.connection.terminals()?.contains(&None)
                {
                    return Err("Connect both force leads and both sense leads".into());
                }
                Ok(())
            }
            ImpedanceMethod::Capacitance => self
                .frequency_hz
                .map(|_| ())
                .ok_or_else(|| "Capacitance requires an AC test".into()),
        }
    }
}

/// Restrict the measured branch, allowing independent devices with a common return.
/// A component must be reachable from either probe without crossing the other.
fn validate_branch(
    parts: &[Part],
    port: [Option<&str>; 2],
    method: &ImpedanceMethod,
) -> Result<(), String> {
    let [Some(a), Some(b)] = port else {
        return Ok(());
    };
    if a == b {
        return Ok(());
    }
    let mut edges = BTreeMap::<_, Vec<_>>::new();
    for (index, part) in parts.iter().enumerate() {
        let [left, right] = ends_of(part);
        edges.entry(left).or_default().push((index, right));
        edges.entry(right).or_default().push((index, left));
    }
    let walk = |start, stop| {
        let mut visited = BTreeSet::new();
        let mut found = BTreeSet::new();
        let mut pending = vec![start];
        while let Some(node) = pending.pop() {
            if node != stop && visited.insert(node) {
                for &(index, next) in edges.get(node).into_iter().flatten() {
                    found.insert(index);
                    pending.push(next);
                }
            }
        }
        found
    };
    let forward = walk(a, b);
    let reverse = walk(b, a);
    for &index in forward.intersection(&reverse) {
        match (method, &parts[index]) {
            (ImpedanceMethod::Kelvin { .. }, Part::Resistor { ohms, .. }) if *ohms >= 0.0 => {}
            (ImpedanceMethod::Capacitance, Part::Capacitor { farads, .. }) if *farads > 0.0 => {}
            (ImpedanceMethod::Capacitance, _) => {
                return Err("CAP requires an isolated network of ideal capacitors".into());
            }
            _ => return Err("Four-wire resistance requires a passive resistor network".into()),
        }
    }
    Ok(())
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
            test.validate_method().map_err(invalid)?;
            if let ImpedanceMethod::Kelvin { sense } = &test.method
                && !channels.insert(sense.channel)
            {
                return Err(invalid("Duplicate Kelvin sense channel".into()));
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
            let passive = group
                .iter()
                .any(|&i| !matches!(tests[i].method, ImpedanceMethod::TwoWire))
                .then(|| uncharged_parts(&netlist))
                .transpose()
                .map_err(ImpedanceError::Network)?;
            for &i in group {
                let channel = tests[i].connection.channel;
                let invalid = |why| ImpedanceError::Channel(channel, why);
                let method = &tests[i].method;
                if let Some(parts) = &passive
                    && !matches!(method, ImpedanceMethod::TwoWire)
                {
                    validate_branch(parts, terminals[i], method).map_err(invalid)?;
                }
                let reading = match method {
                    ImpedanceMethod::Kelvin { sense } => network
                        .kelvin(terminals[i], sense.terminals().map_err(invalid)?)
                        .map_err(invalid)?,
                    _ => network
                        .measure(terminals[i])
                        .map_err(|why| invalid(why.to_string()))?,
                };
                readings.insert(channel, reading);
            }
        }
        Ok(readings)
    }
}
