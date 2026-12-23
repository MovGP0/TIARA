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
    use super::{Package, PackageId, Terminal};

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
