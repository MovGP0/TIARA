//! The Netlist Editor's parameter acceptance and first-directive decision.
//!
//! `FUN_01532880` commits the full parameter block on OK but selects at most
//! one source directive. The default nominal temperature is a special baseline.
//! [`commit_parameter_update`] rewrites the first live matching `.OPTIONS`
//! or `.TRAN` card in one undo step. Missing cards leave the source alone.
//! The change keeps unrelated selections and comments in the original text.

use crate::netlist_editor::{ParameterDirective, SimulationParameterSnapshot};

mod writer;
pub use writer::commit_parameter_update;

#[cfg(test)]
mod writer_tests;

// Zero-based slots in the copied 50-value block. This is the caller's nested
// branch order, not the parameter dialog's display order or enum order.
/// Source directives and their zero-based slots, in order of precedence.
pub const PRIORITY: [(ParameterDirective, usize); 13] = [
    (ParameterDirective::Tnom, 0),
    (ParameterDirective::Abstol, 1),
    (ParameterDirective::Vntol, 3),
    (ParameterDirective::Reltol, 4),
    (ParameterDirective::Pivrel, 6),
    (ParameterDirective::Pivtol, 7),
    (ParameterDirective::Itl1, 10),
    (ParameterDirective::Itl2, 11),
    (ParameterDirective::Itl4, 15),
    (ParameterDirective::Chgtol, 21),
    (ParameterDirective::Tran, 22),
    (ParameterDirective::Gmin, 5),
    (ParameterDirective::Trtol, 19),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterChange {
    pub directive: ParameterDirective,
    /// For `.TRAN`, this is the changed maximum step. The other timing
    /// fields come from the existing card in the edited source.
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterUpdate {
    pub snapshot: SimulationParameterSnapshot,
    pub first_changed: Option<ParameterChange>,
}

/// Prepare the accepted block and its first source change. Cancel returns None.
///
/// Input values are the dialog's numeric results. This function only selects
/// the recovered directive; it does not validate or format a numeric value.
#[must_use]
pub fn prepare_parameter_update(
    previous: &SimulationParameterSnapshot,
    defaults: &SimulationParameterSnapshot,
    accepted: Option<SimulationParameterSnapshot>,
) -> Option<ParameterUpdate> {
    let snapshot = accepted?;
    let first_changed = first_change(previous, defaults, &snapshot);
    Some(ParameterUpdate {
        snapshot,
        first_changed,
    })
}

#[allow(
    clippy::float_cmp,
    reason = "The recovered caller uses exact double equality."
)]
fn first_change(
    previous: &SimulationParameterSnapshot,
    defaults: &SimulationParameterSnapshot,
    accepted: &SimulationParameterSnapshot,
) -> Option<ParameterChange> {
    PRIORITY.into_iter().find_map(|(directive, index)| {
        let baseline = if directive == ParameterDirective::Tnom {
            defaults.values[index]
        } else {
            previous.values[index]
        };
        let value = accepted.values[index];
        (value != baseline).then_some(ParameterChange { directive, value })
    })
}

#[cfg(test)]
mod tests;
