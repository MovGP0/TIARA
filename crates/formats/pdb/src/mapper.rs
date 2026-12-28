//! Select a PDB footprint and map its ordered tokens to electrical terminals.

use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

use tiara_circuit::package::{Package, PackageId, PadPermutation, Terminal};
use tiara_format_ports::ImportMapper;

use crate::{Pdb, SectionKind, codec::Document};

mod replacement;
pub use replacement::CheckedPackage;

/// Resolve a section, component, alias and unit without consulting the UI.
pub struct PackageMapper<'a>(pub Pdb<'a>);

impl ImportMapper<Document<'_>, Package> for PackageMapper<'_> {
    type Error = io::Error;

    fn to_model(&self, document: &Document<'_>) -> io::Result<Package> {
        self.with_permutations(document, &[])
    }
}

impl PackageMapper<'_> {
    /// Apply saved pin swaps to the complete footprint, including unconnected pads.
    ///
    /// # Errors
    /// Rejects missing or ambiguous package mappings, partial permutations,
    /// repeated sources and pad identifiers outside the selected package.
    pub fn with_permutations(
        &self,
        document: &Document<'_>,
        permutations: &[PadPermutation],
    ) -> io::Result<Package> {
        self.select(document, |layout| self.project(layout, permutations))
    }

    fn project(
        &self,
        mut layout: Layout,
        permutations: &[PadPermutation],
    ) -> Result<Package, &'static str> {
        for permutation in permutations {
            // Assignment is simultaneous within a row, so cycles are
            // independent of key order.
            let targets = targets(&layout.pads, permutation)?;
            for connection in &mut layout.connections {
                connection.pad = targets[&connection.pad].clone();
            }
        }
        let request = self.0;
        let assignments = layout
            .connections
            .into_iter()
            .filter(|connection| connection.unit.is_none_or(|unit| unit == request.unit))
            .map(|connection| (connection.terminal, connection.pad));
        Package::new(
            PackageId {
                component: request.component.to_owned(),
                footprint: request.footprint.to_owned(),
                unit: request.unit,
            },
            assignments,
        )
    }

    fn select<T: PartialEq>(
        &self,
        document: &Document<'_>,
        project: impl Fn(Layout) -> Result<T, &'static str>,
    ) -> io::Result<T> {
        let request = self.0;
        // A schematic-only entry can still carry a nominal terminal list.
        if request.footprint.eq_ignore_ascii_case("NOPCB") {
            return Err(invalid(
                "NOPCB does not identify a physical footprint.".into(),
            ));
        }
        let mut selected = None;
        for section in document.sections_named(request.section.name().as_bytes()) {
            for entry in section.entries_named(request.component.as_bytes()) {
                let fail = |reason: &str| {
                    invalid(format!("Package database line {}: {reason}", entry.line))
                };
                let alternatives = entry.alternatives().map_err(|why| fail(&why.to_string()))?;
                for alternative in alternatives {
                    if !alternative
                        .aliases
                        .iter()
                        .any(|alias| alias.eq_ignore_ascii_case(request.footprint.as_bytes()))
                    {
                        continue;
                    }
                    let pins = alternative.pins.ok_or_else(|| fail("missing pin list"))?;
                    let layout = parse_layout(request, &pins).map_err(fail)?;
                    let package = project(layout).map_err(fail)?;
                    if selected.as_ref().is_some_and(|prior| prior != &package) {
                        return Err(fail("conflicting package definitions"));
                    }
                    selected = Some(package);
                }
            }
        }
        selected.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "No matching section, component and footprint in the package database.",
            )
        })
    }
}

fn invalid(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

struct Connection {
    terminal: Terminal,
    unit: Option<u32>,
    pad: String,
}

struct Layout {
    pads: BTreeSet<String>,
    connections: Vec<Connection>,
}

fn targets<'a>(
    pads: &BTreeSet<String>,
    permutation: &'a PadPermutation,
) -> Result<BTreeMap<&'a String, &'a String>, &'static str> {
    let sources = &permutation.sources;
    let targets: BTreeMap<_, _> = sources.iter().map(|(to, from)| (from, to)).collect();
    if !sources.keys().eq(pads.iter()) || !targets.keys().copied().eq(pads.iter()) {
        return Err("pin swaps must cover every pad exactly once");
    }
    Ok(targets)
}

