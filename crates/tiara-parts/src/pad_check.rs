//! Check a whole package independently of the unit and drawing being previewed.
use crate::{Component, Footprint, Pad};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// One physical number may identify several copper lands. Indices refer to
/// the original footprint, including any intervening mechanical features.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct PadGroup {
    pub number: String,
    pub indices: Vec<usize>,
    /// Keep a declared no-connect terminal out of signal routing.
    pub reserved: bool,
}

/// An exact number match alone cannot establish orientation or mechanical fit.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct PadCheck {
    pub pin_numbers: usize,
    pub copper_numbers: usize,
    pub unnumbered_pins: usize,
    pub unnumbered_copper: usize,
    pub missing: Vec<String>,
    pub extra: Vec<String>,
    pub ambiguous: Vec<String>,
    pub non_copper: BTreeSet<String>,
    /// Never publish a partial mapping, even if some numbers coincide.
    pub mapping: Option<Vec<PadGroup>>,
}

impl Pad {
    fn electrical(&self) -> bool {
        matches!(self.kind.as_str(), "smd" | "thru_hole" | "connect")
            && self.layers.iter().any(|layer| layer.ends_with(".Cu"))
    }
}

impl Component {
    /// Match exact pad identifiers. Alternative drawings of the same physical
    /// pin contribute one number, as do shared pins of a multi-unit device.
    #[must_use]
    pub fn check_pads(&self, footprint: &Footprint) -> PadCheck {
        let mut check = PadCheck::default();
        let mut terminals = BTreeMap::new();
        let mut seen = BTreeSet::new();
        let mut ambiguous = BTreeSet::new();
        for pin in &self.pins {
            let number = pin.number.as_str();
            if number.trim().is_empty() {
                check.unnumbered_pins += 1;
                continue;
            }
            let reserved = pin.electrical == "no_connect";
            let previous = terminals.insert(number, reserved);
            if previous.is_some_and(|nc| nc != reserved)
                || !seen.insert((number, pin.unit, pin.style))
                || number.trim() != number
                || number.chars().any(char::is_control)
            {
                ambiguous.insert(number.to_owned());
            }
        }
        // A common pin overlaps a unit- or style-specific pin in the same
        // drawing. Check both directions after indexing, independent of order.
        let common_styles: BTreeSet<_> = seen
            .iter()
            .filter_map(|&(n, _, s)| (s == 0).then_some(n))
            .collect();
        for &(n, u, s) in &seen {
            if (s != 0 && seen.contains(&(n, u, 0)))
                || (u != 0 && (seen.contains(&(n, 0, s)) || seen.contains(&(n, 0, 0))))
                || (u == 0 && s != 0 && common_styles.contains(n))
            {
                ambiguous.insert(n.to_owned());
            }
        }
        let mut copper: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (index, pad) in footprint.pads.iter().enumerate() {
            if !pad.electrical() {
                if !pad.number.trim().is_empty() {
                    check.non_copper.insert(pad.number.clone());
                }
            } else if pad.number.trim().is_empty() {
                check.unnumbered_copper += 1;
            } else {
                copper.entry(&pad.number).or_default().push(index);
            }
        }
        check.pin_numbers = terminals.len();
        check.copper_numbers = copper.len();
        check.ambiguous = ambiguous.into_iter().collect();
        check.missing = difference(&terminals, &copper);
        check.extra = difference(&copper, &terminals);
        if !terminals.is_empty()
            && check.unnumbered_pins == 0
            && check.ambiguous.is_empty()
            && check.missing.is_empty()
            && check.extra.is_empty()
        {
            check.mapping = Some(
                copper
                    .into_iter()
                    .map(|(number, indices)| PadGroup {
                        number: number.to_owned(),
                        indices,
                        reserved: terminals[number],
                    })
                    .collect(),
            );
        }
        check
    }
}

fn difference<A, B>(left: &BTreeMap<&str, A>, right: &BTreeMap<&str, B>) -> Vec<String> {
    let mut numbers: Vec<_> = left
        .keys()
        .filter(|n| !right.contains_key(**n))
        .map(|n| (*n).to_owned())
        .collect();
    numbers.sort_by_key(|n| n.parse::<u64>().unwrap_or(u64::MAX));
    numbers
}
