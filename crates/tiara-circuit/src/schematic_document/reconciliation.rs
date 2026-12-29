//! Compare direct schematic instances and stage compatible replacements in
//! a detached working copy. Only acceptance records a live sheet transaction.
use super::{Document, Id, Part, Sheet};
use crate::macro_interface::{Interface, Source};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

mod revision;
pub(super) use revision::now_ms;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: u32,
    pub reference: String,
    pub name: String,
    pub parts: usize,
    pub modified_ms: Option<u64>,
    pub reason: Option<String>,
    pub recommended: bool,
}

#[derive(Clone, Copy)]
struct Block<'a> {
    host: &'a Part,
    body: &'a Document,
}

type Key<'a> = (&'a str, &'a str);

impl<'a> Block<'a> {
    fn key(self) -> Key<'a> {
        let name = self
            .body
            .macro_interface()
            .map_or(self.host.value.as_str(), |i| i.name.as_str());
        (&self.host.label, name)
    }

    fn row(self, reason: Option<&str>, recommended: bool) -> Row {
        let (reference, name) = self.key();
        Row {
            id: self.host.id.number(),
            reference: reference.to_owned(),
            name: name.to_owned(),
            parts: self.body.parts.len(),
            modified_ms: self.body.block_modified_ms,
            reason: reason.map(str::to_owned),
            recommended,
        }
    }

    fn interface(self) -> Result<&'a Interface, &'static str> {
        let interface = self
            .body
            .macro_interface()
            .ok_or("Missing terminal mapping.")?;
        if self.host.label.trim().is_empty() {
            return Err("Missing block reference.");
        }
        if self.host.hidden {
            return Err("Hidden block.");
        }
        if matches!(interface.source, Source::Spice { .. }) {
            return Err("SPICE macros have no editable schematic.");
        }
        if matches!(interface.source, Source::Vhdl { .. }) {
            return Err("Edit the VHDL source in Macro Properties.");
        }
        if self.host.kind != "Macro" || !interface.matches_pins(&self.host.pins) {
            return Err("Invalid block symbol.");
        }
        interface.validate(self.body)?;
        Ok(interface)
    }
}

struct Index<'a> {
    blocks: Vec<Block<'a>>,
    keys: BTreeMap<Key<'a>, Option<Block<'a>>>,
    duplicate_ids: BTreeSet<Id>,
}

impl<'a> Index<'a> {
    fn new(document: &'a Document) -> Self {
        let mut blocks = Vec::with_capacity(document.macro_bodies.len());
        let mut keys = BTreeMap::new();
        let mut duplicate_ids = BTreeSet::new();
        let mut seen = BTreeSet::new();
        for host in &document.parts {
            if let Some(body) = document.macro_body(host.id) {
                let block = Block { host, body };
                if host.id == Id::none()
                    || host.id.number() > document.next_id
                    || !seen.insert(host.id)
                {
                    duplicate_ids.insert(host.id);
                }
                keys.entry(block.key())
                    .and_modify(|v| *v = None)
                    .or_insert(Some(block));
                blocks.push(block);
            }
        }
        Self {
            blocks,
            keys,
            duplicate_ids,
        }
    }

    fn unique(&self, key: Key<'_>) -> Result<Block<'a>, &'static str> {
        let block = self
            .keys
            .get(&key)
            .ok_or("No matching reference and block name.")?
            .ok_or("Ambiguous block reference and name.")?;
        if self.duplicate_ids.contains(&block.host.id) {
            return Err("Invalid or duplicate block ID.");
        }
        Ok(block)
    }

    fn target(&self, key: Key<'_>) -> Result<Block<'a>, &'static str> {
        let block = self.unique(key)?;
        if block.host.locked {
            return Err("Current block is locked.");
        }
        block.interface()?;
        Ok(block)
    }
}

// Port IDs are local to the inner sheet. Each validated port array maps
// those IDs to the ordered declaration. Compare the declaration and symbol
// mapping rather than requiring identical allocation history in both files.
fn compatible(a: &Interface, b: &Interface) -> bool {
    let source_matches = match (&a.source, &b.source) {
        (Source::Block { counts: left, .. }, Source::Block { counts: right, .. }) => left == right,
        (Source::Schematic { .. }, Source::Schematic { .. }) => true,
        _ => false,
    };
    source_matches
        && a.terminals == b.terminals
        && a.pins == b.pins
        && a.library == b.library
        && a.device == b.device
        && a.layout == b.layout
}

