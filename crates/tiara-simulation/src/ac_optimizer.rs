//! A bounded search of the complex AC response at one frequency.
//!
//! This is an AC calculation, independent of the legacy DC optimization alias.
//! It returns a suggestion and never edits the supplied netlist.

use std::collections::BTreeSet;

use crate::dc_solver::{self, Error};
use crate::optimizer::{Found, HALVINGS};
use crate::spice_netlist::{Netlist, Sweep};

#[derive(Debug, Clone, PartialEq)]
pub struct Goal {
    pub node: String,
    pub frequency: f64,
    /// Voltage magnitude in volts, not phase, gain or decibels.
    pub magnitude: f64,
}

/// Return the actual non-ground output nodes of a supported AC circuit.
///
/// # Errors
/// Refuses netlist diagnostics and unsupported component/source syntax by name.
/// Independent sources use the shared reader's checked DC and AC fields.
pub fn output_nodes(netlist: &Netlist) -> Result<Vec<String>, Error> {
    let parts = dc_solver::read_netlist(netlist)?;
    let mut names = BTreeSet::new();
    for line in &netlist.lines {
        let words = line.split_whitespace().collect::<Vec<_>>();
        let name = words.first().copied().unwrap_or_default();
        if !names.insert(name.to_ascii_uppercase()) {
            return Err(Error::Beyond(format!("duplicate component {name}")));
        }
        let valid = match name.as_bytes().first().map(u8::to_ascii_uppercase) {
            Some(b'R' | b'C' | b'L') => words.len() == 4,
            Some(b'V' | b'I') => true,
            _ => false,
        };
        if !valid {
            return Err(Error::Beyond(format!("AC optimization of {name}")));
        }
    }
    Ok(dc_solver::nodes_of(&parts).into_keys().collect())
}

/// Find a positive R, L or C value that reaches the requested AC magnitude.
///
/// The endpoints must bracket the goal. Bisection finds a crossing within
/// that bracket; it does not search outside it or promise a unique solution.
/// A returned response must meet a relative magnitude residual of `1e-8`.
///
/// # Errors
/// Refuses unsupported circuits, ambiguous controls, absent output nodes,
/// invalid or unbracketed goals, and singular or nonfinite AC responses.
pub fn optimise(
    netlist: &Netlist,
    control: &str,
    goal: &Goal,
    from: f64,
    to: f64,
) -> Result<Found, Error> {
    if !(from.is_finite()
        && to.is_finite()
        && from > 0.0
        && to > from
        && goal.frequency.is_finite()
        && goal.frequency > 0.0
        && goal.magnitude.is_finite()
        && goal.magnitude >= 0.0)
    {
        return Err(Error::DoesNotSettle);
    }
    if !output_nodes(netlist)?.contains(&goal.node) {
        return Err(Error::Beyond(format!("output node {}", goal.node)));
    }
    let index = netlist
        .lines
        .iter()
        .position(|line| {
            line.split_whitespace()
                .next()
                .is_some_and(|name| name.eq_ignore_ascii_case(control))
        })
        .ok_or_else(|| Error::Beyond(control.to_owned()))?;
    let words = netlist.lines[index].split_whitespace().collect::<Vec<_>>();
    if !matches!(
        words[0].as_bytes().first().map(u8::to_ascii_uppercase),
        Some(b'R' | b'L' | b'C')
    ) {
        return Err(Error::Beyond(format!(
            "AC control {control}; choose R, L or C"
        )));
    }
    let sample = |value: f64| -> Result<f64, Error> {
        let mut trial = netlist.clone();
        trial.lines[index] = format!("{} {} {} {value}", words[0], words[1], words[2]);
        let table =
            crate::ac_solver::ac_sweep(&trial, Sweep::Linear, 1, goal.frequency, goal.frequency)?;
        table
            .column(&format!("V({})", goal.node))
            .and_then(|column| column.first().copied())
            .filter(|value| value.is_finite())
            .ok_or(Error::DoesNotSettle)
    };
    let (mut low, mut high) = (from, to);
    let mut at_low = sample(low)? - goal.magnitude;
    let at_high = sample(high)? - goal.magnitude;
    for (value, error) in [(low, at_low), (high, at_high)] {
        let reached = error + goal.magnitude;
        let tolerance = 64.0 * f64::EPSILON * reached.abs().max(goal.magnitude);
        if error.abs() <= tolerance {
            return Ok(Found { value, reached });
        }
    }
    if at_low.signum() == at_high.signum() {
        return Err(Error::DoesNotSettle);
    }
    for _ in 0..HALVINGS {
        let middle = f64::midpoint(low, high);
        let reached = sample(middle)?;
        let error = reached - goal.magnitude;
        if error == 0.0 {
            return Ok(Found {
                value: middle,
                reached,
            });
        }
        if error.signum() == at_low.signum() {
            low = middle;
            at_low = error;
        } else {
            high = middle;
        }
    }
    let value = f64::midpoint(low, high);
    let reached = sample(value)?;
    if (reached - goal.magnitude).abs() > 1e-8 * reached.abs().max(goal.magnitude) {
        return Err(Error::DoesNotSettle);
    }
    Ok(Found { value, reached })
}

#[cfg(test)]
mod tests;
