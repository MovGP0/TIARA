//! Working a circuit out with the component names left standing.
//!
//! [`crate::symbolic`] carries `s` as a symbol and numbers for everything
//! else. This carries the components too, so an RC low pass comes back as
//! `1 / (1 + s R1 C1)` rather than `1 / (1 + 0.001 s)` - which is what
//! `Analysis > Symbolic Analysis > AC transfer` means, and what tells
//! someone which component to change.
//!
//! **Why it is kept apart.** An expression here is a sum of terms, each a
//! number times a product of powers of the symbols. Multiplying two of them
//! multiplies their lengths, and eliminating a matrix multiplies over and
//! over, so the answer for a circuit of any size grows explosively. That is
//! a property of the question rather than of this code - it is why every
//! tool that offers fully symbolic analysis offers semi-symbolic beside it -
//! so this is here for the small circuits where the answer is worth
//! reading, and [`Self::TERMS`] stops it rather than letting it run away.
//!
//! What it does not do: anything that has no expression of its own. A diode
//! and a transistor are refused by name, exactly as the other solvers
//! refuse them.

use std::collections::BTreeMap;

use crate::dc_solver::{Error, Part, ends_of, nodes_of, read_netlist};
use crate::spice_netlist::{GROUND, Netlist};

pub mod response;

/// What the symbol for frequency is called.
pub const FREQUENCY: &str = "s";

/// One term: a number times a product of powers of symbols.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Term {
    /// What the term is multiplied by.
    pub factor: f64,
    /// Which symbols it carries, and to what power.
    pub powers: BTreeMap<String, u32>,
}

impl Term {
    /// A plain number.
    #[must_use]
    pub const fn of(factor: f64) -> Self {
        Self {
            factor,
            powers: BTreeMap::new(),
        }
    }

    /// One symbol, to the first power.
    #[must_use]
    pub fn symbol(name: &str) -> Self {
        let mut powers = BTreeMap::new();
        powers.insert(name.to_owned(), 1);
        Self {
            factor: 1.0,
            powers,
        }
    }

    fn times(&self, other: &Self) -> Self {
        let mut powers = self.powers.clone();
        for (name, power) in &other.powers {
            *powers.entry(name.clone()).or_insert(0) += power;
        }
        Self {
            factor: self.factor * other.factor,
            powers,
        }
    }

    /// What it comes to when every symbol is given a value.
    #[must_use]
    pub fn at(&self, values: &BTreeMap<String, f64>) -> f64 {
        self.powers.iter().fold(self.factor, |sum, (name, power)| {
            sum * values
                .get(name)
                .copied()
                .unwrap_or_default()
                .powi(i32::try_from(*power).unwrap_or(i32::MAX))
        })
    }

    /// The term written out, as someone would read it.
    #[must_use]
    pub fn written(&self) -> String {
        use std::fmt::Write as _;

        let mut said = String::new();
        if (self.factor - 1.0).abs() > 1e-12 || self.powers.is_empty() {
            let _ = write!(said, "{}", self.factor);
        }
        for (name, power) in &self.powers {
            if !said.is_empty() {
                said.push('·');
            }
            said.push_str(name);
            if *power > 1 {
                let _ = write!(said, "^{power}");
            }
        }
        said
    }
}

/// A sum of terms.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Expression(pub Vec<Term>);

impl Expression {
    /// How many terms an expression may grow to before the question is
    /// called too big to answer this way.
    ///
    /// Not an arbitrary limit: a fully symbolic answer doubles in length
    /// with every part, so a circuit that passes this would give an answer
    /// nobody could read even if it could be worked out.
    pub const TERMS: usize = 4096;

    /// Nothing at all.
    #[must_use]
    pub const fn zero() -> Self {
        Self(Vec::new())
    }

    /// A plain number.
    #[must_use]
    pub fn of(value: f64) -> Self {
        if value == 0.0 {
            return Self::zero();
        }
        Self(vec![Term::of(value)])
    }

