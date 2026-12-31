//! Branch readings in card polarity, before rotating phasors for presentation.

use super::{Netlist, NodalCurrents, NodalPoint, ac_solver};
use crate::{expression, independent_source};
use std::{collections::BTreeSet, f64::consts::TAU};

/// Signed DC or complex RMS amperes keyed by uppercase card name.
///
/// Pass the solved deck and unrotated nodal samples. A supplied branch measurement
/// takes precedence over a calculation from the device and its terminals.
/// Duplicate cards and readings with unknown device laws are omitted.
#[must_use]
pub fn result_currents(
    netlist: &Netlist,
    point: &NodalPoint<'_>,
    frequency_hz: Option<f64>,
) -> NodalCurrents {
    collect(netlist, point, frequency_hz, false)
}

/// As [`result_currents`] for an external solver. Only an explicit AC
/// drive is portable across simulators when the branch sample is missing.
#[must_use]
pub fn result_currents_external(
    netlist: &Netlist,
    point: &NodalPoint<'_>,
    frequency_hz: Option<f64>,
) -> NodalCurrents {
    collect(netlist, point, frequency_hz, true)
}

fn collect(
    netlist: &Netlist,
    point: &NodalPoint<'_>,
    frequency_hz: Option<f64>,
    external: bool,
) -> NodalCurrents {
    let mut readings = NodalCurrents::new();
    let matches = match (frequency_hz, point.frequency_hz) {
        (None, None) => true,
        (Some(hz), Some(sample)) => {
            hz > 0.0 && hz.is_finite() && (hz - sample).abs() <= 8.0 * f64::EPSILON * hz
        }
        _ => false,
    };
    if !matches || !netlist.wanting.is_empty() {
        return readings;
    }

    // Coupled inductors do not obey I = V/(jwL) individually.
    let mut coupled = BTreeSet::new();
    for line in &netlist.lines {
        let mut words = line.split_whitespace();
        if words.next().is_some_and(|s| s.starts_with(['K', 'k'])) {
            coupled.extend(
                words
                    .filter(|name| name.starts_with(['L', 'l']))
                    .map(str::to_ascii_uppercase),
            );
        }
    }
    let mut seen = BTreeSet::new();
    for line in &netlist.lines {
        let mut words = line.split_whitespace();
        let Some(name) = words
            .next()
            .filter(|s| s.as_bytes()[0].is_ascii_alphabetic())
        else {
            continue;
        };
        let key = name.to_ascii_uppercase();
        if !seen.insert(key.clone()) {
            readings.remove(&key);
            continue;
        }
        let value = point.currents.get(&key).copied().or_else(|| {
            if coupled.contains(&key) {
                return None;
            }
            match key.as_bytes()[0] {
                b'I' => {
                    let source =
                        independent_source::read_with_programs(line, netlist.programs.as_deref())
                            .ok()?;
                    if point.frequency_hz.is_none() {
                        Some((source.dc, 0.0))
                    } else if external && !source.explicit_ac {
                        None
                    } else {
                        let amps = ac_solver::source_phasor(&source);
                        Some((amps.re, amps.im))
                    }
                }
                kind @ (b'R' | b'L' | b'C') => passive(point, kind, words),
                _ => None,
            }
        });
        if let Some((re, im)) = value.filter(|(re, im)| re.hypot(*im).is_finite()) {
            readings.insert(key, (re, im));
        }
    }
    readings
}

fn passive(
    point: &NodalPoint<'_>,
    kind: u8,
    mut words: std::str::SplitWhitespace<'_>,
) -> Option<(f64, f64)> {
    let (a, b) = (words.next()?, words.next()?);
    let value = expression::evaluate(words.next()?).ok()?;
    // Native decks already fold temperature corrections into the resistance.
    // TEMP alone records physical temperature for noise analysis. Never ignore
    // additional coefficients, multipliers, or unknown model syntax.
    if let Some(option) = words.next() {
        let (key, setting) = option.split_once('=')?;
        let allowed = if kind == b'R' { "TEMP" } else { "IC" };
        if !key.eq_ignore_ascii_case(allowed)
            || words.next().is_some()
            || !expression::evaluate(setting).ok()?.is_finite()
        {
            return None;
        }
    }
    if !value.is_finite() {
        return None;
    }
    let (re, im) = point.voltage(a, b).ok()?;
    match (kind, point.frequency_hz) {
        (b'R', _) if value != 0.0 => Some((re / value, im / value)),
        (b'C', None) => Some((0.0, 0.0)),
        (b'C', Some(hz)) => {
            let admittance = TAU * hz * value;
            Some((-im * admittance, re * admittance))
        }
        (b'L', Some(hz)) => {
            let impedance = TAU * hz * value;
            if !impedance.is_finite() || impedance == 0.0 {
                return None;
            }
            Some((im / impedance, -re / impedance))
        }
        // A DC winding needs an actual current sample.
        _ => None,
    }
}
