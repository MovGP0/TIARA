//! Temporary DC branches for an instrument setup.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use super::{
    ChannelId, CircuitId, Connection, NodalCurrents, NodalPoint, TransientOptions,
    dc_nodal_currents,
};
use crate::{
    ac_solver,
    dc_solver::{self, Part, TransientState},
    simulator::Table,
    spice_netlist::Netlist,
};

/// Positive current flows into the positive terminal. Device models choose
/// the operating mode and enforce their own limits before each solve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DcElement {
    Volts(f64),
    Amperes(f64),
    Ohms(f64),
}

#[derive(Debug, Clone)]
pub struct DcDrive {
    pub connection: Connection,
    pub element: DcElement,
}

impl DcDrive {
    /// Validate a pending drive before replacing an active connection.
    ///
    /// # Errors
    /// Refuses missing leads, invalid values and shorted voltage sources.
    pub fn validate(&self) -> Result<(), String> {
        self.part().map(drop)
    }

    fn leads(&self) -> Result<(&str, &str), String> {
        let [Some(a), Some(b)] = self.connection.terminals()? else {
            return Err("Both drive terminals must be connected".into());
        };
        Ok((a, b))
    }

    fn part(&self) -> Result<Part, String> {
        let (a, b) = self.leads()?;
        let (from, to) = (a.to_owned(), b.to_owned());
        match self.element {
            DcElement::Volts(volts) if volts.is_finite() && a != b => {
                Ok(Part::Voltage { from, to, volts })
            }
            DcElement::Amperes(amps) if amps.is_finite() => Ok(Part::Current { from, to, amps }),
            DcElement::Ohms(ohms) if ohms.is_finite() && ohms > 0.0 && ohms.recip().is_finite() => {
                Ok(Part::Resistor { from, to, ohms })
            }
            _ => Err("Invalid DC drive or shorted voltage source".into()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerminalReading {
    pub volts: f64,
    /// Negative when a positive-voltage supply delivers current.
    pub amperes: f64,
}

/// All drive and probe readings come from the same settled operating point.
#[derive(Debug)]
pub struct DcSolution {
    circuit: CircuitId,
    table: Table,
    currents: NodalCurrents,
    readings: BTreeMap<ChannelId, TerminalReading>,
}

impl DcSolution {
    #[must_use]
    pub fn terminal(&self, channel: ChannelId) -> Option<TerminalReading> {
        self.readings.get(&channel).copied()
    }

    /// Borrow the solution for additional voltmeters or series probes.
    ///
    /// # Errors
    /// Refuses malformed solver rows.
    pub fn point(&self) -> Result<NodalPoint<'_>, String> {
        NodalPoint::new(
            self.circuit,
            &self.table.columns,
            &self.table.rows,
            &self.currents,
        )
    }
}

/// A circuit snapshot with an independently replaceable set of virtual devices.
#[derive(Debug)]
pub struct DcCircuit {
    circuit: CircuitId,
    netlist: Netlist,
    last: Option<DcSolution>,
}

impl DcCircuit {
    #[must_use]
    pub const fn new(circuit: CircuitId, netlist: Netlist) -> Self {
        Self {
            circuit,
            netlist,
            last: None,
        }
    }

    #[must_use]
    pub const fn last(&self) -> Option<&DcSolution> {
        self.last.as_ref()
    }

    /// Replace the full set of enabled drives. Omitted channels disconnect.
    ///
    /// # Errors
    /// A bad channel, conflicting drive or failed solve keeps the previous solution.
    pub fn apply(&mut self, drives: &[DcDrive]) -> Result<&DcSolution, String> {
        let solution = self.solve(drives)?;
        Ok(self.last.insert(solution))
    }

    fn parts(&self, drives: &[DcDrive]) -> Result<Vec<Part>, String> {
        let mut seen = BTreeSet::new();
        let mut parts = Vec::with_capacity(drives.len());
        for drive in drives {
            let channel = drive.connection.channel();
            if channel.instrument.circuit != self.circuit || !seen.insert(channel) {
                return Err("Foreign or duplicate drive channel".into());
            }
            parts.push(drive.part()?);
        }
        Ok(parts)
    }

    pub(super) fn solve(&self, drives: &[DcDrive]) -> Result<DcSolution, String> {
        let parts = self.parts(drives)?;
        let table =
            dc_solver::operating_point_with(&self.netlist, parts).map_err(|why| why.to_string())?;
        self.solution(drives, table)
    }

    pub(super) fn sample_at(
        &self,
        drives: &[DcDrive],
        options: TransientOptions,
        history: &mut Option<Arc<TransientState>>,
        seconds: f64,
        sampled: Option<usize>,
        cancelled: impl Fn() -> bool,
    ) -> Result<DcSolution, String> {
        let parts = self.parts(drives)?;
        let state = if let Some(state) = history {
            Arc::make_mut(state)
        } else {
            let initial = TransientState::with_drives(
                &self.netlist,
                options.initial_state,
                options.integration,
                options.max_step_seconds,
                parts.clone(),
            )
            .map_err(|why| why.to_string())?;
            Arc::make_mut(history.insert(Arc::new(initial)))
        };
        if seconds > 0.0 {
            state
                .advance_to(&self.netlist, seconds, parts, sampled, cancelled)
                .map_err(|why| why.to_string())?;
        }
        let sample = state.sample();
        let (Some((axis, columns)), [row]) = (sample.columns.split_first(), sample.rows.as_slice())
        else {
            return Err("Expected one transient sample".into());
        };
        if axis != "time" || row.first() != Some(&seconds) {
            return Err("Transient sample does not match the instrument clock".into());
        }
        self.solution(
            drives,
            Table {
                columns: columns.to_vec(),
                rows: vec![row[1..].to_vec()],
            },
        )
    }

    fn solution(&self, drives: &[DcDrive], table: Table) -> Result<DcSolution, String> {
        let currents = dc_nodal_currents(&self.netlist, &table, false)?;
        let point = NodalPoint::new(self.circuit, &table.columns, &table.rows, &currents)?;
        let mut readings = BTreeMap::new();
        let mut ordinal = ac_solver::voltage_branches(&self.netlist).count();
        for drive in drives {
            let (a, b) = drive.leads()?;
            let (volts, _) = point.voltage(a, b)?;
            let amperes = match drive.element {
                DcElement::Volts(_) => {
                    ordinal += 1;
                    point
                        .value(&format!("I(V{ordinal})"))
                        .ok_or("Missing source current")?
                }
                DcElement::Amperes(amps) => amps,
                DcElement::Ohms(ohms) => volts / ohms,
            };
            if !amperes.is_finite() {
                return Err("Instrument current is out of range".into());
            }
            readings.insert(
                drive.connection.channel(),
                TerminalReading { volts, amperes },
            );
        }
        Ok(DcSolution {
            circuit: self.circuit,
            table,
            currents,
            readings,
        })
    }
}
