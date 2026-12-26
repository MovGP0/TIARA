//! Changing one part until another behaves as it should.
//!
//! This is what the five optimization commands mean. The sheet already
//! knows which two parts are meant - `Analysis > Select Optimization
//! Target` and `Select Control Object` pick them by clicking - and
//! [`crate::dc_solver`] can say what a circuit does. What was missing was
//! the search between them.
//!
//! **Bisection**, because the question is one-dimensional and the answer
//! has to be trustworthy. A value is looked for between two ends that the
//! goal lies between; the middle is tried, and whichever half still holds
//! the answer is kept. It cannot run away and it cannot mistake a local dip
//! for the answer, which a gradient search on a circuit easily does.
//!
//! **A bracket that does not hold the goal is refused rather than searched
//! outward from.** Widening the ends until something is found would answer
//! a different question from the one asked, and the caller knows what range
//! its part is allowed to take.

use crate::dc_solver::{self, Error};
use crate::spice_netlist::Netlist;

pub mod temperature;

/// How many halvings before the answer is called good enough.
///
/// Each one halves what is left, so forty takes any range down by a factor
/// of about a million million - far past what a component value means.
pub const HALVINGS: usize = 40;

/// What is being aimed at.
#[derive(Debug, Clone, PartialEq)]
pub struct Goal {
    /// The node whose voltage is being shaped, as the netlist names it.
    pub node: String,
    /// What it should come to.
    pub value: f64,
}

/// What the search found.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// What the control part should be worth.
    pub value: f64,
    /// What the target came to at that value.
    pub reached: f64,
}

/// Looks for the value of one part that brings a node to a goal.
///
/// `control` is the part to change, named as the netlist names it. The two
/// ends are the range it is allowed to take.
///
/// # Errors
///
/// [`Error::Beyond`] where the circuit has no such part or no such node,
/// and [`Error::DoesNotSettle`] where the range makes no sense or does not
/// hold the goal between its ends.
pub fn optimise(
    netlist: &Netlist,
    control: &str,
    goal: &Goal,
    from: f64,
    to: f64,
) -> Result<Found, Error> {
    let sensible = from.is_finite() && to.is_finite() && to > from;
    if !sensible {
        return Err(Error::DoesNotSettle);
    }
    let which = netlist
        .lines
        .iter()
        .position(|line| {
            line.split_whitespace()
                .next()
                .is_some_and(|name| name.eq_ignore_ascii_case(control))
        })
        .ok_or_else(|| Error::Beyond(control.to_owned()))?;

    let missed = |value: f64| -> Result<f64, Error> {
        let mut lines = netlist.lines.clone();
        lines[which] = with_value(&netlist.lines[which], value)?;
        let table = dc_solver::operating_point(&Netlist {
            lines,
            ..netlist.clone()
        })?;
        let reached = table
            .column(&format!("V({})", goal.node))
            .and_then(|it| it.first().copied())
            .ok_or_else(|| Error::Beyond(goal.node.clone()))?;
        Ok(reached - goal.value)
    };

    let (mut low, mut high) = (from, to);
    let (at_low, at_high) = (missed(low)?, missed(high)?);
    // The goal has to lie between the ends, or there is nothing here to
    // find and saying so is better than returning an end.
    if at_low.signum() == at_high.signum() {
        return Err(Error::DoesNotSettle);
    }

    for _ in 0..HALVINGS {
        let middle = f64::midpoint(low, high);
        let at_middle = missed(middle)?;
        if at_middle == 0.0 {
            return Ok(Found {
                value: middle,
                reached: goal.value,
            });
        }
        if at_middle.signum() == at_low.signum() {
            low = middle;
        } else {
            high = middle;
        }
    }

    let value = f64::midpoint(low, high);
    Ok(Found {
        value,
        reached: missed(value)? + goal.value,
    })
}

/// One line of a netlist with its value changed.
fn with_value(line: &str, value: f64) -> Result<String, Error> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let (Some(name), Some(from), Some(to)) = (words.first(), words.get(1), words.get(2)) else {
        return Err(Error::Unreadable(line.to_owned()));
    };
    Ok(format!("{name} {from} {to} {value}"))
}

#[cfg(test)]
#[path = "optimizer_tests.rs"]
mod optimizer_tests;
