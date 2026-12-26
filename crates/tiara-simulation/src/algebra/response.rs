//! Driven linear networks. Unlike an AC transfer, each independent
//! source participates with its own sign and magnitude.
use super::{
    BTreeMap, Error, Expression, FREQUENCY, GROUND, Netlist, Part, Ratio, Term, ends_of, nodes_of,
    read_netlist,
};
use crate::dc_solver::read_step_parts;
use std::collections::BTreeSet;

mod ac;
pub(crate) use ac::ac;
pub use ac::{AcResult, Phasor};
mod time;
pub use time::TimeTerm;

// The determinant uses one entry per column subset. A resistor has a
// separate current unknown so all stamps are polynomials, including R=0.
const MAX_ROWS: usize = 12;

type Values = BTreeMap<String, f64>;

#[derive(Debug)]
pub struct DcResult {
    pub formula: Ratio,
    pub volts: f64,
}

/// Evaluate the driven DC node. In semi-symbolic mode the resistance
/// values are substituted, leaving only the independent sources free.
///
/// # Errors
/// Returns the first invalid part, missing reference, excessive expression
/// size, or an indeterminate voltage.
pub fn dc(netlist: &Netlist, node: &str, substitute: bool) -> Result<DcResult, Error> {
    let (mut formula, values) = response(netlist, node, &read_netlist(netlist)?, false)?;
    let volts = formula.at(&values);
    if !volts.is_finite() {
        return Err(Error::DoesNotSettle);
    }
    if substitute {
        let scale = formula.below.at(&values);
        let mut sources = BTreeMap::new();
        for term in formula.above.0 {
            let Some(name) = term
                .powers
                .keys()
                .find(|k| k.starts_with(['V', 'v', 'I', 'i']))
                .cloned()
            else {
                return Err(Error::DoesNotSettle);
            };
            let mut coefficient = term;
            coefficient.powers.remove(&name);
            *sources.entry(name).or_insert(0.0) += coefficient.at(&values) / scale;
        }
        let mut terms = Vec::new();
        for (name, factor) in sources {
            if !factor.is_finite() {
                return Err(Error::DoesNotSettle);
            }
            if factor != 0.0 {
                terms.push(Term {
                    factor,
                    powers: [(name, 1)].into(),
                });
            }
        }
        formula = Ratio {
            above: Expression(terms),
            below: Expression::of(1.0),
        };
    }
    Ok(DcResult { formula, volts })
}

/// Calculate the zero-state response to a simultaneous step of each source
/// to its DC value. Each returned term contributes volts for t >= 0.
///
/// # Errors
/// Refuses unsupported source waveforms, initial conditions, non-linear
/// circuits, improper transforms and orders higher than two.
pub fn step(netlist: &Netlist, node: &str) -> Result<Vec<TimeTerm>, Error> {
    let (result, values) = response(netlist, node, &read_step_parts(netlist)?, true)?;
    time::invert(result, &values)
}

fn response(
    netlist: &Netlist,
    node: &str,
    parts: &[Part],
    dynamic: bool,
) -> Result<(Ratio, Values), Error> {
    if parts.len() != netlist.lines.len() {
        return Err(Error::Beyond("symbolic node presets".into()));
    }
    if !parts.iter().flat_map(ends_of).any(|n| n == GROUND) {
        return Err(Error::NoGround);
    }
    let nodes = nodes_of(parts);
    let at = *nodes
        .get(node)
        .ok_or_else(|| Error::Beyond(node.to_owned()))?;
    let size = nodes.len()
        + parts
            .iter()
            .filter(|part| {
                matches!(
                    part,
                    Part::Voltage { .. } | Part::Resistor { .. } | Part::Inductor { .. }
                )
            })
            .count();
    if size > MAX_ROWS {
        return Err(too_large());
    }
    let mut system = System {
        matrix: vec![vec![Expression::zero(); size + 1]; size],
        branch: nodes.len(),
    };
    let mut values = Values::new();
    let mut names = BTreeSet::new();
    for (part, line) in parts.iter().zip(&netlist.lines) {
        let name = line
            .split_whitespace()
            .next()
            .ok_or_else(|| Error::Unreadable(line.clone()))?;
        if !names.insert(name.to_ascii_uppercase()) {
            return Err(Error::Beyond(format!("duplicate symbolic name {name}")));
        }
        let value = system.stamp(&nodes, part, name, dynamic)?;
        if !value.is_finite() {
            return Err(Error::Unreadable(line.clone()));
        }
        values.insert(name.to_owned(), value);
    }
    let mut below = determinant(&system.matrix)?;
    if below.is_zero() {
        return Err(Error::DoesNotSettle);
    }
    for row in &mut system.matrix {
        row.swap(at, size);
    }
    let mut above = determinant(&system.matrix)?;
    // Branch row order can change both determinants' signs together.
    // Keep the leading denominator coefficient positive for display.
    if below.0[0].factor < 0.0 {
        for term in above.0.iter_mut().chain(&mut below.0) {
            term.factor = -term.factor;
        }
    }
    Ok((Ratio { above, below }, values))
}