    /// One symbol.
    #[must_use]
    pub fn symbol(name: &str) -> Self {
        Self(vec![Term::symbol(name)])
    }

    /// Whether it is nothing at all.
    #[must_use]
    pub const fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    /// The terms gathered, so that the same powers are added together and
    /// anything that cancels is dropped.
    fn gathered(terms: Vec<Term>) -> Self {
        let mut by_powers: BTreeMap<Vec<(String, u32)>, f64> = BTreeMap::new();
        for term in terms {
            let key: Vec<(String, u32)> =
                term.powers.iter().map(|(a, b)| (a.clone(), *b)).collect();
            *by_powers.entry(key).or_insert(0.0) += term.factor;
        }
        Self(
            by_powers
                .into_iter()
                .filter(|(_, factor)| factor.abs() > 1e-15)
                .map(|(key, factor)| Term {
                    factor,
                    powers: key.into_iter().collect(),
                })
                .collect(),
        )
    }

    fn plus(&self, other: &Self) -> Self {
        Self::gathered(self.0.iter().chain(other.0.iter()).cloned().collect())
    }

    fn minus(&self, other: &Self) -> Self {
        let turned: Vec<Term> = other
            .0
            .iter()
            .map(|term| Term {
                factor: -term.factor,
                powers: term.powers.clone(),
            })
            .collect();
        Self::gathered(self.0.iter().cloned().chain(turned).collect())
    }

    fn times(&self, other: &Self) -> Result<Self, Error> {
        if self.is_zero() || other.is_zero() {
            return Ok(Self::zero());
        }
        if self.0.len().saturating_mul(other.0.len()) > Self::TERMS {
            return Err(Error::Beyond(
                "a circuit this size, fully symbolic".to_owned(),
            ));
        }
        let mut terms = Vec::with_capacity(self.0.len() * other.0.len());
        for one in &self.0 {
            for two in &other.0 {
                terms.push(one.times(two));
            }
        }
        Ok(Self::gathered(terms))
    }

    /// What it comes to when every symbol is given a value.
    #[must_use]
    pub fn at(&self, values: &BTreeMap<String, f64>) -> f64 {
        self.0.iter().map(|term| term.at(values)).sum()
    }

    /// Which symbols it carries.
    #[must_use]
    pub fn symbols(&self) -> Vec<String> {
        let mut found: Vec<String> = self
            .0
            .iter()
            .flat_map(|term| term.powers.keys().cloned())
            .collect();
        found.sort();
        found.dedup();
        found
    }

    /// The expression written out, as someone would read it.
    #[must_use]
    pub fn written(&self) -> String {
        if self.0.is_empty() {
            return "0".to_owned();
        }
        self.0
            .iter()
            .map(Term::written)
            .collect::<Vec<_>>()
            .join(" + ")
    }
}

/// One expression over another.
#[derive(Debug, Clone, PartialEq)]
pub struct Ratio {
    pub above: Expression,
    pub below: Expression,
}

impl Ratio {
    /// Nothing at all.
    #[must_use]
    pub fn zero() -> Self {
        Self {
            above: Expression::zero(),
            below: Expression::of(1.0),
        }
    }

    /// A plain number.
    #[must_use]
    pub fn of(value: f64) -> Self {
        Self {
            above: Expression::of(value),
            below: Expression::of(1.0),
        }
    }

    /// One over a symbol, which is what a resistor's admittance is.
    #[must_use]
    pub fn over_symbol(name: &str) -> Self {
        Self {
            above: Expression::of(1.0),
            below: Expression::symbol(name),
        }
    }

    /// Whether it is nothing at all.
    #[must_use]
    pub const fn is_zero(&self) -> bool {
        self.above.is_zero()
    }

