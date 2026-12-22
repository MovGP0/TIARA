use super::Card;
use crate::spice_netlist::{Netlist, TransientInitialState};

pub(super) fn values(
    cards: &[Card<'_>],
    state: TransientInitialState,
) -> Result<Vec<Option<f64>>, String> {
    if state == TransientInitialState::Zero
        || !cards.iter().any(|card| matches!(card.kind(), b'C' | b'L'))
    {
        return Ok(cards
            .iter()
            .map(|card| matches!(card.kind(), b'C' | b'L').then_some(0.0))
            .collect());
    }
    // Replace each ideal inductor by an ideal zero-volt source. The ordinary
    // DC solver's small wire resistance cannot establish exact inductor ICs.
    let mut source = 0;
    let mut currents = Vec::with_capacity(cards.len());
    let lines = cards
        .iter()
        .map(|card| {
            if matches!(card.kind(), b'V' | b'L') {
                source += 1;
                currents.push((card.kind() == b'L').then(|| format!("I(V{source})")));
                let volts = if card.kind() == b'L' { 0.0 } else { card.value };
                format!("V{source} {} {} {volts:e}", card.from, card.to)
            } else {
                currents.push(None);
                format!("{} {} {} {:e}", card.name, card.from, card.to, card.value)
            }
        })
        .collect();
    let table = crate::dc_solver::operating_point(&Netlist { lines, ..Default::default() })
        .map_err(|error| format!("SIMPLIS initial conditions cannot be calculated: {error}. Select explicit zero initial values for Transient if appropriate."))?;
    let read = |column: &str| {
        table
            .column(column)
            .and_then(|values| values.first().copied())
            .filter(|value| value.is_finite())
            .ok_or_else(|| format!("SIMPLIS initial conditions have no finite {column}."))
    };
    let voltage = |node: &str| {
        if node == "0" {
            Ok(0.0)
        } else {
            read(&format!("V({node})"))
        }
    };
    cards
        .iter()
        .zip(currents)
        .map(|(card, current)| {
            let value = match card.kind() {
                b'C' => Some(voltage(card.from)? - voltage(card.to)?),
                b'L' => {
                    Some(read(current.as_deref().ok_or(
                        "SIMPLIS initial conditions have no inductor current.",
                    )?)?)
                }
                _ => None,
            };
            if value.is_some_and(|value| !value.is_finite()) {
                return Err(format!(
                    "SIMPLIS initial conditions are not finite for {}.",
                    card.name
                ));
            }
            Ok(value)
        })
        .collect()
}
