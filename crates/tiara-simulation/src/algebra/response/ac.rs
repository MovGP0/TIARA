//! A driven response keeps the independent sources as complex phasors.
//! A transfer selects the coefficient of just one of these sources.
use super::{
    BTreeMap, Error, Expression, FREQUENCY, Netlist, Ratio, Term, Values, read_netlist, response,
};
use crate::independent_source;

#[derive(Debug)]
pub struct Phasor {
    pub name: String,
    pub magnitude: f64,
    pub degrees: f64,
}

#[derive(Debug)]
pub struct AcResult {
    pub formula: Ratio,
    pub drives: Vec<Phasor>,
}

fn is_source(name: &str) -> bool {
    name.starts_with(['V', 'v', 'I', 'i'])
}

// Collect only equal powers after substitution. An absolute epsilon here
// would discard physical coefficients such as a product of two small Cs.
fn substitute_values(expression: Expression, values: &Values) -> Result<Expression, Error> {
    let mut groups = BTreeMap::new();
    for mut term in expression.0 {
        let mut symbols = BTreeMap::new();
        term.powers.retain(|name, power| {
            let keep = name == FREQUENCY || is_source(name);
            if keep {
                symbols.insert(name.clone(), *power);
            }
            !keep
        });
        let factor = term.at(values);
        if !factor.is_finite() || factor == 0.0 {
            return Err(Error::DoesNotSettle);
        }
        *groups.entry(symbols).or_insert(0.0) += factor;
    }
    let mut terms = Vec::new();
    for (powers, factor) in groups {
        if !factor.is_finite() {
            return Err(Error::DoesNotSettle);
        }
        if factor != 0.0 {
            terms.push(Term { factor, powers });
        }
    }
    Ok(Expression(terms))
}

pub fn ac(
    netlist: &Netlist,
    node: &str,
    source: Option<&str>,
    substitute: bool,
) -> Result<AcResult, Error> {
    let mut drives = Vec::new();
    for line in &netlist.lines {
        let Some(name) = line.split_whitespace().next().filter(|s| is_source(s)) else {
            continue;
        };
        let input = independent_source::read(line)?;
        let (magnitude, degrees) = source.map_or((input.magnitude, input.phase), |key| {
            (f64::from(name.eq_ignore_ascii_case(key)), 0.0)
        });
        drives.push(Phasor {
            name: name.into(),
            magnitude,
            degrees,
        });
    }
    if drives.is_empty() {
        return Err(Error::Beyond(
            "AC response without an independent source".into(),
        ));
    }
    let (mut formula, values) = response(netlist, node, &read_netlist(netlist)?, true)?;
    if let Some(key) = source {
        let selected = drives
            .iter()
            .find(|drive| drive.name.eq_ignore_ascii_case(key))
            .ok_or_else(|| Error::Beyond(format!("unknown input {key}")))?;
        // The determinant is linear in the single replaced right-hand column.
        // Source terms therefore contain exactly one first-power drive.
        formula
            .above
            .0
            .retain_mut(|term| term.powers.remove(&selected.name).is_some());
    }
    if substitute {
        formula.above = substitute_values(formula.above, &values)?;
        formula.below = substitute_values(formula.below, &values)?;
        if formula.below.is_zero() {
            return Err(Error::DoesNotSettle);
        }
    }
    Ok(AcResult { formula, drives })
}
