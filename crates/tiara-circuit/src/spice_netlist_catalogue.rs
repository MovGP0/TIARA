use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::device_catalogue::{self, Entry, Identity, Kind, Symbol};
use crate::model_library::{self, Declaration, Declarations};
use crate::netlist::Net;
use crate::schematic_document::Part;

struct Library {
    declarations: Declarations,
    source: String,
}

/// Run-only cards from the same library snapshot used for pin binding.
/// Keep vendor data out of exported decks and debug output.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct CatalogueBindings(Option<Arc<Selection>>);

#[derive(PartialEq, Eq)]
struct Selection {
    includes: Vec<String>,
    cards: Result<Vec<String>, String>,
}

impl std::fmt::Debug for CatalogueBindings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CatalogueBindings")
            .field("includes", &self.0.as_ref().map(|s| &s.includes))
            .finish_non_exhaustive()
    }
}

impl super::Netlist {
    /// Compile against a specified installation's catalogue and the migrated
    /// user catalogue. The installation overrides `TIARA_TINA_HOME` for this
    /// request alone. Inspect `wanting` for unresolved models before solving.
    #[must_use]
    pub fn with_catalogue(
        document: &crate::schematic_document::Document,
        title: &str,
        installation: &Path,
    ) -> Self {
        super::compile(
            document,
            title,
            None,
            None,
            None,
            super::CompileOptions {
                installation: Some(installation),
                ..Default::default()
            },
        )
    }

    /// Render a temporary external simulation request. Only replace the
    /// compiler's own include prefix, never a user-supplied include.
    ///
    /// # Errors
    /// Reports an invalid dependency of a selected catalogue model.
    pub fn simulator_text(&self) -> Result<String, String> {
        let Some(selection) = &self.catalogue.0 else {
            return Ok(self.to_text());
        };
        let Some(rest) = self.lines.strip_prefix(selection.includes.as_slice()) else {
            return Ok(self.to_text());
        };
        let cards = selection.cards.as_ref().map_err(Clone::clone)?;
        Ok(super::file::deck_with_lines(self, cards, rest).render())
    }
}

pub(super) struct Models {
    folders: Vec<PathBuf>,
    catalogues: BTreeMap<String, Vec<Entry>>,
    libraries: BTreeMap<PathBuf, Library>,
    used_libraries: BTreeMap<PathBuf, String>,
    model_origins: BTreeMap<String, PathBuf>,
    inline: BTreeMap<String, String>,
}

impl Models {
    pub(super) fn at(installation: Option<&Path>, user_catalogue: Option<&Path>) -> Self {
        let configured = std::env::var_os("TIARA_TINA_HOME").map(PathBuf::from);
        let user_folder =
            user_catalogue.map_or_else(device_catalogue::migrated_spice_folder, Path::to_path_buf);
        let folders = installation
            .or(configured.as_deref())
            .map(device_catalogue::folder_in)
            .into_iter()
            .chain(user_folder.is_dir().then_some(user_folder))
            .collect();
        Self {
            folders,
            catalogues: BTreeMap::new(),
            libraries: BTreeMap::new(),
            used_libraries: BTreeMap::new(),
            model_origins: BTreeMap::new(),
            inline: BTreeMap::new(),
        }
    }

    pub(super) fn cards(
        &mut self,
        part: &Part,
        identity: &Identity,
        nets: &[Net],
        numbers: &BTreeMap<u32, String>,
        names: &mut BTreeSet<String>,
    ) -> Result<Vec<String>, String> {
        let fail = |detail: &str| {
            format!(
                "{} (catalogue model {}): {detail}",
                part.label, identity.name
            )
        };
        if let Symbol::Library { subcircuit, .. } = &identity.symbol {
            if let Some(selected) = subcircuit {
                return selected
                    .cards(part, nets, numbers, names)
                    .map_err(|why| fail(&why));
            }
            let card =
                super::library::card(part, nets, numbers, names).map_err(|why| fail(&why))?;
            if let Some((name, declaration)) = card.model {
                let key = name.to_ascii_lowercase();
                if self.inline.contains_key(&key)
                    || self
                        .used_libraries
                        .keys()
                        .any(|lib| self.libraries[lib].declarations.contains_key(&key))
                {
                    return Err(fail(&format!("Duplicate SPICE model {name}")));
                }
                self.inline.insert(key, declaration);
            }
            return Ok(vec![card.line]);
        }
        let (library, declaration) = self.resolve(identity).map_err(|why| fail(&why))?;
        let (designator, terminals) = match (identity.kind, declaration) {
            (Kind::Subcircuit, Declaration::Subcircuit(formals)) => {
                ('X', subcircuit_pins(identity, formals).map_err(fail)?)
            }
            (Kind::Model, Declaration::Device(model)) => {
                primitive_pins(identity, &model.kind).map_err(|why| fail(&why))?
            }
            _ => {
                return Err(fail(
                    "the catalogue kind disagrees with the SPICE declaration",
                ));
            }
        };
        let source_bulk = designator == 'M' && part.pins.len() == 3;
        if source_bulk {
            check_source_bulk(identity).map_err(fail)?;
        }
        let nodes =
            ordered_nodes(part, terminals, source_bulk, nets, numbers).map_err(|why| fail(&why))?;
        let name = super::native::reference(part, designator);
        let key = name.to_ascii_uppercase();
        if names.contains(&key) {
            return Err(fail(&format!("SPICE reference {name} is already in use")));
        }
        self.add_library(&library, &identity.name)
            .map_err(|why| fail(&why))?;
        names.insert(key);
        Ok(vec![format!(
            "{name} {} {}",
            nodes.join(" "),
            identity.name
        )])
    }