    fn plus(&self, other: &Self) -> Result<Self, Error> {
        Ok(Self {
            above: self
                .above
                .times(&other.below)?
                .plus(&other.above.times(&self.below)?),
            below: self.below.times(&other.below)?,
        })
    }

    fn minus(&self, other: &Self) -> Result<Self, Error> {
        Ok(Self {
            above: self
                .above
                .times(&other.below)?
                .minus(&other.above.times(&self.below)?),
            below: self.below.times(&other.below)?,
        })
    }

    fn times(&self, other: &Self) -> Result<Self, Error> {
        Ok(Self {
            above: self.above.times(&other.above)?,
            below: self.below.times(&other.below)?,
        })
    }

    fn over(&self, other: &Self) -> Result<Self, Error> {
        Ok(Self {
            above: self.above.times(&other.below)?,
            below: self.below.times(&other.above)?,
        })
    }

    /// What it comes to when every symbol is given a value.
    #[must_use]
    pub fn at(&self, values: &BTreeMap<String, f64>) -> f64 {
        let below = self.below.at(values);
        if below == 0.0 {
            return f64::NAN;
        }
        self.above.at(values) / below
    }

    /// The whole thing written out.
    #[must_use]
    pub fn written(&self) -> String {
        format!("({}) / ({})", self.above.written(), self.below.written())
    }
}

/// The transfer function to a node, with the component names standing.
///
/// # Errors
///
/// [`Error::Beyond`] for a part with no expression of its own, or for a
/// circuit whose answer would grow past [`Expression::TERMS`], and
/// [`Error::NoGround`] or [`Error::DoesNotSettle`] as the other solvers
/// give them.
pub fn transfer(netlist: &Netlist, node: &str) -> Result<Ratio, Error> {
    let parts = read_netlist(netlist)?;
    if !parts.iter().flat_map(ends_of).any(|name| name == GROUND) {
        return Err(Error::NoGround);
    }

    let nodes = nodes_of(&parts);
    let sources = parts
        .iter()
        .filter(|part| matches!(part, Part::Voltage { .. }))
        .count();
    let size = nodes.len() + sources;
    if size == 0 {
        return Err(Error::DoesNotSettle);
    }

    crate::dc_solver::check_dense_size(size)?;
    let mut matrix = vec![vec![Ratio::zero(); size + 1]; size];
    stamp_passive_parts(netlist, &parts, &nodes, &mut matrix)?;
    stamp_voltage_sources(&parts, &nodes, size, &mut matrix)?;

    let answer = eliminate(matrix, size)?;
    let at = nodes
        .get(node)
        .copied()
        .ok_or_else(|| Error::Beyond(node.to_owned()))?;
    Ok(answer[at].clone())
}

fn stamp_passive_parts(
    netlist: &Netlist,
    parts: &[Part],
    nodes: &BTreeMap<String, usize>,
    matrix: &mut [Vec<Ratio>],
) -> Result<(), Error> {
    for (at, part) in parts.iter().enumerate() {
        let name = netlist
            .lines
            .get(at)
            .and_then(|line| line.split_whitespace().next())
            .unwrap_or("?")
            .to_owned();
        if let Some(admittance) = admittance_of(part, &name)? {
            stamp_admittance(matrix, nodes, part, &admittance)?;
        }
    }
    Ok(())
}

fn admittance_of(part: &Part, name: &str) -> Result<Option<Ratio>, Error> {
    match part {
        // One over the resistance, with the resistor's own name.
        Part::Resistor { .. } => Ok(Some(Ratio::over_symbol(name))),
        // s times the capacitance.
        Part::Capacitor { .. } => Ok(Some(Ratio {
            above: Expression::symbol(FREQUENCY).times(&Expression::symbol(name))?,
            below: Expression::of(1.0),
        })),
        // One over s times the inductance.
        Part::Inductor { .. } => Ok(Some(Ratio {
            above: Expression::of(1.0),
            below: Expression::symbol(FREQUENCY).times(&Expression::symbol(name))?,
        })),
        Part::Current { .. } | Part::Voltage { .. } => Ok(None),
        Part::Diode { .. } => Err(Error::Beyond("a diode".to_owned())),
        Part::Transistor { .. } => Err(Error::Beyond("a transistor".to_owned())),
        Part::Vccs { .. } | Part::Vcvs { .. } => {
            Err(Error::Beyond("a controlled source".to_owned()))
        }
    }
}

