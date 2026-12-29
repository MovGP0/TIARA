//! External PWL cards for native generators. Reuse the solver's breakpoint
//! iterator so collapsed ramps, cycle seams and signed levels agree exactly.

use super::{Analysis, Error, Netlist, Simulator, Table, TransientInitialState, transient_start};
use crate::independent_source::{self, Waveform};
use crate::spice_netlist::{
    NATIVE_INITIAL_VOLTAGE, NATIVE_NODESET, NATIVE_PULSE_CLAUSE, NATIVE_PWL_CLAUSE,
    NATIVE_TRAPEZOID_CLAUSE, NATIVE_UNIT_STEP_CLAUSE,
};
use crate::transient_timing::{EdgeSamples, MAX_TRANSIENT_STEPS};
use std::fmt::Write as _;

pub(super) fn native_shape(line: &str) -> Option<&'static str> {
    let name = line.split_whitespace().next()?;
    if !matches!(name.as_bytes()[0].to_ascii_uppercase(), b'V' | b'I') {
        return None;
    }
    let (fields, _) = independent_source::source_fields(line);
    fields.into_iter().skip(3).find_map(|field| {
        match line[field].split('(').next()?.to_ascii_uppercase().as_str() {
            NATIVE_UNIT_STEP_CLAUSE => Some("unit step"),
            crate::spice_netlist::NATIVE_SIGNAL_CLAUSE => Some("Signal(t) program"),
            NATIVE_PULSE_CLAUSE => Some("pulse"),
            NATIVE_TRAPEZOID_CLAUSE => Some("general waveform"),
            NATIVE_PWL_CLAUSE => Some("piecewise-linear waveform with native timing"),
            _ => None,
        }
    })
}

pub(super) fn translate(
    netlist: &Netlist,
    line: &str,
    name: &str,
    shape: &str,
) -> Result<String, Error> {
    let unsupported = || {
        Error::Refused(format!(
            "{name}: its {shape} has no verified external simulator mapping."
        ))
    };
    let Some(Analysis::Transient { stop, .. } | Analysis::TransientConfigured { stop, .. }) =
        &netlist.asking
    else {
        return Err(unsupported());
    };
    let end = crate::expression::evaluate(stop)
        .ok()
        .filter(|value| value.is_finite() && *value > 0.0)
        .ok_or_else(unsupported)?;
    let (fields, code_end) = independent_source::source_fields(line);
    let [_, from, to, ..] = fields.as_slice() else {
        return Err(unsupported());
    };
    if line.to_ascii_uppercase().contains(NATIVE_PWL_CLAUSE)
        || netlist
            .programs
            .as_ref()
            .is_some_and(|p| p.sources.contains_key(name))
    {
        return Err(unsupported());
    }
    let source = independent_source::read(line)
        .map_err(|why| Error::Refused(format!("{name}: invalid {shape} ({why})")))?;
    let Some(waveform @ (Waveform::TwoLevels { .. } | Waveform::Periodic(_) | Waveform::Pwl(_))) =
        source.waveform
    else {
        return Err(unsupported());
    };
    let mut card = format!(
        "{name} {} {} DC {:e} AC {:e} {:e} PWL(0 {:e}",
        &line[from.clone()],
        &line[to.clone()],
        source.dc,
        source.magnitude,
        source.phase,
        source.dc,
    );
    // The t=0 operating point uses DC. Duplicating the timestamp gives the
    // right limit without inserting an artificial, timestep-dependent ramp.
    let mut time = 0.0;
    let mut before = source.dc;
    for _ in 0..=MAX_TRANSIENT_STEPS {
        let after = waveform.at(time);
        if (after - before).abs() > 0.0 {
            let _ = write!(card, " {time:e} {after:e}");
        }
        if time >= end {
            card.push(')');
            card.push_str(&line[code_end..]);
            return Ok(card);
        }
        let next = waveform.next_breakpoint(time).unwrap_or(end).min(end);
        if !next.is_finite() || next <= time {
            return Err(unsupported());
        }
        time = next;
        before = waveform.approaching(time);
        let _ = write!(card, " {time:e} {before:e}");
    }
    Err(Error::Refused(format!(
        "{name}: its {shape} exceeds the external breakpoint limit."
    )))
}