    fn resolve(&mut self, identity: &Identity) -> Result<(PathBuf, &Declaration), String> {
        if !matches!(identity.kind, Kind::Subcircuit | Kind::Model) {
            return Err("this catalogue entry is not an analogue SPICE model".into());
        }
        if self.folders.is_empty() {
            return Err("the TINA model catalogue is unavailable".into());
        }
        let filename = &identity.catalogue;
        if filename.contains(['/', '\\', ':'])
            || !Path::new(filename)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("tld"))
        {
            return Err("the saved catalogue filename is invalid".into());
        }
        let entries = self
            .catalogues
            .entry(filename.to_ascii_lowercase())
            .or_insert_with(|| {
                self.folders
                    .iter()
                    .filter_map(|folder| device_catalogue::find_catalogue_file(folder, filename))
                    .flat_map(|path| device_catalogue::read_file(&path))
                    .collect()
            });
        let mut matches = entries
            .iter()
            .filter(|entry| entry.matches_identity(identity));
        let entry = matches
            .next()
            .ok_or_else(|| format!("the saved entry was not found in {filename}"))?;
        if matches.any(|candidate| candidate.source == entry.source) {
            return Err(format!("the saved entry is ambiguous in {filename}"));
        }
        let library = entry
            .source
            .parent()
            .and_then(|folder| model_library::library_for(folder, &entry.source))
            .ok_or_else(|| format!("the SPICE library beside {filename} was not found"))?;
        if let std::collections::btree_map::Entry::Vacant(slot) =
            self.libraries.entry(library.clone())
        {
            if model_library::is_encrypted(&library) {
                return Err("its installed SPICE library is encrypted".into());
            }
            let bytes = std::fs::read(&library)
                .map_err(|error| format!("could not read its installed SPICE library: {error}"))?;
            let source = device_catalogue::decode(&bytes);
            slot.insert(Library {
                declarations: model_library::declarations_from(&source),
                source,
            });
        }
        let declarations = self.libraries[&library]
            .declarations
            .get(&identity.name.to_ascii_lowercase());
        match declarations.map(Vec::as_slice) {
            Some([declaration]) => Ok((library, declaration)),
            Some(_) => Err("its name has multiple declarations in the SPICE library".into()),
            None => Err("its name has no declaration in the SPICE library".into()),
        }
    }

    fn add_library(&mut self, library: &Path, model: &str) -> Result<(), String> {
        let key = model.to_ascii_lowercase();
        if let Some(name) = self
            .inline
            .keys()
            .find(|k| self.libraries[library].declarations.contains_key(*k))
        {
            return Err(format!("Duplicate SPICE model {name}"));
        }
        if !self.used_libraries.contains_key(library)
            && let Some((name, _)) = self.model_origins.iter().find(|(name, original)| {
                *original != library && self.libraries[library].declarations.contains_key(*name)
            })
        {
            return Err(format!("the SPICE libraries both define {name}"));
        }
        if self
            .used_libraries
            .keys()
            .any(|other| other != library && self.libraries[other].declarations.contains_key(&key))
        {
            return Err(format!("the SPICE libraries both define {model}"));
        }
        if !self.used_libraries.contains_key(library) {
            let include = model_library::include_library(library)
                .ok_or("its model library path cannot be represented in SPICE")?;
            self.used_libraries.insert(library.to_path_buf(), include);
        }
        self.model_origins.insert(key, library.to_path_buf());
        Ok(())
    }

    pub(super) fn prepend_includes(self, lines: &mut Vec<String>) -> CatalogueBindings {
        lines.extend(self.inline.into_values());
        if self.used_libraries.is_empty() {
            return CatalogueBindings::default();
        }
        let selection = tiara_format_spice_library::selection::select(
            self.used_libraries
                .keys()
                .map(|path| self.libraries[path].source.as_str()),
            self.model_origins.keys().map(String::as_str),
        )
        .map_err(|error| error.to_string())
        .transpose();
        let includes: Vec<_> = self.used_libraries.into_values().collect();
        lines.splice(0..0, includes.iter().cloned());
        CatalogueBindings(selection.map(|cards| Arc::new(Selection { includes, cards })))
    }
}