fn stamp_admittance(
    matrix: &mut [Vec<Ratio>],
    nodes: &BTreeMap<String, usize>,
    part: &Part,
    admittance: &Ratio,
) -> Result<(), Error> {
    let [from, to] = ends_of(part);
    let (a, b) = (nodes.get(from).copied(), nodes.get(to).copied());
    if let Some(a) = a {
        matrix[a][a] = matrix[a][a].plus(admittance)?;
    }
    if let Some(b) = b {
        matrix[b][b] = matrix[b][b].plus(admittance)?;
    }
    if let (Some(a), Some(b)) = (a, b) {
        matrix[a][b] = matrix[a][b].minus(admittance)?;
        matrix[b][a] = matrix[b][a].minus(admittance)?;
    }
    Ok(())
}

fn stamp_voltage_sources(
    parts: &[Part],
    nodes: &BTreeMap<String, usize>,
    size: usize,
    matrix: &mut [Vec<Ratio>],
) -> Result<(), Error> {
    let mut which = 0;
    for part in parts {
        let Part::Voltage { .. } = part else { continue };
        let [from, to] = ends_of(part);
        let row = nodes.len() + which;
        if let Some(a) = nodes.get(from).copied() {
            matrix[row][a] = matrix[row][a].plus(&Ratio::of(1.0))?;
            matrix[a][row] = matrix[a][row].plus(&Ratio::of(1.0))?;
        }
        if let Some(b) = nodes.get(to).copied() {
            matrix[row][b] = matrix[row][b].minus(&Ratio::of(1.0))?;
            matrix[b][row] = matrix[b][row].minus(&Ratio::of(1.0))?;
        }
        // The one source drives with one, so what comes out is the
        // transfer function rather than a voltage.
        matrix[row][size] = Ratio::of(if which == 0 { 1.0 } else { 0.0 });
        which += 1;
    }
    Ok(())
}

/// Elimination over ratios of expressions.
fn eliminate(mut matrix: Vec<Vec<Ratio>>, size: usize) -> Result<Vec<Ratio>, Error> {
    for column in 0..size {
        // A row whose entry here is not nothing will do: there is no
        // "bigger" to prefer when the entries are algebra rather than
        // numbers, and nothing cancels by rounding either.
        let Some(usable) = (column..size).find(|row| !matrix[*row][column].is_zero()) else {
            return Err(Error::DoesNotSettle);
        };
        matrix.swap(column, usable);

        for row in column + 1..size {
            if matrix[row][column].is_zero() {
                continue;
            }
            let factor = matrix[row][column].over(&matrix[column][column])?;
            // The pivot row is read while this one is written, so the
            // two are split apart rather than borrowed at once.
            let (above, below) = matrix.split_at_mut(row);
            let pivot_row = &above[column];
            for (taken, cell) in below[0].iter_mut().enumerate().skip(column) {
                let take = factor.times(&pivot_row[taken])?;
                *cell = cell.minus(&take)?;
            }
        }
    }

    let mut answer = vec![Ratio::zero(); size];
    for row in (0..size).rev() {
        let mut left = matrix[row][size].clone();
        for column in row + 1..size {
            let take = matrix[row][column].times(&answer[column])?;
            left = left.minus(&take)?;
        }
        answer[row] = left.over(&matrix[row][row])?;
    }
    Ok(answer)
}

#[cfg(test)]
#[path = "algebra_tests.rs"]
mod algebra_tests;
