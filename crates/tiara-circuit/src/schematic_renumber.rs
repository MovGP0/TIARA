//! Renumber a complete design in drawing order, expanding each instance in place.
//! Local IDs can repeat in sibling macros. Only the designator allocator crosses
//! sheet boundaries. Package ownership and pin addresses are resolved locally.

use super::{BTreeMap, BTreeSet, Document, Id, Part, Sheet};

pub(super) fn library_prefix(fields: &[(String, String)]) -> &str {
    fields
        .iter()
        .find(|(key, _)| key == "Reference")
        .map(|(_, value)| value.as_str())
        .filter(|s| !s.is_empty() && s.len() <= 16 && s.bytes().all(|c| c.is_ascii_alphabetic()))
        .unwrap_or("U")
}

// A jumper caption names a net. Macro terminals are part of the interface.
// Native classes are stored as class + 0x201 (see the BOM collector).
fn fixed(document: &Document, part: &Part) -> bool {
    document.is_jumper(part)
        || crate::library_symbol::power_marker(part)
        || (part.catalogue.is_none() && matches!(part.kind.as_str(), "BlockPin" | "GND"))
        || part
            .registry
            .as_ref()
            .is_some_and(|r| r.code == 58 && r.handler.eq_ignore_ascii_case("TMacroPin"))
        || document.native_component_class(part.id).is_some_and(|tag| {
            matches!(tag, 0x203 | 0x23b | 0x296 | 0x297 | 0x2a1) || part.kind.starts_with("TSC-")
        })
}

#[derive(Default)]
struct Numbering {
    last: BTreeMap<String, usize>,
    reserved: BTreeSet<String>,
}

impl Numbering {
    fn reserve(&mut self, document: &Document) -> Result<(), String> {
        if !crate::library_symbol::valid_packages(document) {
            return Err("Check library package assignments before renumbering.".into());
        }
        for part in &document.parts {
            if part.locked {
                return Err(format!(
                    "Unlock {} before renumbering the project.",
                    part.label
                ));
            }
            if fixed(document, part) {
                self.reserved.insert(part.label.to_ascii_lowercase());
            }
            if let Some(body) = document.macro_body(part.id) {
                self.reserve(body)
                    .map_err(|why| format!("{}: {why}", part.label))?;
            }
        }
        Ok(())
    }

    fn next(&mut self, prefix: &str) -> String {
        let count = self.last.entry(prefix.to_ascii_lowercase()).or_default();
        loop {
            *count += 1;
            let name = format!("{prefix}{count}");
            if self.reserved.insert(name.to_ascii_lowercase()) {
                return name;
            }
        }
    }

    fn apply(&mut self, source: &Document, next: &mut Document) -> Result<bool, String> {
        let groups = shared_units(source)?;
        let mut packages = BTreeMap::new();
        let mut changed = false;
        let mut renamed = BTreeSet::new();
        for (old, part) in source.parts.iter().zip(&mut next.parts) {
            if !fixed(source, old) {
                let (reference, suffix) = caption(source, old);
                let prefix = prefix(source, old, reference);
                let name = if let Some(owner) = groups.get(&old.id) {
                    packages
                        .entry(*owner)
                        .or_insert_with(|| self.next(prefix))
                        .clone()
                } else {
                    self.next(prefix)
                };
                if name != reference {
                    renamed.insert(reference.to_ascii_lowercase());
                    renamed.insert(name.to_ascii_lowercase());
                    part.label = name + suffix;
                    changed = true;
                }
            }
            if let Some(body) = source.macro_body(part.id) {
                let target = next
                    .macro_bodies
                    .get_mut(&part.id)
                    .ok_or("Missing macro body.")?;
                changed |= self
                    .apply(body, target)
                    .map_err(|why| format!("{}: {why}", old.label))?;
            }
        }
        if !renamed.is_empty() {
            check_text(source, &renamed)?;
            next.renumber_pin_paths(source)?;
        }
        // Unmodified native scopes reuse their original encoded bytes. Propagate
        // changes all the way up even if the owning macro kept its reference.
        next.modified |= changed;
        Ok(changed)
    }
}