struct System {
    matrix: Vec<Vec<Expression>>,
    branch: usize,
}

impl System {
    fn stamp(
        &mut self,
        nodes: &BTreeMap<String, usize>,
        part: &Part,
        name: &str,
        dynamic: bool,
    ) -> Result<f64, Error> {
        let size = self.matrix.len();
        let symbol = Expression::symbol(name);
        let [from, to] = ends_of(part).map(|key| nodes.get(key).copied());
        let ends = [(from, 1.0), (to, -1.0)];
        let value = match part {
            Part::Resistor { ohms, .. } => *ohms,
            Part::Inductor { henries, .. } => *henries,
            Part::Voltage { volts, .. } => *volts,
            Part::Current { amps, .. } => {
                for (id, sign) in ends {
                    if let Some(i) = id {
                        self.matrix[i][size] =
                            self.matrix[i][size].minus(&Expression::of(sign).times(&symbol)?);
                    }
                }
                return Ok(*amps);
            }
            Part::Capacitor { farads, .. } => {
                if dynamic {
                    let admittance = Expression::symbol(FREQUENCY).times(&symbol)?;
                    for (id, other) in [(from, to), (to, from)] {
                        if let Some(i) = id {
                            self.matrix[i][i] = self.matrix[i][i].plus(&admittance);
                            if let Some(j) = other {
                                self.matrix[i][j] = self.matrix[i][j].minus(&admittance);
                            }
                        }
                    }
                }
                return Ok(*farads);
            }
            Part::Diode { .. }
            | Part::Transistor { .. }
            | Part::Vccs { .. }
            | Part::Vcvs { .. } => {
                return Err(Error::Beyond(name.into()));
            }
        };
        let row = self.branch;
        self.branch += 1;
        for (id, sign) in ends {
            if let Some(i) = id {
                self.matrix[row][i] = self.matrix[row][i].plus(&Expression::of(sign));
                self.matrix[i][row] = self.matrix[row][i].clone();
            }
        }
        match part {
            Part::Voltage { .. } => self.matrix[row][size] = symbol,
            Part::Resistor { .. } => self.matrix[row][row] = Expression::of(-1.0).times(&symbol)?,
            Part::Inductor { .. } if dynamic => {
                self.matrix[row][row] = Expression::of(-1.0)
                    .times(&symbol)?
                    .times(&Expression::symbol(FREQUENCY))?;
            }
            _ => {} // a DC inductor is a zero-volt branch
        }
        Ok(value)
    }
}

fn too_large() -> Error {
    Error::Beyond(format!(
        "a symbolic response above {MAX_ROWS} equations or {} terms",
        Expression::TERMS
    ))
}

// Laplace expansion over each row, sharing identical minors. Coefficients
// stay integral until all common terms have cancelled.
fn determinant(matrix: &[Vec<Expression>]) -> Result<Expression, Error> {
    let size = matrix.len();
    let mut minors = vec![Expression::zero(); 1 << size];
    minors[0] = Expression::of(1.0);
    for mask in 1..minors.len() {
        let row = &matrix[mask.count_ones() as usize - 1];
        let mut sum = Expression::zero();
        let mut remaining = mask;
        while remaining != 0 {
            let col = remaining.trailing_zeros() as usize;
            let bit = 1 << col;
            remaining ^= bit;
            let term = row[col].times(&minors[mask ^ bit])?;
            sum = if remaining.count_ones().is_multiple_of(2) {
                sum.plus(&term)
            } else {
                sum.minus(&term)
            };
            if sum.0.len() > Expression::TERMS {
                return Err(too_large());
            }
        }
        minors[mask] = sum;
    }
    minors.pop().ok_or(Error::DoesNotSettle)
}

#[cfg(test)]
mod tests;
