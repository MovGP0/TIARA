//! Complex expressions over a single AC sweep. The captured frequency grid
//! and all input samples are immutable, including on an evaluation error.

use super::Definition;
use crate::run_results::MAX_TABLE_CELLS;
pub use num_complex::Complex64;
use std::collections::BTreeSet;

mod operations;
mod parser;
#[cfg(test)]
mod tests;

/// A phasor or a real projection at each frequency, in sweep order.
#[derive(Clone, Debug)]
pub struct Signal {
    pub name: String,
    /// An empty unit denotes a dimensionless ratio.
    pub unit: String,
    pub values: Vec<Complex64>,
    /// A complex expression can happen to be real at every sampled point.
    pub complex: bool,
}

#[derive(Clone, Debug)]
pub struct Output {
    pub signal: Signal,
    /// Sorted, distinct indices into the supplied signals. The frequency
    /// axis is intrinsic to the sweep and is never a signal index.
    pub inputs: Vec<usize>,
}

enum Op {
    Constant(Complex64),
    Frequency,
    Read(usize),
    Scalar(fn(f64) -> f64),
    Unary(fn(Complex64) -> Complex64),
    Binary(fn(Complex64, Complex64) -> Complex64),
}

fn validate(definition: &Definition, hz: &[f64], signals: &[Signal]) -> Result<(), String> {
    if definition.x_expression.is_some() {
        return Err(
            "AC expressions use the measured frequency axis. XY plots are unsupported.".into(),
        );
    }
    let mut name = definition.name.chars();
    if definition.name.len() > 4096
        || !name.next().is_some_and(|c| c.is_alphabetic() || c == '_')
        || !name.all(|c| c.is_alphanumeric() || c == '_')
    {
        return Err("Invalid AC function name.".into());
    }
    if hz.is_empty()
        || signals.is_empty()
        || hz.len().saturating_mul(signals.len()) > MAX_TABLE_CELLS
        || hz.iter().any(|f| !f.is_finite() || *f <= 0.0)
        || hz.windows(2).any(|pair| pair[0] >= pair[1])
    {
        return Err("Expected AC signals on an increasing positive frequency grid in Hz within the sample limit.".into());
    }
    let mut names = BTreeSet::from([
        "frequency".to_owned(),
        "f".to_owned(),
        "pi".to_owned(),
        "j".to_owned(),
    ]);
    let mut bytes = 0usize;
    for signal in signals {
        bytes = bytes.saturating_add(signal.name.len());
        if signal.name.trim().is_empty()
            || signal.name.len() > 4096
            || bytes > 1_048_576
            || !names.insert(signal.name.to_ascii_lowercase())
        {
            return Err("Invalid or ambiguous AC input curve names.".into());
        }
        if signal.values.len() != hz.len()
            || signal
                .values
                .iter()
                .any(|v| !v.is_finite() || (!signal.complex && v.im != 0.0))
        {
            return Err(format!("Invalid AC samples for {}.", signal.name));
        }
    }
    if !names.insert(definition.name.to_ascii_lowercase()) {
        return Err("Reserved name or a curve with that name already exists.".into());
    }
    Ok(())
}

fn sample(
    code: &[Op],
    signals: &[Signal],
    frequency: f64,
    index: usize,
    stack: &mut Vec<Complex64>,
) -> Option<Complex64> {
    stack.clear();
    for op in code {
        let value = match *op {
            Op::Constant(n) => n,
            Op::Read(signal) => signals[signal].values[index],
            Op::Frequency => frequency.into(),
            Op::Scalar(function) => function(stack.pop()?.re).into(),
            Op::Unary(function) => function(stack.pop()?),
            Op::Binary(function) => {
                let b = stack.pop()?;
                function(stack.pop()?, b)
            }
        };
        if !value.is_finite() {
            return None;
        }
        stack.push(value);
    }
    stack.pop()
}

/// Evaluate a bounded AC expression at each original frequency, in order.
///
/// # Errors
/// Rejects invalid grids, ambiguous names, unsupported syntax, incompatible
/// units and undefined intermediate or final results. No partial curve is returned.
pub fn evaluate(definition: &Definition, hz: &[f64], signals: &[Signal]) -> Result<Output, String> {
    validate(definition, hz, signals)?;
    let (code, kind) = parser::compile(&definition.expression, signals)?;
    if hz.len().saturating_mul(code.len()) > 32_000_000 {
        return Err("AC expression exceeds the operation limit for this sweep.".into());
    }
    let mut stack = Vec::new();
    let mut values = Vec::with_capacity(hz.len());
    for (index, &frequency) in hz.iter().enumerate() {
        let value = sample(&code, signals, frequency, index, &mut stack)
            .filter(|value| kind.complex || value.im == 0.0)
            .ok_or_else(|| format!("{} is undefined at {frequency} Hz.", definition.name))?;
        values.push(value);
    }
    let inputs = code
        .iter()
        .filter_map(|op| match op {
            Op::Read(index) => Some(*index),
            _ => None,
        })
        .collect::<BTreeSet<_>>();
    Ok(Output {
        signal: Signal {
            name: definition.name.clone(),
            unit: kind.unit.into(),
            values,
            complex: kind.complex,
        },
        inputs: inputs.into_iter().collect(),
    })
}