// Native classes can use shorter designators than the palette (P for POT).
fn prefix<'a>(document: &Document, part: &'a Part, reference: &'a str) -> &'a str {
    let letters = reference.trim_end_matches(|c: char| c.is_ascii_digit());
    if document.native_component_class(part.id).is_some()
        && !letters.is_empty()
        && letters.len() < reference.len()
        && letters.bytes().all(|b| b.is_ascii_alphabetic())
    {
        return letters;
    }
    part.reference_prefix()
}

// Native labels can have a trailing value or expression after the designator.
fn caption<'a>(document: &Document, part: &'a Part) -> (&'a str, &'a str) {
    if document.native_component_class(part.id).is_some()
        && let Some(at) = part.label.find([',', '='])
        && at > 0
    {
        return part.label.split_at(at);
    }
    (&part.label, "")
}

// The native footprint editor treats different units of the same reference
// and device class as one physical component. Two copies of unit 1 alone
// are independent. Imported library symbols carry an explicit package ID
// independent of each section's individually addressable schematic label.
fn shared_units(document: &Document) -> Result<BTreeMap<Id, Id>, String> {
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for part in &document.parts {
        if let Some(package) = part.native_package()
            && !part.label.is_empty()
        {
            groups
                .entry((
                    document.native_component_class(part.id),
                    &part.label,
                    &package.component,
                ))
                .or_default()
                .push((part.id, package.unit));
        }
    }
    let mut owners = BTreeMap::new();
    for ((_, label, _), group) in groups {
        let units: BTreeSet<_> = group.iter().map(|(_, unit)| *unit).collect();
        if units.len() > 1 {
            if units.len() != group.len() {
                return Err(format!(
                    "Package {label} has repeated units. Resolve its assignments before renumbering."
                ));
            }
            let owner = group[0].0;
            owners.extend(group.into_iter().map(|(id, _)| (id, owner)));
        }
    }
    Ok(owners)
}

// These fields contain user-authored expressions rather than links by ID.
// Never let a label swap silently retarget a saved calculation or SPICE card.
fn check_text(source: &Document, renamed: &BTreeSet<String>) -> Result<(), String> {
    let hyphenated = renamed.iter().any(|name| name.contains('-'));
    let checks = |text: &str| {
        let matches =
            |token: &str| !token.is_empty() && renamed.contains(&token.to_ascii_lowercase());
        text.split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(matches)
            || (hyphenated
                && text
                    .split(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '-'))
                    .any(matches))
    };
    for curve in source.saved_curves.values().flatten() {
        if checks(&curve.expression)
            || curve.x_expression.as_deref().is_some_and(checks)
            || curve.inputs.iter().any(|name| checks(name))
        {
            return Err(format!(
                "Saved function {} uses a reference being renumbered. Edit or remove it first.",
                curve.name
            ));
        }
    }
    if source.spice_commands.iter().any(|row| checks(row))
        || source
            .notes
            .iter()
            .any(|note| note.is_spice_command_text() && checks(&note.text))
    {
        return Err(
            "A SPICE command uses a reference being renumbered. Edit the command first.".into(),
        );
    }
    Ok(())
}

// Physical references are project-wide. A local editor ID or a shared native
// package ID only means something inside its own macro instance.
struct BoardRenames<'a> {
    changes: &'a BTreeMap<String, String>,
    affected: BTreeSet<String>,
    found: BTreeSet<String>,
}

