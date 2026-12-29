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
    /// Passive contacts wired off the PCB, still present in the schematic.
    pub external_pins: Vec<String>,
    pub external_pin_error: Option<String>,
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
    // Never infer off-board wiring from a missing land or a contact name.
    // Validate the entire declaration before excluding even one terminal.
    fn external_pins<'a>(
        &'a self,
        terminals: &BTreeMap<&str, bool>,
        copper: &BTreeMap<&str, Vec<usize>>,
    ) -> Result<BTreeSet<&'a str>, String> {
        let mut fields = self
            .fields
            .iter()
            .filter(|f| f.name == "TIARA_ExternalPins");
        let mut external = BTreeSet::new();
        let Some(field) = fields.next() else {
            return Ok(external);
        };
        if fields.next().is_some() {
            return Err("Multiple external pin declarations".into());
        }
        for number in field.value.split(',').map(str::trim) {
            if number.is_empty() || !terminals.contains_key(number) || !external.insert(number) {
                return Err("External pins must list distinct, existing pin numbers".into());
            }
            if copper.contains_key(number) {
                return Err(format!("External pin {number} also has a copper pad"));
            }
        }
        for pin in &self.pins {
            if external.contains(pin.number.as_str())
                && (pin.hidden || pin.electrical != "passive" || !pin.functions.is_empty())
            {
                return Err(format!(
                    "External pin {} must be a visible, fixed passive contact",
                    pin.number
                ));
            }
        }
        Ok(external)
    }

    // A repeated site can be verified without selecting a drawing only if
    // all styles share the same pins on a single unit.
    fn repeats_fixed_contacts(&self) -> bool {
        self.power.is_none()
            && self.package_bonds.is_empty()
            && self.pins.iter().all(|pin| pin.unit == 1 && pin.style == 0)
            && self.artwork.graphics.iter().all(|g| g.unit <= 1)
            && crate::drawing::repeated_pads(&self.pins, &[], &self.bonds).is_some_and(|repeated| {
                !self
                    .field("TIARA_ExternalPins")
                    .split(',')
                    .any(|pad| repeated.contains(pad.trim()))
            })
    }

    /// Match exact pad identifiers. Alternative drawings of the same physical
    /// pin contribute one number, as do shared pins of a multi-unit device.
    #[must_use]
    pub fn check_pads(&self, footprint: &Footprint) -> PadCheck {
        let mut check = PadCheck::default();
        let mut terminals = BTreeMap::new();
        let mut seen = BTreeSet::new();
        let mut ambiguous = BTreeSet::new();
        let mut repeats_allowed = None;
        for pin in &self.pins {
            let number = pin.number.as_str();
            if number.trim().is_empty() {
                check.unnumbered_pins += 1;
                continue;
            }
            let reserved = pin.electrical == "no_connect";
            let previous = terminals.insert(number, reserved);
            if previous.is_some_and(|nc| nc != reserved)
                || (!seen.insert((number, pin.unit, pin.style))
                    && !*repeats_allowed.get_or_insert_with(|| self.repeats_fixed_contacts()))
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
        match self.external_pins(&terminals, &copper) {
            Ok(external) => {
                for number in external {
                    terminals.remove(number);
                    check.external_pins.push(number.to_owned());
                }
            }
            Err(error) => check.external_pin_error = Some(error),
        }
        check.missing = difference(&terminals, &copper);
        check.extra = difference(&copper, &terminals);
        if !terminals.is_empty()
            && check.external_pin_error.is_none()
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
