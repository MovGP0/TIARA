//! Resolve magnetic declarations only after all branch names are known.
use super::{BTreeMap, BTreeSet, Diagnostic, Name, Program, Range, Record, Token, number, problem};
use spicesharp::Couplings;
use tiara_format_spice::coupling;

/// Original case, physical ranges and winding order before normalization.
#[derive(Debug)]
pub struct CouplingCard {
    pub reference: Name,
    pub windings: Vec<Name>,
    pub coefficient: Range<usize>,
    pub bytes: Range<usize>,
}

impl Program {
    pub(super) fn requires_binding(&self) -> bool {
        let options = self.analyses.numerical;
        options.pivot_relative.is_some()
            || options.pivot_absolute.is_some()
            || !self.couplings.is_empty()
            || self
                .elements
                .iter()
                .any(|e| e.runtime_model().is_some() || e.line.is_some())
    }
}

// As in the ngspice inductor and mutual stamps, M divides self
// inductance only. Keep the nominal mutual term k sqrt(L1 L2) when
// converting to the solver's effective winding inductances L1/m1, L2/m2.
fn effective(k: f64, a: f64, b: f64, token: &Token<'_>) -> Result<f64, Diagnostic> {
    let product = a * b;
    let value = if product.is_normal() {
        k * product.sqrt()
    } else {
        // Factors are positive and finite but the product may be outside
        // the range of f64. Apply k to the larger square root first.
        k * a.max(b).sqrt() * a.min(b).sqrt()
    };
    if value.abs() > 1. {
        return Err(Diagnostic::at(
            token,
            "Winding multipliers make the effective coupling exceed unity in magnitude.",
        ));
    }
    if value == 0. && k != 0. {
        return Err(Diagnostic::at(
            token,
            "Effective coupling is below the numeric range.",
        ));
    }
    Ok(value)
}

type Pair<'a> = (&'a str, &'a str, &'a str, f64);

// Solver cards already contain the reduced self inductances. If their
// effective coefficients differ, one group card cannot represent them.
// Keep the original label on the first pair and reserve all authored names.
fn normalized(
    lines: &mut Vec<String>,
    reserved: &mut BTreeSet<String>,
    group: &[(&str, f64)],
    pairs: &[Pair<'_>],
) {
    let Some(&(name, _, _, coefficient)) = pairs.first() else {
        return;
    };
    if pairs.iter().all(|p| p.3.to_bits() == coefficient.to_bits()) {
        let labels = group.iter().map(|w| w.0).collect::<Vec<_>>().join(" ");
        lines.push(format!("{name} {labels} {coefficient:e}"));
        return;
    }
    let mut next = 1;
    for (i, &(_, a, b, k)) in pairs.iter().enumerate() {
        let label = if i == 0 {
            name.to_owned()
        } else {
            loop {
                let candidate = format!("{name}_{next}");
                next += 1;
                if reserved.insert(candidate.to_ascii_uppercase()) {
                    break candidate;
                }
            }
        };
        lines.push(format!("{label} {a} {b} {k:e}"));
    }
}

pub(super) fn bind(
    records: &[Record<'_>],
    windings: &[super::passive::Winding],
    lines: &mut Vec<String>,
) -> Result<(Couplings, Vec<CouplingCard>), Diagnostic> {
    let mut cards = records
        .iter()
        .filter(|r| r.head.text.starts_with(['K', 'k']))
        .peekable();
    let Some(first) = cards.peek().copied() else {
        return Ok((Couplings::default(), Vec::new()));
    };
    let names = windings
        .iter()
        .map(|w| (w.name.to_ascii_uppercase(), w))
        .collect::<BTreeMap<_, _>>();
    let coils = windings.iter().map(|w| (w.name.as_str(), w.henries));
    let mut reserved = cards
        .clone()
        .map(|r| r.head.text.to_ascii_uppercase())
        .collect::<BTreeSet<_>>();
    let mut pairs = Vec::new();
    let mut seen = BTreeSet::new();
    let mut locations = BTreeMap::new();
    let mut authored = Vec::new();
    for r in cards {
        let card = coupling::parse(r).map_err(problem)?;
        let name = r.head.text;
        locations.insert(name, &r.head);
        let k = number(&card.coefficient)?;
        if !(-1.0..=1.0).contains(&k) {
            return Err(Diagnostic::at(
                &card.coefficient,
                "Coupling coefficient must be between -1 and 1.",
            ));
        }
        let mut group = Vec::new();
        let mut references = Vec::new();
        for token in card.windings {
            let &winding = names
                .get(&token.text.to_ascii_uppercase())
                .ok_or_else(|| Diagnostic::at(&token, "Expected an existing inductor winding."))?;
            let coil = (winding.name.as_str(), winding.multiplier);
            if group.contains(&coil) {
                return Err(Diagnostic::at(&token, "Repeated winding on K card."));
            }
            if group.len() >= spicesharp::MAX_DENSE_UNKNOWNS {
                return Err(Diagnostic::at(
                    &token,
                    "Winding count exceeds solver limit.",
                ));
            }
            group.push(coil);
            references.push(Name::read(&token)?);
        }
        let start = pairs.len();
        for (i, &(a, ma)) in group.iter().enumerate() {
            for &(b, mb) in &group[i + 1..] {
                if !seen.insert((a.min(b), a.max(b))) {
                    return Err(Diagnostic::at(&r.head, "Duplicate winding pair."));
                }
                pairs.push((name, a, b, effective(k, ma, mb, &card.coefficient)?));
            }
        }
        normalized(lines, &mut reserved, &group, &pairs[start..]);
        authored.push(CouplingCard {
            reference: Name::read(&r.head)?,
            windings: references,
            coefficient: card.coefficient.bytes,
            bytes: r.bytes(),
        });
    }
    let bound = Couplings::new(coils, pairs).map_err(|why| {
        let at = match &why {
            spicesharp::Error::InvalidValue(name) | spicesharp::Error::NonPassiveCoupling(name) => {
                locations.get(name.as_str()).copied()
            }
            _ => None,
        };
        Diagnostic::at(at.unwrap_or(&first.head), why.to_string())
    })?;
    Ok((bound, authored))
}