impl BoardRenames<'_> {
    fn apply(&mut self, source: &Document, next: &mut Document) -> Result<bool, String> {
        let groups = shared_units(source)?;
        let mut local = BTreeSet::new();
        let mut renamed = BTreeSet::new();
        let mut changed = false;
        for (old, part) in source.parts.iter().zip(&mut next.parts) {
            let (reference, suffix) = caption(source, old);
            let key = reference.to_ascii_lowercase();
            if self.affected.contains(&key) {
                let new = self.changes.get(reference).ok_or_else(|| {
                    format!("Reference {reference} is already in use or differs in case.")
                })?;
                if old.locked
                    || old.hidden
                    || fixed(source, old)
                    || source.macro_body(old.id).is_some()
                    || crate::draft_symbols::is_bench_instrument(old)
                {
                    return Err(format!(
                        "Cannot change PCB reference {reference}. Check locks and package ownership."
                    ));
                }
                let owner = groups.get(&old.id).copied().unwrap_or(old.id);
                if local.insert(owner) && !self.found.insert(reference.to_owned()) {
                    return Err(format!("Ambiguous PCB reference {reference}."));
                }
                renamed.insert(key);
                renamed.insert(new.to_ascii_lowercase());
                part.label = format!("{new}{suffix}");
                changed = true;
            }
            if let Some(body) = source.macro_body(old.id) {
                let target = next
                    .macro_bodies
                    .get_mut(&old.id)
                    .ok_or("Missing macro body.")?;
                changed |= self
                    .apply(body, target)
                    .map_err(|why| format!("{}: {why}", old.label))?;
            }
        }
        if !renamed.is_empty() {
            check_text(source, &renamed)?;
            next.renumber_pin_paths(source)?;
        }
        next.modified |= changed;
        Ok(changed)
    }
}

impl Sheet {
    /// Apply one legacy BAN rename in source order. Legacy files can contain
    /// chains and can rename locked items. Verify every pin path independently
    /// of editor selection before committing this undo step.
    ///
    /// # Errors
    /// Rejects ambiguous names, collisions and changes to addressed terminals.
    pub fn rename_from_annotation(&mut self, from: &str, to: &str) -> Result<bool, String> {
        let Some(id) = self.part_called(from) else {
            return Ok(false);
        };
        if self.document.parts.iter().any(|part| {
            part.id != id
                && (part.label.eq_ignore_ascii_case(from) || part.label.eq_ignore_ascii_case(to))
        }) {
            return Err(format!("Ambiguous or occupied reference {from} → {to}."));
        }
        let mut next = self.document.clone();
        let part = next
            .parts
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or("Missing source part.")?;
        to.clone_into(&mut part.label);
        next.renumber_pin_paths(&self.document)?;
        next.modified = true;
        self.remember();
        self.document = next;
        Ok(true)
    }

    /// Apply a complete board rename list in one undo step. Keep native value
    /// suffixes, physical package groups and individual pin addresses intact.
    ///
    /// # Errors
    /// Rejects missing or ambiguous references, occupied destinations, locked
    /// or special components, and changes that would break a saved expression.
    pub fn rename_board_references(
        &mut self,
        changes: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        if !self.outer.is_empty() {
            return Err("Return to the main schematic before back annotation.".into());
        }
        let affected: BTreeSet<_> = changes
            .keys()
            .chain(changes.values())
            .map(|name| name.to_ascii_lowercase())
            .collect();
        if changes.is_empty()
            || affected.len() != 2 * changes.len()
            || affected.iter().any(|name| {
                name.trim().is_empty()
                    || name.contains([',', '='])
                    || name.chars().any(char::is_control)
            })
        {
            return Err("Use distinct, nonempty board references.".into());
        }
        let mut batch = BoardRenames {
            changes,
            affected,
            found: BTreeSet::new(),
        };
        let mut next = self.document.clone();
        batch.apply(&self.document, &mut next)?;
        if let Some(missing) = changes.keys().find(|r| !batch.found.contains(*r)) {
            return Err(format!(
                "Board reference {missing} is missing from this schematic."
            ));
        }
        next.validate_macro_interfaces()?;
        if !crate::library_symbol::valid(&next) {
            return Err("Check package connections before back annotation.".into());
        }
        self.remember();
        self.document = next;
        Ok(())
    }

    /// Assign one sequence per prefix to the main circuit and all its owned
    /// macro instances. Commit every changed scope as a single undo step.
    ///
    /// # Errors
    /// Returns an error before changing history for nested edits, locked
    /// components, ambiguous packages or unsafe connection or formula changes.
    pub fn renumber(&mut self) -> Result<(), String> {
        if !self.outer.is_empty() {
            return Err("Return to the main sheet to renumber the project.".into());
        }
        let mut numbering = Numbering::default();
        numbering.reserve(&self.document)?;
        let mut next = self.document.clone();
        if numbering.apply(&self.document, &mut next)? {
            next.validate_macro_interfaces()?;
            self.remember();
            self.document = next;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "schematic_renumber_tests.rs"]
mod tests;
