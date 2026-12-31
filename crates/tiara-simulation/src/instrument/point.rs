use std::collections::BTreeMap;

use super::{CircuitId, Clock, Connection, Frame, Port, Sample};
use crate::{
    ac_response, ac_solver,
    simulator::Table,
    spice_netlist::{GROUND, Netlist},
};

/// Signed DC amperes or complex RMS amperes on the voltage table's phase basis.
pub type NodalCurrents = BTreeMap<String, (f64, f64)>;

mod currents;
pub use currents::{result_currents, result_currents_external};

// A results table reads every branch. Reuse the uniqueness check as a
// lookup index instead of scanning the voltage row for each terminal.
fn indexed_row(columns: &[String], row: &[f64]) -> Result<BTreeMap<String, f64>, String> {
    let invalid = "Incomplete, ambiguous or non-finite instrument samples";
    if columns.is_empty() || columns.len() != row.len() {
        return Err(invalid.into());
    }
    let mut samples = BTreeMap::new();
    for (name, &value) in columns.iter().zip(row) {
        if !value.is_finite() || samples.insert(name.to_ascii_uppercase(), value).is_some() {
            return Err(invalid.into());
        }
    }
    Ok(samples)
}

/// Resolve the built-in solver's ordinal currents or the external solver's named currents.
/// Missing channels remain unavailable.
///
/// # Errors
/// Rejects invalid rows and ambiguous branch identities.
pub fn dc_nodal_currents(
    netlist: &Netlist,
    table: &Table,
    external: bool,
) -> Result<NodalCurrents, String> {
    let [row] = table.rows.as_slice() else {
        return Err("Expected one DC operating point".into());
    };
    let samples = indexed_row(&table.columns, row)?;
    let mut currents = NodalCurrents::new();
    let voltage = ac_solver::voltage_branches(netlist)
        .enumerate()
        .map(|(index, branch)| (branch, format!("I(V{})", index + 1)));
    let coils = crate::dc_solver::winding_names(netlist)
        .enumerate()
        .map(|(index, branch)| (branch, format!("I(L{})", index + 1)));
    let mut named = netlist
        .lines
        .iter()
        .filter_map(|line| line.split_whitespace().next())
        .map(|branch| (branch, format!("I({})", branch.to_ascii_uppercase())));
    let store = |(branch, column): (&str, String)| {
        let Some(&value) = samples.get(&column) else {
            return Ok(());
        };
        if currents
            .insert(branch.to_ascii_uppercase(), (value, 0.0))
            .is_some()
        {
            return Err(format!("Duplicate current branch {branch}"));
        }
        Ok(())
    };
    if external {
        named.try_for_each(store)?;
    } else {
        voltage.chain(coils).try_for_each(store)?;
    }
    Ok(currents)
}

/// Separate branch phasors and normalize one AC result for the node probes.
///
/// # Errors
/// Refuses incomplete or ambiguous voltage and current pairs.
pub fn split_ac_nodal_samples(table: Table) -> Result<(Table, NodalCurrents), String> {
    let [row] = table.rows.as_slice() else {
        return Err("AC nodal analysis requires exactly one frequency".into());
    };
    indexed_row(&table.columns, row)?;
    if ac_response::column_pairs(&table.columns, &table.rows).is_ok() {
        return Ok((table, NodalCurrents::new()));
    }
    let bad = || {
        "The AC result needs paired magnitude and phase or real and imaginary phasors".to_owned()
    };
    let [axis, traces @ ..] = table.columns.as_slice() else {
        return Err(bad());
    };
    let (traces, remainder) = traces.as_chunks::<2>();
    if !axis.eq_ignore_ascii_case("frequency") || !remainder.is_empty() {
        return Err(bad());
    }
    let mut columns = vec!["frequency".to_owned()];
    let mut values = vec![row[0]];
    let mut currents = NodalCurrents::new();
    for (names, point) in traces.iter().zip(row[1..].as_chunks::<2>().0) {
        if let Some(node) = names[0]
            .strip_prefix("V(")
            .and_then(|name| name.strip_suffix(')'))
        {
            if names[1] != format!("P({node})") {
                return Err(bad());
            }
            columns.extend_from_slice(names);
            values.extend_from_slice(point);
            continue;
        }
        let name = names[0]
            .strip_prefix("Re(")
            .and_then(|name| name.strip_suffix(')'))
            .ok_or_else(bad)?;
        if names[1] != format!("Im({name})") {
            return Err(bad());
        }
        if let Some(node) = name
            .strip_prefix("V(")
            .and_then(|node| node.strip_suffix(')'))
        {
            columns.extend([name.to_owned(), format!("P({node})")]);
            values.extend([
                point[0].hypot(point[1]),
                point[1].atan2(point[0]).to_degrees(),
            ]);
        } else if let Some(branch) = name
            .strip_prefix("I(")
            .and_then(|name| name.strip_suffix(')'))
        {
            if currents
                .insert(branch.to_ascii_uppercase(), (*point).into())
                .is_some()
            {
                return Err(bad());
            }
        } else {
            return Err(bad());
        }
    }
    let voltages = Table {
        columns,
        rows: vec![values],
    };
    ac_response::column_pairs(&voltages.columns, &voltages.rows)?;
    Ok((voltages, currents))
}

/// RMS phasors remain separate from instantaneous clock samples.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointReading {
    DcVolts(f64),
    DcAmperes(f64),
    AcVolts { frequency_hz: f64, rms: (f64, f64) },
    AcAmperes { frequency_hz: f64, rms: (f64, f64) },
}

