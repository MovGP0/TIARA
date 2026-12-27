//! Push-pull and three-state IBIS output subcircuits.
use super::{
    invalid,
    subcircuit::{append_table, package, validate_name},
};
use std::io;
use tiara_format_spice::{Deck, Spice};
use tiara_formats::ibis::{Driver, IvTable};

mod ramp;
#[cfg(test)]
mod tests;

/// Build a driver with SIG, LO, HI, DATA and optional EN, GC, PC, in that order.
///
/// Drive DATA and EN at 0–1 V relative
/// to LO. A disabled output retains both clamps and the pin and die loading.
/// GC and PC exist only for clamps with separate voltage references.
///
/// # Errors
/// Refuses invalid names and driver data that cannot produce the specified
/// loaded transitions. Pin strings from the original file are never emitted.
pub fn driver_deck(tx: &Driver<'_>, name: &str) -> io::Result<Deck> {
    validate_name(name)?;
    let rise = ramp::time_constant(tx, true)?;
    let fall = ramp::time_constant(tx, false)?;
    let mut signature = format!(".SUBCKT {name} SIG LO HI DATA");
    if tx.enable_active_high.is_some() {
        signature.push_str(" EN");
    }
    let gnd = if tx.separate_ground_clamp().is_some() {
        signature.push_str(" GC");
        "GC"
    } else {
        "LO"
    };
    let pwr = if tx.separate_power_clamp().is_some() {
        signature.push_str(" PC");
        "PC"
    } else {
        "HI"
    };
    let mut lines = vec![signature];
    let die = package(&mut lines, tx.parasitics(), tx.die_capacitance);
    if !tx.ground().is_empty() {
        lines.push(format!("Bgnd {die} {gnd} I=pwl(v({die},{gnd})"));
        append_table(&mut lines, &tx.selected, IvTable::GroundClamp);
    }
    if !tx.power().is_empty() {
        lines.push(format!("Bpwr {die} {pwr} I=pwl(v({pwr},{die})"));
        append_table(&mut lines, &tx.selected, IvTable::PowerClamp);
    }

    // Isolate the data source from the slew network. W follows DATA, so
    // invert both the edge constants and branch weights for inverting pins.
    let (positive, negative) = if tx.inverting {
        (fall, rise)
    } else {
        (rise, fall)
    };
    let charge = 1e-12 / positive;
    let discharge = 1e-12 / negative;
    if [charge, discharge]
        .iter()
        .any(|g| !g.is_finite() || *g <= 0.0)
    {
        return Err(invalid("Unrepresentable IBIS edge rate."));
    }
    lines.push("Ebuf TARGET LO DATA LO 1".into());
    lines.push("Cweight W LO 1e-12".into());
    lines.push(format!(
        "Bramp TARGET W I=pwl(v(TARGET,W),-1,-{discharge:e},0,0,1,{charge:e})"
    ));
    let enabled = match tx.enable_active_high {
        Some(true) => "v(EN,LO)*",
        Some(false) => "(1-v(EN,LO))*",
        None => "",
    };
    let direct = "v(W,LO)";
    let inverse = "(1-v(W,LO))";
    let (high, low) = if tx.inverting {
        (inverse, direct)
    } else {
        (direct, inverse)
    };
    lines.push(format!("Bu {die} HI I={enabled}{high}*pwl(v(HI,{die})"));
    append_table(&mut lines, &tx.selected, IvTable::Pullup);
    lines.push(format!("Bd {die} LO I={enabled}{low}*pwl(v({die},LO)"));
    append_table(&mut lines, &tx.selected, IvTable::Pulldown);
    let deck = Deck::assemble(
        Spice,
        "* TIARA IBIS driver. DATA and EN use 0-1 V relative to LO.",
        lines.iter().map(String::as_str),
        &[],
        false,
        Some(".ENDS"),
    );
    deck.validate()?;
    Ok(deck)
}