/// List the current sheet's blocks in drawing order.
#[must_use]
pub fn current(document: &Document) -> Vec<Row> {
    let index = Index::new(document);
    index
        .blocks
        .iter()
        .map(|block| block.row(index.target(block.key()).err(), false))
        .collect()
}

fn destination<'a>(
    targets: &Index<'a>,
    sources: &Index<'_>,
    source: Block<'_>,
) -> Result<Block<'a>, &'static str> {
    sources.unique(source.key())?;
    let interface = source.interface()?;
    let target = targets.target(source.key())?;
    if !compatible(target.interface()?, interface) {
        return Err("Incompatible terminal mapping or symbol.");
    }
    if source.body.same_contents(target.body) {
        return Err("Already identical.");
    }
    Ok(target)
}

/// List the selected file's blocks. Only strictly newer versions with two
/// known timestamps are preselected. An older version may be copied manually.
#[must_use]
pub fn compare(working: &Document, source: &Document) -> Vec<Row> {
    let targets = Index::new(working);
    let sources = Index::new(source);
    sources
        .blocks
        .iter()
        .map(|block| match destination(&targets, &sources, *block) {
            Ok(target) => {
                let newer = block
                    .body
                    .block_modified_ms
                    .zip(target.body.block_modified_ms)
                    .is_some_and(|(incoming, existing)| incoming > existing);
                block.row(None, newer)
            }
            Err(reason) => block.row(Some(reason), false),
        })
        .collect()
}

fn validate(document: &Document) -> Result<(), String> {
    if document.native_source().is_some() {
        return Err("Reconciliation requires a TIARA draft.".into());
    }
    document.validate_macro_interfaces()?;
    if !document.valid_virtual_labels()
        || !document.valid_text_appearances()
        || !crate::library_symbol::valid(document)
    {
        return Err("Invalid labels, text or package connections in schematic.".into());
    }
    Ok(())
}

/// Stage a batch of source instance IDs. The source remains read-only.
///
/// # Errors
/// A missing, duplicate or unsafe choice rejects the complete batch.
pub fn copy(working: &mut Document, source: &Document, ids: &[u32]) -> Result<(), String> {
    validate(working)?;
    validate(source)?;
    let mut pending = ids.iter().copied().collect::<BTreeSet<_>>();
    if pending.len() != ids.len() {
        return Err("A block was selected more than once.".into());
    }
    let targets = Index::new(working);
    let sources = Index::new(source);
    let mut replacements = Vec::with_capacity(ids.len());
    for block in &sources.blocks {
        if pending.remove(&block.host.id.number()) {
            let target = destination(&targets, &sources, *block)
                .map_err(|why| format!("{}: {why}", block.host.label))?;
            let mut body = block.body.clone();
            body.selection.clear();
            body.set_faults_enabled(target.body.faults_enabled());
            replacements.push((target.host.id, body));
        }
    }
    if !pending.is_empty() {
        return Err("The selected block is no longer available.".into());
    }
    working.macro_bodies.extend(replacements);
    Ok(())
}

/// Accept only staged body changes. A working copy cannot replace host
/// symbols, wires, the live selection or other top-level document data.
///
/// # Errors
/// Rejects an altered host, incompatible mapping or unavailable destination.
pub fn commit(sheet: &mut Sheet, working: &Document) -> Result<bool, String> {
    let mut candidate = sheet.document.clone();
    let ids = working
        .macro_bodies
        .iter()
        .filter_map(|(id, body)| {
            candidate
                .macro_body(*id)
                .is_none_or(|old| !body.same_contents(old))
                .then_some(id.number())
        })
        .collect::<Vec<_>>();
    copy(&mut candidate, working, &ids)?;
    if !candidate.same_contents(working) || candidate.kicad_project != working.kicad_project {
        return Err("The current circuit changed. Start reconciliation again.".into());
    }
    if ids.is_empty() {
        return Ok(false);
    }
    validate(&candidate)?;
    sheet.remember();
    sheet.document.macro_bodies = candidate.macro_bodies;
    Ok(true)
}

#[cfg(test)]
mod tests;
