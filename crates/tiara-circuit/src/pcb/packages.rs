//! Resolve one physical owner per native package or explicitly grouped
//! embedded symbol. Never infer ownership from a visible pin caption.
use super::{BTreeMap, BTreeSet, Component, Document, Id, Node, Part, Projection, Symbol, library};

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Owner {
    Single(Id),
    Library(u32),
    Native(u16, String, String),
}

struct Unit {
    owner: Owner,
    number: u32,
    reference: String,
    footprint: String,
    pads: Vec<Vec<String>>,
}

#[derive(Default)]
pub(super) struct Packages {
    placed: BTreeMap<Owner, (usize, BTreeSet<u32>)>,
    on_board: BTreeMap<u32, bool>,
}

fn valid(name: &str) -> bool {
    !name.is_empty()
        && name == name.trim()
        && !name.chars().any(char::is_control)
        && !name.contains("${")
        && !name.contains('?')
}

fn duplicate(reference: &str) -> String {
    format!(
        "Duplicate physical reference {reference}. Use Tools → PCB Tools → Renumber Components before exporting."
    )
}

impl Packages {
    pub(super) fn place(
        &mut self,
        project: &mut Projection,
        doc: &Document,
        part: &Part,
        pins: &[Option<Node>],
        lookup: &mut impl FnMut(&Document, &Part) -> Result<Vec<Vec<String>>, String>,
    ) -> Result<(), String> {
        let Some(unit) = self.resolve(doc, part, lookup)? else {
            return Ok(());
        };
        if !valid(&unit.reference) {
            return Err("Assign a valid PCB reference before exporting.".into());
        }
        if !valid(&unit.footprint)
            || unit.footprint.eq_ignore_ascii_case("NOPCB")
            || unit.footprint.eq_ignore_ascii_case("TIARA")
        {
            return Err("Unassigned footprint. Select a physical package.".into());
        }
        if unit.pads.is_empty()
            || unit.pads.len() != pins.len()
            || unit.pads.iter().any(Vec::is_empty)
        {
            return Err(
                "The footprint does not map every logical terminal to a physical pad.".into(),
            );
        }
        if let Some(body) = crate::library_symbol::embedded(part)
            && let Some((pin, _)) = body
                .pins
                .iter()
                .zip(pins)
                .find(|(pin, node)| pin.electrical == "no_connect" && node.is_some())
        {
            return Err(format!(
                "Disconnect the no-connect pad {} before export.",
                pin.number
            ));
        }
        let index = if let Some((index, units)) = self.placed.get_mut(&unit.owner) {
            if !units.insert(unit.number) {
                return Err(duplicate(&unit.reference));
            }
            let owner = &project.parts[*index];
            if owner.footprint != unit.footprint || owner.value != part.value {
                return Err(format!(
                    "Conflicting footprint or value on units of {}.",
                    owner.reference
                ));
            }
            *index
        } else {
            if !project
                .references
                .insert(unit.reference.to_ascii_lowercase())
            {
                return Err(duplicate(&unit.reference));
            }
            let index = project.parts.len();
            project.parts.push(Component {
                reference: unit.reference,
                value: part.value.clone(),
                footprint: unit.footprint,
                pads: Vec::new(),
            });
            self.placed
                .insert(unit.owner, (index, BTreeSet::from([unit.number])));
            index
        };
        for (pads, &node) in unit.pads.into_iter().zip(pins) {
            for number in pads {
                if !valid(&number) {
                    return Err("Missing or invalid physical pad number.".into());
                }
                let nodes = project
                    .assignments
                    .entry((index, number.clone()))
                    .or_insert_with(|| {
                        project.parts[index].pads.push(number);
                        Vec::new()
                    });
                nodes.extend(node);
            }
        }
        Ok(())
    }

    fn resolve(
        &mut self,
        doc: &Document,
        part: &Part,
        lookup: &mut impl FnMut(&Document, &Part) -> Result<Vec<Vec<String>>, String>,
    ) -> Result<Option<Unit>, String> {
        if let Some(Symbol::Library {
            drawing,
            unit,
            numbers,
            pin_names,
            fields,
            on_board,
            ..
        }) = library(part)
        {
            let package = drawing.as_ref().and_then(|d| d.package.as_ref());
            if let Some(owner) = package
                && *self.on_board.entry(owner.instance).or_insert(*on_board) != *on_board
            {
                return Err("The units of this package disagree on PCB inclusion.".into());
            }
            if !*on_board {
                return Ok(None);
            }
            if *unit == 0
                || numbers.len() != pin_names.len()
                || part
                    .catalogue
                    .as_ref()
                    .is_none_or(|identity| &identity.model_pins != numbers)
                || part
                    .pins
                    .iter()
                    .zip(numbers)
                    .any(|(pin, number)| &pin.name != number)
            {
                return Err("Check embedded symbol terminal numbers and unit identity.".into());
            }
            if drawing.is_none() && numbers.iter().collect::<BTreeSet<_>>().len() != numbers.len() {
                return Err("Repeated pad without verified terminal geometry.".into());
            }
            let mut footprints = fields
                .iter()
                .filter(|(k, _)| k.eq_ignore_ascii_case("Footprint"));
            let footprint = footprints
                .next()
                .map_or_else(String::new, |(_, value)| value.clone());
            if footprints.next().is_some() {
                return Err("Multiple footprint fields on one symbol.".into());
            }
            return Ok(Some(Unit {
                owner: package.map_or(Owner::Single(part.id), |p| Owner::Library(p.instance)),
                number: u32::from(*unit),
                reference: part.label.clone(),
                footprint,
                pads: numbers.iter().map(|n| vec![n.clone()]).collect(),
            }));
        }
        let Some(selection) = part.native_package_selection() else {
            return Err(
                "Unassigned footprint. Assign a native package or an on-board library symbol."
                    .into(),
            );
        };
        selection.validate()?;
        let class = doc
            .native_component_class(part.id)
            .ok_or("A native footprint requires a verified native component class.")?;
        let reference = part.label.split([',', '=']).next().unwrap_or_default();
        let package = &selection.id;
        let pads = lookup(doc, part)?;
        let mut assigned = BTreeSet::new();
        if pads.iter().flatten().any(|pad| !assigned.insert(pad)) {
            return Err("A physical pad occurs twice in one native unit.".into());
        }
        Ok(Some(Unit {
            owner: Owner::Native(class, part.label.clone(), package.component.clone()),
            number: package.unit,
            reference: reference.to_owned(),
            footprint: package.footprint.clone(),
            pads,
        }))
    }
}
