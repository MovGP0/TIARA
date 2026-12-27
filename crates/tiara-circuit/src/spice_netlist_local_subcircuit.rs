//! Snapshot one explicitly chosen subcircuit and its local dependencies.
//! The existing macro compiler validates the snapshot on every expansion.
use super::{BTreeMap, BTreeSet, Binding, Net, Part, Symbol, node};
use crate::spice_netlist::macros;
use tiara_format_kicad_symbol::simulation::parameters;
use tiara_format_spice_library::{body, selection};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalSubcircuit {
    name: String,
    definition: String,
}

impl LocalSubcircuit {
    /// Import just the named definition and the subcircuits that it calls.
    /// # Errors
    /// Refuses missing, ambiguous or non-self-contained dependencies.
    pub fn select(symbol: &Symbol, bytes: &[u8], requested: &str) -> Result<Self, String> {
        if bytes.len() > tiara_format_spice_library::MAX_BYTES {
            return Err("SPICE library exceeds 8 MiB.".into());
        }
        let source = std::str::from_utf8(bytes).map_err(|why| why.to_string())?;
        let name = requested.trim();
        if name.is_empty() {
            return Err("Specify the subcircuit name.".into());
        }
        let cards = selection::select([source], [name])
            .map_err(|why| why.to_string())?
            .ok_or(
                "Select a self-contained library without includes or unsupported dependencies.",
            )?;
        let choice = Self {
            name: name.into(),
            definition: cards.join("\n"),
        };
        choice.validate(symbol)?;
        Ok(choice)
    }

    /// Check the model again before attaching it to a single placement.
    /// # Errors
    /// Reject mismatched symbols and unsupported statements.
    pub fn bind(self, symbol: &mut Symbol) -> Result<(), String> {
        self.validate(symbol)?;
        if let Symbol::Library { subcircuit, .. } = symbol {
            *subcircuit = Some(Box::new(self));
        }
        Ok(())
    }

    fn validate(&self, symbol: &Symbol) -> Result<(), String> {
        let Symbol::Library {
            fields,
            numbers,
            exclude_from_sim: false,
            ..
        } = symbol
        else {
            return Err("Choose an active library symbol.".into());
        };
        let binding = Binding::from_fields(fields, numbers)?;
        let mut next = 0;
        self.compile(&binding, 0, &mut BTreeSet::new(), |_| {
            next += 1;
            Ok(next.to_string())
        })
        .map(drop)
    }

    fn compile(
        &self,
        binding: &Binding<'_>,
        id: u32,
        names: &mut BTreeSet<String>,
        mut resolve: impl FnMut(&str) -> Result<String, String>,
    ) -> Result<Vec<String>, String> {
        if binding.device != "SUBCKT"
            || !binding.kind.is_empty()
            || (!binding.name.is_empty() && !binding.name.eq_ignore_ascii_case(&self.name))
        {
            return Err(
                "The selected definition does not match the symbol's SPICE assignment.".into(),
            );
        }
        let body = body::select(&self.definition, &self.name).map_err(|why| why.to_string())?;
        let signature = &body.root().signature;
        let pads = if let Some(legacy) = &binding.legacy {
            legacy.pads(&signature.terminals)?
        } else {
            tiara_format_kicad_symbol::simulation::subcircuit_pads(
                &binding.pads,
                &signature.terminals,
                &signature.optional_terminals,
            )?
        };
        let nodes = pads
            .into_iter()
            .map(&mut resolve)
            .collect::<Result<Vec<_>, _>>()?;
        let mut overrides = BTreeMap::new();
        for (key, value) in parameters(binding.params)? {
            overrides.insert(key.to_ascii_uppercase(), super::scalar(&key, value, "")?);
        }
        macros::compile_with_overrides(&body, id, nodes, overrides, names)
    }

    pub(in crate::spice_netlist) fn cards(
        &self,
        part: &Part,
        nets: &[Net],
        numbers: &BTreeMap<u32, String>,
        names: &mut BTreeSet<String>,
    ) -> Result<Vec<String>, String> {
        self.compile(&Binding::read(part)?, part.id.number(), names, |pad| {
            node(part, pad, nets, numbers).map(str::to_owned)
        })
    }
}