fn subcircuit_pins<'a>(
    identity: &'a Identity,
    formals: &'a [String],
) -> Result<Vec<&'a str>, &'static str> {
    let pins = &identity.model_pins;
    if pins.is_empty() || pins.len() != formals.len() {
        return Err("the catalogue terminal count disagrees with the .SUBCKT declaration");
    }
    let names = |pins: &[String]| {
        pins.iter()
            .map(|name| name.to_ascii_lowercase())
            .collect::<BTreeSet<_>>()
    };
    let catalogue = names(pins);
    let declared = names(formals);
    if catalogue.len() != pins.len() || declared.len() != formals.len() {
        return Err("its model terminal names are ambiguous");
    }
    // When the declaration names the same pins, follow its order. Libraries
    // also use positional aliases, such as numeric formals for named pins.
    let order = if catalogue == declared { formals } else { pins };
    Ok(order.iter().map(String::as_str).collect())
}

// TI's TINA-TI MOSFET reference, fig. 1.2.98 (p. 24), distinguishes the
// three-terminal enhancement symbols from those with an independent B.
// https://e2e.ti.com/cfs-file/__key/communityserver-blogs-components-weblogfiles/00-00-00-09-74/TINA_2D00_TI_5F00_OPA_5F00_1p2p2_5F004A530E5C534F207D505B2800_MOSFET_2900_.pdf#page=24
// TI SLUM246's NMOSE drawing joins the body to S. The native Relaxation
// Oscillator Noise example also repeats S on its embedded NMOS card.
// This is a symbol convention, not a claim about a part's physical package.
fn check_source_bulk(identity: &Identity) -> Result<(), &'static str> {
    if !matches!(&identity.symbol, Symbol::Drawn(name) if matches!(name.as_str(), "NMOSE" | "PMOSE"))
    {
        return Err("this three-pin MOSFET symbol has no verified bulk connection");
    }
    let declared = &identity.model_pins;
    if !declared.is_empty()
        && (declared.len() != 3
            || !["D", "G", "S"]
                .iter()
                .all(|role| declared.iter().any(|name| name.eq_ignore_ascii_case(role))))
    {
        return Err("the catalogue terminals disagree with the three-pin MOSFET symbol");
    }
    Ok(())
}

fn primitive_pins(identity: &Identity, kind: &str) -> Result<(char, Vec<&'static str>), String> {
    if let Symbol::Drawn(shape) = &identity.symbol {
        let expected = match shape.as_str() {
            "D" | "NPN" | "PNP" | "NJF" | "PJF" => Some(shape.as_str()),
            "NMOSE" | "NMOSEnh 4" | "NMOS_Enh_4" => Some("NMOS"),
            "PMOSE" | "PMOSEnh 4" | "PMOS_Enh_4" => Some("PMOS"),
            _ => None,
        };
        if let Some(expected) = expected
            && expected != kind
        {
            return Err(format!(
                "the {expected} symbol disagrees with the {kind} model"
            ));
        }
    }
    let group = identity.category.split('|').next().unwrap_or_default();
    if let Some(expected) = ["NMOS", "PMOS"]
        .iter()
        .find(|name| group.eq_ignore_ascii_case(name))
        && *expected != kind
    {
        return Err(format!(
            "the {expected} catalogue category disagrees with the {kind} model"
        ));
    }
    let (designator, pins): (_, &[&str]) = match kind {
        "D" => ('D', &["A", "C"]),
        "NPN" | "PNP" => ('Q', &["C", "B", "E"]),
        "NJF" | "PJF" => ('J', &["D", "G", "S"]),
        "NMOS" | "PMOS" => ('M', &["D", "G", "S", "B"]),
        _ => {
            return Err(format!(
                "the SPICE model type {kind} has no verified terminal mapping"
            ));
        }
    };
    Ok((designator, pins.to_vec()))
}

fn ordered_nodes(
    part: &Part,
    terminals: Vec<&str>,
    source_bulk: bool,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
) -> Result<Vec<String>, String> {
    if terminals.len() != part.pins.len() + usize::from(source_bulk) {
        return Err(format!(
            "the model needs pins {} and the placed symbol has {} pins",
            terminals.join(", "),
            part.pins.len()
        ));
    }
    let pin_places = part.pin_places();
    terminals
        .into_iter()
        .map(|terminal| {
            let terminal = if source_bulk && terminal == "B" {
                "S"
            } else {
                terminal
            };
            let mut found = pin_places
                .iter()
                .copied()
                .filter(|(name, _)| name.eq_ignore_ascii_case(terminal));
            let (pin, at) = found
                .next()
                .ok_or_else(|| format!("model terminal {terminal} is missing from its symbol"))?;
            if found.next().is_some() {
                return Err(format!(
                    "model terminal {terminal} is ambiguous on its symbol"
                ));
            }
            nets.iter()
                .find(|net| !net.is_a_bus && net.holds_pin(at, part.id, pin))
                .and_then(|net| numbers.get(&net.number).cloned())
                .ok_or_else(|| format!("model terminal {terminal} is unconnected"))
        })
        .collect()
}

#[cfg(test)]
#[path = "spice_netlist_catalogue_tests.rs"]
mod tests;