/// `RSpice` integrates up to each source discontinuity on the incoming side
/// and publishes that value. TIARA reports the outgoing side, except at
/// time zero where the initial conditions themselves are displayed.
pub(super) fn publish_edges(
    simulator: &Simulator,
    deck: &Netlist,
    table: &mut Table,
) -> Result<EdgeSamples, Error> {
    let mut edges = EdgeSamples::default();
    for (index, line) in deck.lines.iter().enumerate() {
        let Some(name) = line.split_whitespace().next() else {
            continue;
        };
        if native_shape(line).is_none() {
            continue;
        }
        let source = independent_source::read(line)
            .map_err(|why| Error::Refused(format!("{name}: {why}")))?;
        let Some(waveform) = source.waveform else {
            continue;
        };
        let mut response = None;
        let start = table
            .rows
            .first()
            .and_then(|row| row.first())
            .copied()
            .unwrap_or_default();
        let stop = table
            .rows
            .last()
            .and_then(|row| row.first())
            .copied()
            .unwrap_or_default();
        let mut time = 0.0;
        loop {
            let before = if time == 0.0 {
                source.dc
            } else {
                waveform.approaching(time)
            };
            let change = waveform.at(time) - before;
            if change != 0.0 && time >= start {
                let i = table.rows.partition_point(|row| row[0] < time);
                let row = table
                    .rows
                    .get_mut(i)
                    .filter(|row| row[0].to_bits() == time.to_bits())
                    .ok_or_else(|| {
                        Error::Unreadable(format!(
                            "{name}: missing external sample at the edge at {time:e} s."
                        ))
                    })?;
                if !incoming_matches(line, &table.columns, row, before) {
                    return Err(Error::Refused(format!(
                        "{name}: the external simulator did not preserve the incoming level at {time:e} s."
                    )));
                }
                if response.is_none() {
                    response = Some(
                        unit_response(simulator, deck, index, &table.columns).map_err(|why| {
                            Error::Refused(format!(
                                "{name}: cannot recover its outgoing edge ({why})"
                            ))
                        })?,
                    );
                }
                let outgoing = if time == 0.0 {
                    edges.outgoing_zero.get_or_insert_with(|| row.clone())
                } else {
                    edges
                        .incoming
                        .entry(time.to_bits())
                        .or_insert_with(|| row.clone());
                    row
                };
                for (value, gain) in outgoing.iter_mut().zip(response.iter().flatten()).skip(1) {
                    *value = gain.mul_add(change, *value);
                    if !value.is_finite() {
                        return Err(Error::Unreadable(format!(
                            "{name}: nonfinite outgoing edge."
                        )));
                    }
                }
            }
            let Some(next) = waveform.next_jump(time).filter(|&next| next <= stop) else {
                break;
            };
            if next <= time {
                return Err(Error::Refused(format!(
                    "{name}: indistinguishable external source edges."
                )));
            }
            time = next;
        }
    }
    Ok(edges)
}

// Other CLI versions or dialects may have published the opposite side.
// Never apply the step twice or claim an unobservable transition.
fn incoming_matches(line: &str, columns: &[String], row: &[f64], expected: f64) -> bool {
    let mut fields = line.split_whitespace();
    let Some(name) = fields.next() else {
        return false;
    };
    let sample = |signal: &str| {
        columns
            .iter()
            .position(|column| column.eq_ignore_ascii_case(signal))
            .and_then(|index| row.get(index))
            .copied()
    };
    let voltage = |node: &str| {
        if node == "0" || node.eq_ignore_ascii_case("GND") {
            Some(0.0)
        } else {
            sample(&format!("V({node})"))
        }
    };
    let actual = if name.starts_with(['i', 'I']) {
        sample(&format!("I({name})"))
    } else {
        fields
            .next()
            .and_then(voltage)
            .zip(fields.next().and_then(voltage))
            .map(|(from, to)| from - to)
    };
    actual.is_some_and(|value| (expected - value).abs() <= 1e-10 * expected.abs().max(1.0))
}

// Superposition in a linear RLC circuit: the difference across an edge
// has zero capacitor voltages and zero inductor currents. Compute that
// gain once per switching source using the same external engine.
fn unit_response(
    simulator: &Simulator,
    deck: &Netlist,
    driven: usize,
    columns: &[String],
) -> Result<Vec<f64>, Error> {
    let mut unit = deck.clone();
    for (index, line) in unit.lines.iter_mut().enumerate() {
        let mut words = line.split_whitespace();
        let Some(name) = words.next() else { continue };
        if name.eq_ignore_ascii_case(NATIVE_INITIAL_VOLTAGE)
            || name.eq_ignore_ascii_case(NATIVE_NODESET)
        {
            line.clear();
            continue;
        }
        if name.eq_ignore_ascii_case(".OPTIONS") || name.eq_ignore_ascii_case(".OPTION") {
            continue;
        }
        match name.as_bytes()[0].to_ascii_uppercase() {
            b'*' | b';' | b'C' | b'L' => {}
            b'R' if words.clone().count() == 3
                && words
                    .nth(2)
                    .is_some_and(|s| crate::expression::evaluate(s).is_ok()) => {}
            b'V' | b'I' => {
                let (Some(from), Some(to)) = (words.next(), words.next()) else {
                    return Err(Error::Refused(format!("{name}: missing terminal.")));
                };
                *line = format!("{name} {from} {to} {}", u8::from(index == driven));
            }
            _ => {
                return Err(Error::Refused(format!(
                    "{name} is outside the verified linear RLC mapping."
                )));
            }
        }
    }
    let (_, initial) = transient_start::prepare(&unit, TransientInitialState::Zero)?;
    let initial = initial.ok_or_else(|| Error::Refused("Missing edge constraints.".into()))?;
    let fixed = simulator.run_deck(&initial.deck)?;
    let mut gain = Table {
        columns: columns.to_vec(),
        rows: vec![vec![0.0; columns.len()]],
    };
    initial.replace_first_sample(&mut gain, &fixed)?;
    Ok(gain.rows.remove(0))
}
