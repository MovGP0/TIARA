//! Connections between a selected component unit and its physical package.
//! The logical terminal identity is independent of its position on a drawing.

use std::collections::{BTreeMap, BTreeSet};

/// One unit of a component fitted into a specific footprint.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct PackageId {
    pub component: String,
    pub footprint: String,
    pub unit: u32,
}

/// One assignment for each physical pad, in destination-to-source order.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct PadPermutation {
    pub sources: BTreeMap<String, String>,
}

/// A selection and any successive package pin permutations applied to it.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct PackageSelection {
    pub id: PackageId,
    pub permutations: Vec<PadPermutation>,
}

impl PackageSelection {
    /// Check the native identity and each simultaneous destination-to-source
    /// permutation. The selected catalogue must still verify the actual pad set.
    ///
    /// # Errors
    /// Rejects schematic placeholders, invalid short strings and swaps that
    /// omit, invent or repeat a pad relative to the other entries.
    pub fn validate(&self) -> Result<(), &'static str> {
        let id = &self.id;
        // The native string is "footprint (component)" plus a NUL byte.
        if id.unit == 0
            || id.footprint.eq_ignore_ascii_case("NOPCB")
            || id.footprint.eq_ignore_ascii_case("TIARA")
            || id.footprint.len() + id.component.len() + 4 > usize::from(u8::MAX)
            || [&id.component, &id.footprint]
                .iter()
                .any(|name| !valid(name) || !name.is_ascii() || name.contains(['(', ')']))
        {
            return Err("Invalid native package identity.");
        }
        for row in &self.permutations {
            let pads = &row.sources;
            let sources: BTreeSet<_> = pads.values().collect();
            if pads.is_empty()
                || !pads.keys().eq(sources)
                || !pads.keys().eq(self.permutations[0].sources.keys())
                || pads.keys().any(|pad| pad.is_empty() || !pad.bytes().all(|b| b.is_ascii_alphanumeric()))
                // Each native pair ends in a comma, and the row ends in NUL.
                || pads.keys().map(|pad| 2 * (pad.len() + 1)).sum::<usize>() >= usize::from(u8::MAX)
            {
                return Err("Each package swap must permute the same set of pads.");
            }
        }
        Ok(())
    }
}

/// A named terminal and a logical pin number belong to different namespaces.
/// In particular, a terminal named "2" need not be the second logical pin.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Terminal {
    Name(String),
    Number(u32),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Package {
    id: PackageId,
    pads: BTreeMap<Terminal, Vec<String>>,
}

fn valid(text: &str) -> bool {
    !text.is_empty() && text.trim() == text && !text.chars().any(char::is_control)
}

impl Package {
    /// Build one complete mapping, preserving pad order within each terminal.
    /// Disconnected pads have no assignment.
    ///
    /// # Errors
    /// Requires a valid identity and at least one connection. Rejects empty
    /// names, zero-based indices and repeated physical pads.
    pub fn new(
        id: PackageId,
        connections: impl IntoIterator<Item = (Terminal, String)>,
    ) -> Result<Self, &'static str> {
        if id.unit == 0 || !valid(&id.component) || !valid(&id.footprint) {
            return Err("A package requires a component, footprint and positive unit.");
        }
        let mut used = BTreeSet::new();
        let mut pads = BTreeMap::<Terminal, Vec<String>>::new();
        for (terminal, pad) in connections {
            match &terminal {
                Terminal::Name(name) if !valid(name) => return Err("Invalid terminal name."),
                Terminal::Number(0) => return Err("Logical pin numbers start at one."),
                _ => {}
            }
            if !valid(&pad) || !used.insert(pad.clone()) {
                return Err("Invalid or repeated physical pad.");
            }
            pads.entry(terminal).or_default().push(pad);
        }
        if pads.is_empty() {
            return Err("The selected unit has no connected pads.");
        }
        Ok(Self { id, pads })
    }

    #[must_use]
    pub const fn id(&self) -> &PackageId {
        &self.id
    }

    /// Number of connected logical terminals, regardless of pads per terminal.
    #[must_use]
    pub const fn terminal_count(&self) -> usize {
        self.pads.len()
    }

    /// Physical pad labels for the exact terminal name, in package order.
    #[must_use]
    pub fn pads_by_name(&self, name: &str) -> &[String] {
        self.pads
            .get(&Terminal::Name(name.to_owned()))
            .map_or(&[], Vec::as_slice)
    }

    /// Look up a one-based logical terminal, never a screen position.
    #[must_use]
    pub fn pads_by_number(&self, number: u32) -> &[String] {
        self.pads
            .get(&Terminal::Number(number))
            .map_or(&[], Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use super::{Package, PackageId, PackageSelection, PadPermutation, Terminal};

    #[test]
    fn native_selections_require_complete_consistent_swap_rows() {
        let swap = |a: &str, b: &str| PadPermutation {
            sources: [(a.to_owned(), b.to_owned()), (b.to_owned(), a.to_owned())].into(),
        };
        let mut selection = PackageSelection {
            id: identity(),
            permutations: vec![swap("A1", "B2")],
        };
        assert!(selection.validate().is_ok());
        selection.permutations.push(swap("B2", "C3"));
        assert!(selection.validate().is_err());
        selection.permutations = vec![swap("A1", "A_")];
        assert!(selection.validate().is_err());
        selection.permutations.clear();
        for bad in ["", " no", "TIARA", "NoPCB", "bad(", &"x".repeat(252)] {
            selection.id.footprint = bad.to_owned();
            assert!(selection.validate().is_err());
        }
    }

    fn identity() -> PackageId {
        PackageId {
            component: "Amplifier".into(),
            footprint: "QFN".into(),
            unit: 2,
        }
    }

    #[test]
    fn terminal_identity_preserves_all_connected_pads_in_order() -> Result<(), &'static str> {
        let p = Package::new(
            identity(),
            [
                (Terminal::Name("2".into()), "A5".into()),
                (Terminal::Number(2), "9".into()),
                (Terminal::Name("2".into()), "A1".into()),
            ],
        )?;
        assert_eq!(p.id(), &identity());
        assert_eq!(p.pads_by_name("2"), ["A5", "A1"]);
        assert_eq!(p.pads_by_number(2), ["9"]);
        assert!(p.pads_by_number(1).is_empty());
        assert!(p.pads_by_name("A5").is_empty());
        Ok(())
    }

    #[test]
    fn rejects_partial_or_ambiguous_connections() {
        let pad = (Terminal::Number(1), "A".to_owned());
        assert!(Package::new(identity(), []).is_err());
        assert!(
            Package::new(
                PackageId {
                    unit: 0,
                    ..identity()
                },
                [pad.clone()]
            )
            .is_err()
        );
        assert!(
            Package::new(
                PackageId {
                    component: String::new(),
                    ..identity()
                },
                [pad.clone()]
            )
            .is_err()
        );
        for invalid in [
            (Terminal::Number(2), "A".into()),
            (Terminal::Number(0), "B".into()),
            (Terminal::Name(" ".into()), "B".into()),
            (Terminal::Number(2), "B\n".into()),
        ] {
            assert!(Package::new(identity(), [pad.clone(), invalid]).is_err());
        }
    }
}