fn parse_layout(request: Pdb<'_>, pins: &[&[u8]]) -> Result<Layout, &'static str> {
    let mut connections = Vec::new();
    let mut used = BTreeSet::new();
    let mut qualified = BTreeSet::new();
    let mut units = BTreeSet::new();
    for (index, token) in pins.iter().enumerate() {
        let text = std::str::from_utf8(token)
            .ok()
            .filter(|text| text.is_ascii())
            .ok_or("unsupported package token encoding")?;
        let (prefix, suffix) = text
            .split_once('@')
            .map_or((None, text), |(left, right)| (Some(left), right));
        if suffix.is_empty() || suffix.contains('@') {
            return Err("invalid terminal token");
        }

        // FUN_00ec34f0 selects logical pin numbers before '@' for DigitalICs.
        // FUN_00ececc0 leaves other tokens intact. FUN_00ee6f30 then uses
        // their prefix as a pad label, defaulting to the physical position.
        let digital = request.section == SectionKind::DigitalIcs;
        let pad = match prefix {
            Some(label) if !digital && !label.is_empty() => label.to_owned(),
            _ => (index + 1).to_string(),
        };
        if !pad.bytes().all(|b| b.is_ascii_alphanumeric()) || !used.insert(pad.clone()) {
            return Err("unsupported or repeated physical pad");
        }

        let (terminal, unit) = if digital {
            let (logical, unit) = split_unit(prefix.ok_or("missing logical pin number")?)?;
            let number = decimal(logical)?;
            if number == 0 || suffix.eq_ignore_ascii_case("NC") {
                continue;
            }
            (Terminal::Number(number), unit)
        } else {
            let (name, unit) = split_unit(suffix)?;
            if name.chars().any(char::is_control) {
                return Err("invalid terminal name");
            }
            if name.eq_ignore_ascii_case("NC") {
                continue;
            }
            (Terminal::Name(name.to_owned()), unit)
        };
        if let Some(unit) = unit {
            qualified.insert(terminal.clone());
            units.insert(unit);
        }
        connections.push(Connection {
            terminal,
            unit,
            pad,
        });
    }
    if connections.is_empty() {
        return Err("The selected unit has no connected pads.");
    }
    // A terminal may omit /1 when other copies use /2, /3, etc.
    // Leave unqualified shared supplies unexpanded, even with sparse units.
    for connection in &mut connections {
        if connection.unit.is_none()
            && (qualified.is_empty() || qualified.contains(&connection.terminal))
        {
            connection.unit = Some(1);
            units.insert(1);
        }
    }
    if !units.contains(&request.unit) {
        return Err("package does not declare the selected unit");
    }
    if units.len() == 1 {
        // A shared signal on a single-unit package and its explicitly
        // qualified form have identical membership.
        for connection in &mut connections {
            connection.unit = Some(request.unit);
        }
    }
    Ok(Layout {
        pads: used,
        connections,
    })
}

/// A slash also occurs inside signal names. Only a final decimal suffix
/// qualifies the terminal with a package unit.
fn split_unit(text: &str) -> Result<(&str, Option<u32>), &'static str> {
    if let Some((name, suffix)) = text.rsplit_once('/')
        && suffix.bytes().all(|b| b.is_ascii_digit())
    {
        if name.is_empty() {
            return Err("invalid unit qualifier");
        }
        let unit = decimal(suffix)?;
        if unit == 0 {
            return Err("package units start at one");
        }
        return Ok((name, Some(unit)));
    }
    Ok((text, None))
}

fn decimal(text: &str) -> Result<u32, &'static str> {
    if text.bytes().all(|b| b.is_ascii_digit())
        && let Ok(number) = text.parse()
    {
        return Ok(number);
    }
    Err("invalid logical pin or unit number")
}