/// One operating point or a normalized single-frequency solution.
#[derive(Debug)]
pub struct NodalPoint<'a> {
    circuit: CircuitId,
    samples: BTreeMap<String, f64>,
    currents: &'a NodalCurrents,
    frequency_hz: Option<f64>,
}

impl<'a> NodalPoint<'a> {
    /// Index the solver's voltage table and borrow its branch currents.
    ///
    /// # Errors
    /// Requires a unique finite row and consistent DC or AC units.
    pub fn new(
        circuit: CircuitId,
        columns: &[String],
        rows: &[Vec<f64>],
        currents: &'a NodalCurrents,
    ) -> Result<Self, String> {
        let [row] = rows else {
            return Err("Expected one nodal solution".into());
        };
        let samples = indexed_row(columns, row)?;
        let frequency_hz = if columns[0].eq_ignore_ascii_case("frequency") {
            ac_response::column_pairs(columns, rows)?;
            Some(row[0])
        } else {
            if columns.iter().any(|name| {
                name.eq_ignore_ascii_case("time")
                    || name.eq_ignore_ascii_case("frequency")
                    || name.starts_with("P(")
            }) {
                return Err("Expected a DC operating point or normalized AC result".into());
            }
            None
        };
        if currents.values().any(|&(re, im)| {
            !re.is_finite() || !im.is_finite() || (frequency_hz.is_none() && im != 0.0)
        }) {
            return Err("Invalid branch current for nodal solution".into());
        }
        Ok(Self {
            circuit,
            samples,
            currents,
            frequency_hz,
        })
    }

    pub(super) fn value(&self, name: &str) -> Option<f64> {
        self.samples.get(&name.to_ascii_uppercase()).copied()
    }

    fn node(&self, name: &str) -> Result<(f64, f64), String> {
        if name == GROUND {
            return Ok((0.0, 0.0));
        }
        let value = self
            .value(&format!("V({name})"))
            .ok_or_else(|| format!("This result has no voltage for node {name}."))?;
        if self.frequency_hz.is_none() || value == 0.0 {
            return Ok((value, 0.0));
        }
        let angle = self
            .value(&format!("P({name})"))
            .ok_or_else(|| format!("This result has no phase for node {name}."))?;
        let (sine, cosine) = angle.rem_euclid(360.0).to_radians().sin_cos();
        Ok((value * cosine, value * sine))
    }

    /// Positive minus negative in signed DC volts or complex RMS volts.
    ///
    /// # Errors
    /// Rejects missing voltages and out-of-range differences.
    pub fn voltage(&self, positive: &str, negative: &str) -> Result<(f64, f64), String> {
        let (a, b) = self.node(positive)?;
        let (c, d) = self.node(negative)?;
        let difference = (a - c, b - d);
        if !difference.0.hypot(difference.1).is_finite() {
            return Err("Differential voltage exceeds the measurement range".into());
        }
        Ok(difference)
    }

    /// Signed DC amperes or complex RMS amperes through a series branch.
    ///
    /// # Errors
    /// Refuses missing branch samples.
    pub fn current(&self, branch: &str) -> Result<(f64, f64), String> {
        self.currents
            .get(&branch.to_ascii_uppercase())
            .copied()
            .ok_or_else(|| format!("This result has no current for branch {branch}."))
    }

    /// Measure a channel without loading or rewiring its circuit.
    ///
    /// # Errors
    /// Rejects disconnected, foreign, digital or unavailable channels.
    pub fn read(&self, connection: &Connection) -> Result<PointReading, String> {
        if self.circuit != connection.channel.instrument.circuit {
            return Err("The instrument belongs to another circuit".into());
        }
        match connection.port() {
            Port::Terminals([Some(positive), Some(negative)]) => {
                let rms = self.voltage(positive, negative)?;
                Ok(self
                    .frequency_hz
                    .map_or(PointReading::DcVolts(rms.0), |frequency_hz| {
                        PointReading::AcVolts { frequency_hz, rms }
                    }))
            }
            Port::Branch(branch) => {
                let rms = self.current(branch)?;
                Ok(self
                    .frequency_hz
                    .map_or(PointReading::DcAmperes(rms.0), |frequency_hz| {
                        PointReading::AcAmperes { frequency_hz, rms }
                    }))
            }
            Port::Terminals(_) => Err("Open measurement lead".into()),
            Port::Digital(_) => Err("A digital channel needs a digital timing sample".into()),
        }
    }

    pub(super) fn instant(&self, probe: &Connection) -> Result<Sample, String> {
        match self.read(probe)? {
            PointReading::DcVolts(value) => Ok(Sample::Volts(value)),
            PointReading::DcAmperes(value) => Ok(Sample::Amperes(value)),
            _ => Err("An RMS phasor is not an instantaneous sample".into()),
        }
    }

    /// Capture all signed DC readings at the same simulation tick.
    ///
    /// # Errors
    /// Refuses AC phasors, invalid connections and rejected clock frames.
    pub fn capture(
        &self,
        clock: &mut Clock,
        at_ps: u64,
        probes: &[Connection],
    ) -> Result<Frame, String> {
        let mut samples = Vec::with_capacity(probes.len());
        for probe in probes {
            samples.push((probe, self.instant(probe)?));
        }
        clock.capture(at_ps, samples)
    }
}
