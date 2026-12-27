//! Bias and SPICE projection of one IBIS terminator at the selected corner.
//! The series RC branch, die and pin capacitances are open at DC.
#[cfg(test)]
mod tests;

use super::{current, invalid, solve_die, subcircuit};
use std::io;
use tiara_format_spice::{Deck, Spice};
use tiara_formats::ibis::{IvTable, Terminator};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerminatorBias {
    pub pin_voltage: f64,
    pub die_voltage: f64,
    pub ground_current: f64,
    pub power_current: f64,
    pub rgnd_current: f64,
    pub rpower_current: f64,
}

impl TerminatorBias {
    /// Positive into the pin, including both shunts and both clamps.
    #[must_use]
    pub const fn pin_current(self) -> f64 {
        self.ground_current + self.power_current + self.rgnd_current + self.rpower_current
    }
}

/// # Errors
/// Requires a finite die voltage in the common measured range of any clamps.
pub fn terminator_at_die_voltage(
    term: &Terminator<'_>,
    die_voltage: f64,
) -> io::Result<TerminatorBias> {
    if !die_voltage.is_finite() {
        return Err(invalid("Invalid IBIS die voltage."));
    }
    let mut bias = TerminatorBias {
        pin_voltage: die_voltage,
        die_voltage,
        ground_current: current(term.ground(), die_voltage)?,
        power_current: current(term.power(), die_voltage)?,
        rgnd_current: term
            .rgnd
            .map_or(0.0, |r| (die_voltage - term.ground_reference) / r),
        rpower_current: term
            .rpower
            .zip(term.power_reference)
            .map_or(0.0, |(r, v)| (die_voltage - v) / r),
    };
    bias.pin_voltage = term
        .parasitics()
        .resistance
        .mul_add(bias.pin_current(), die_voltage);
    if !bias.pin_voltage.is_finite() || !bias.pin_current().is_finite() {
        return Err(invalid("Non-finite IBIS terminator bias."));
    }
    Ok(bias)
}

/// Include the package resistance between the applied voltage and the die.
///
/// # Errors
/// Rejects invalid voltages, non-unique bias points and extrapolation.
pub fn terminator_at_pin_voltage(
    term: &Terminator<'_>,
    pin_voltage: f64,
) -> io::Result<TerminatorBias> {
    if !pin_voltage.is_finite() {
        return Err(invalid("Invalid IBIS pin voltage."));
    }
    let resistance = term.parasitics().resistance;
    let die = if resistance == 0.0 {
        pin_voltage
    } else if term.ground().is_empty() && term.power().is_empty() {
        // With no I/V tables the shunts are affine on the entire real line.
        let low = term.rgnd.map_or(0.0, |r| resistance / r);
        let high = term.rpower.map_or(0.0, |r| resistance / r);
        let numerator = high.mul_add(
            term.power_reference.unwrap_or_default(),
            low.mul_add(term.ground_reference, pin_voltage),
        );
        numerator / (1.0 + low + high)
    } else {
        solve_die(term.ground(), term.power(), pin_voltage, |die| {
            Ok(terminator_at_die_voltage(term, die)?.pin_voltage)
        })?
    };
    terminator_at_die_voltage(term, die)
}

/// SIG is the package pin. Connect LO to absolute ground. If present, bias
/// HI and GREF at the selected POWER and GND clamp references respectively.
///
/// # Errors
/// Rejects invalid subcircuit identifiers or invalid deck structure.
pub fn terminator_deck(term: &Terminator<'_>, name: &str) -> io::Result<Deck> {
    subcircuit::validate_name(name)?;
    let hi = if term.uses_power() { " HI" } else { "" };
    let extra = if term.uses_ground_reference() {
        " GREF"
    } else {
        ""
    };
    let low = if term.uses_ground_reference() {
        "GREF"
    } else {
        "LO"
    };
    let mut lines = vec![format!(".SUBCKT {name} SIG LO{hi}{extra}")];
    let die = subcircuit::package(&mut lines, term.parasitics(), term.die_capacitance);
    if let Some(r) = term.rgnd {
        lines.push(format!("Rgnd {die} {low} {r:e}"));
    }
    if let Some(r) = term.rpower {
        lines.push(format!("Rpower {die} HI {r:e}"));
    }
    if let (Some(r), Some(c)) = (term.rac, term.cac) {
        lines.push(format!("Rac {die} NRC {r:e}"));
        lines.push(format!("Cac NRC LO {c:e}"));
    }
    if !term.ground().is_empty() {
        lines.push(format!("Bgnd {die} {low} I=pwl(v({die},{low})"));
        subcircuit::append_table(&mut lines, &term.selected, IvTable::GroundClamp);
    }
    if !term.power().is_empty() {
        lines.push(format!("Bpwr {die} HI I=pwl(v(HI,{die})"));
        subcircuit::append_table(&mut lines, &term.selected, IvTable::PowerClamp);
    }
    let deck = Deck::assemble(
        Spice,
        "* TIARA IBIS terminator",
        lines.iter().map(String::as_str),
        &[],
        false,
        Some(".ENDS"),
    );
    deck.validate()?;
    Ok(deck)
}
