use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::device_catalogue::{self, Entry, Identity, Kind, Symbol};
use crate::model_library::{self, Declaration, Declarations};
use crate::netlist::Net;
use crate::schematic_document::Part;

pub(super) struct Models {
    folders: Vec<PathBuf>,
    catalogues: BTreeMap<String, Vec<Entry>>,
    libraries: BTreeMap<PathBuf, Declarations>,
    used_libraries: BTreeMap<PathBuf, String>,
    model_origins: BTreeMap<String, PathBuf>,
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
        }
    }

    pub(super) fn card(
        &mut self,
        part: &Part,
        identity: &Identity,
        nets: &[Net],
        numbers: &BTreeMap<u32, String>,
        names: &mut BTreeSet<String>,
    ) -> Result<String, String> {
        let fail = |detail: &str| {
            format!(
                "{} (catalogue model {}): {detail}",
                part.label, identity.name
            )
        };
        let (library, declaration) = self.resolve(identity).map_err(|why| fail(&why))?;
        let (designator, terminals) = match (identity.kind, declaration) {
            (Kind::Subcircuit, Declaration::Subcircuit(formals)) => {
                ('X', subcircuit_pins(identity, formals).map_err(fail)?)
            }
            (Kind::Model, Declaration::Device(model)) => {
                primitive_pins(&identity.symbol, &model.kind).map_err(|why| fail(&why))?
            }
            _ => {
                return Err(fail(
                    "the catalogue kind disagrees with the SPICE declaration",
                ));
            }
        };
        let nodes = ordered_nodes(part, terminals, nets, numbers).map_err(|why| fail(&why))?;
        let name = super::native::reference(part, designator);
        let key = name.to_ascii_uppercase();
        if names.contains(&key) {
            return Err(fail(&format!("SPICE reference {name} is already in use")));
        }
        self.add_library(&library, &identity.name)
            .map_err(|why| fail(&why))?;
        names.insert(key);
        Ok(format!("{name} {} {}", nodes.join(" "), identity.name))
    }

    fn resolve(&mut self, identity: &Identity) -> Result<(PathBuf, &Declaration), String> {
        if matches!(
            identity.symbol,
            crate::device_catalogue::Symbol::Library { .. }
        ) {
            return Err("the imported library part has no verified SPICE binding".into());
        }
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
            let cards = model_library::declarations(&library)
                .map_err(|error| format!("could not read its installed SPICE library: {error}"))?;
            slot.insert(cards);
        }
        let declarations = self.libraries[&library].get(&identity.name.to_ascii_lowercase());
        match declarations.map(Vec::as_slice) {
            Some([declaration]) => Ok((library, declaration)),
            Some(_) => Err("its name has multiple declarations in the SPICE library".into()),
            None => Err("its name has no declaration in the SPICE library".into()),
        }
    }

    fn add_library(&mut self, library: &Path, model: &str) -> Result<(), String> {
        let key = model.to_ascii_lowercase();
        if !self.used_libraries.contains_key(library)
            && let Some((name, _)) = self.model_origins.iter().find(|(name, original)| {
                *original != library && self.libraries[library].contains_key(*name)
            })
        {
            return Err(format!("the SPICE libraries both define {name}"));
        }
        if self
            .used_libraries
            .keys()
            .any(|other| other != library && self.libraries[other].contains_key(&key))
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

    pub(super) fn prepend_includes(self, lines: &mut Vec<String>) {
        lines.splice(0..0, self.used_libraries.into_values());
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

fn primitive_pins(symbol: &Symbol, kind: &str) -> Result<(char, Vec<&'static str>), String> {
    if let Symbol::Drawn(shape) = symbol {
        let expected = match shape.as_str() {
            "D" | "NPN" | "PNP" | "NJF" | "PJF" => Some(shape.as_str()),
            "NMOSE" => Some("NMOS"),
            "PMOSE" => Some("PMOS"),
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
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
) -> Result<Vec<String>, String> {
    if terminals.len() != part.pins.len() {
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
