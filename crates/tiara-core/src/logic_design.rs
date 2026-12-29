//! Boolean analysis shared by the logic design views and schematic generator.

use serde::Serialize;
use tiara_circuit::{logic_schematic, schematic_document::Document};
use tiara_simulation::digital_solver::timing;

mod cover;
mod expression;

#[cfg(test)]
mod tests;

/// Rows are in ascending binary order with A as the most significant input.
///
/// Both cube lists sort by descending mask of fixed inputs,
/// then ascending input value. A dash means either value of that input.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    pub variables: u8,
    pub minterms: Vec<u8>,
    pub maxterms: Vec<u8>,
    pub primes: Vec<String>,
    pub cover: Vec<String>,
    pub simplified: String,
    /// True if the fewest products, then the fewest literals, were proven.
    /// Even if false, the cover is equivalent for every input combination.
    pub exact: bool,
}

/// Evaluate a function of 2–8 inputs (A through H, case insensitive).
///
/// Precedence decreases from prefix slash or postfix quote for complement,
/// multiplication or juxtaposition for AND, caret for XOR and plus for OR.
/// Parentheses group subexpressions. Constants are 0 and 1.
///
/// # Errors
/// Returns a diagnostic for an invalid input count or expression, including
/// expressions over 8192 bytes or with more than 32 nested parentheses.
pub fn analyze(variables: u8, expression: &str) -> Result<Analysis, String> {
    if !(2..=8).contains(&variables) {
        return Err("Logic Design requires 2 to 8 variables.".into());
    }
    let mask = u8::MAX >> (8 - variables);
    let output = expression::evaluate(variables, expression)?;
    let (minterms, maxterms): (Vec<_>, _) = (0..=mask).partition(|&row| output.contains(row));
    let (primes, cover, exact) = cover::minimize(&minterms, mask);
    let simplified = if cover.is_empty() {
        "0".to_owned()
    } else {
        cover
            .iter()
            .map(|cube| product(cube))
            .collect::<Vec<_>>()
            .join(" + ")
    };
    Ok(Analysis {
        variables,
        minterms,
        maxterms,
        primes,
        cover,
        simplified,
        exact,
    })
}

/// Build an editable circuit and check the actual pin connections against
/// the unreduced truth table using the digital timing solver.
///
/// # Errors
/// Rejects invalid expressions, unsupported widths and timing mismatches.
pub fn verified_draft(variables: u8, expression: &str) -> Result<Document, String> {
    if !(2..=5).contains(&variables) {
        return Err("Logic Design schematics require two to five variables.".into());
    }
    let analysis = analyze(variables, expression)?;
    let document = logic_schematic::synthesize(variables, &analysis.cover)?;
    let rows = 1_u8 << variables;
    let timing = timing::analyze(&document, &|_| None, f64::from(rows) * 1e-6, true)?;
    let output = timing
        .lanes
        .iter()
        .find(|lane| lane.name == "Fout")
        .and_then(|lane| timing.nets.get(&lane.net))
        .ok_or("The generated schematic has no Fout waveform.")?;
    for row in 0..rows {
        let middle = u64::from(row) * 1_000_000 + 500_000;
        let level = output
            .iter()
            .rev()
            .find(|edge| edge.at_ps <= middle)
            .map(|edge| edge.level);
        if level != Some(analysis.minterms.contains(&row).into()) {
            return Err(format!(
                "The generated schematic failed at truth table row {row}."
            ));
        }
    }
    Ok(document)
}

fn product(cube: &str) -> String {
    let mut term = String::new();
    for (variable, bit) in ('A'..='H').zip(cube.bytes()) {
        if bit != b'-' {
            term.push(variable);
            if bit == b'0' {
                term.push('\'');
            }
        }
    }
    if term.is_empty() {
        term.push('1');
    }
    term
}

// One bit per truth table row. Evaluate expressions on all rows at once
// and reuse the same representation for uncovered minterms.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
struct Rows([u64; 4]);

impl Rows {
    fn matching(predicate: impl Fn(u8) -> bool) -> Self {
        let mut rows = Self::default();
        for row in 0..=u8::MAX {
            if predicate(row) {
                rows.0[usize::from(row / 64)] |= 1_u64 << (row % 64);
            }
        }
        rows
    }

    const fn contains(self, row: u8) -> bool {
        self.0[(row / 64) as usize] & (1_u64 << (row % 64)) != 0
    }

    fn combine(self, other: Self, operation: impl Fn(u64, u64) -> u64) -> Self {
        Self(std::array::from_fn(|i| operation(self.0[i], other.0[i])))
    }

    fn without(self, other: Self) -> Self {
        self.combine(other, |a, b| a & !b)
    }
}
