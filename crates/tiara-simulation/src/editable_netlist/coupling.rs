//! Resolve magnetic declarations only after all branch names are known.
use super::{BTreeMap, BTreeSet, Diagnostic, Program, Record, number, problem};
use spicesharp::Couplings;
use tiara_format_spice::coupling;

impl Program {
    pub(super) fn requires_binding(&self) -> bool {
        !self.couplings.is_empty()
            || self
                .elements
                .iter()
                .any(|e| e.model.is_some() || e.line.is_some())
    }
}

pub(super) fn bind(
    records: &[Record<'_>],
    windings: &[super::passive::Winding],
    lines: &mut Vec<String>,
) -> Result<Couplings, Diagnostic> {
    let mut cards = records
        .iter()
        .filter(|r| r.head.text.starts_with(['K', 'k']))
        .peekable();
    let Some(first) = cards.peek().copied() else {
        return Ok(Couplings::default());
    };
    let names = windings
        .iter()
        .map(|w| (w.name.to_ascii_uppercase(), w))
        .collect::<BTreeMap<_, _>>();
    let coils = windings.iter().map(|w| (w.name.as_str(), w.henries));
    let mut pairs = Vec::new();
    let mut seen = BTreeSet::new();
    let mut locations = BTreeMap::new();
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
        for token in card.windings {
            let &winding = names
                .get(&token.text.to_ascii_uppercase())
                .ok_or_else(|| Diagnostic::at(&token, "Expected an existing inductor winding."))?;
            if winding.multiplier.to_bits() != 1_f64.to_bits() {
                return Err(Diagnostic::at(
                    &token,
                    "Coupling a multiplied winding requires an explicit mutual inductance convention.",
                ));
            }
            let coil = winding.name.as_str();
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
        }
        for (i, &a) in group.iter().enumerate() {
            for &b in &group[i + 1..] {
                if !seen.insert((a.min(b), a.max(b))) {
                    return Err(Diagnostic::at(&r.head, "Duplicate winding pair."));
                }
                pairs.push((name, a, b, k));
            }
        }
        lines.push(format!("{name} {} {k:e}", group.join(" ")));
    }
    Couplings::new(coils, pairs).map_err(|why| {
        let at = match &why {
            spicesharp::Error::InvalidValue(name) | spicesharp::Error::NonPassiveCoupling(name) => {
                locations.get(name.as_str()).copied()
            }
            _ => None,
        };
        Diagnostic::at(at.unwrap_or(&first.head), why.to_string())
    })
}
