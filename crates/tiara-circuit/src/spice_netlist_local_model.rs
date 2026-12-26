//! Convert an explicitly selected definition to the same checked fields used
//! by inline devices. Only numeric data crosses the placement IPC boundary.
use super::{Binding, Family, Params, Symbol};
use std::collections::BTreeMap;
use std::fmt::Write;
use tiara_format_kicad_symbol::simulation::parameters;

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalModel {
    name: String,
    family: String,
    values: BTreeMap<String, f64>,
}

type Fields = Vec<(String, String)>;

fn active(symbol: &Symbol) -> Result<(&Fields, &[String]), String> {
    match symbol {
        Symbol::Library {
            fields,
            numbers,
            exclude_from_sim: false,
            ..
        } => Ok((fields, numbers)),
        _ => Err("Choose a library symbol enabled for simulation.".into()),
    }
}

fn assigned(fields: &Fields) -> &str {
    fields
        .iter()
        .find(|(k, _)| k == "Sim.Name")
        .map_or("", |(_, v)| v.trim())
}

impl LocalModel {
    /// Resolve a named model without reading paths embedded in the symbol.
    /// # Errors
    /// Reject ambiguous definitions, unsafe cards, or an incompatible pin map.
    pub fn select(symbol: &Symbol, bytes: &[u8], requested: &str) -> Result<Self, String> {
        let (fields, _) = active(symbol)?;
        let name = assigned(fields);
        let requested = requested.trim();
        let wanted = if requested.is_empty() {
            name
        } else {
            requested
        };
        let choice = Self::read(bytes, wanted)?;
        choice.fields(symbol)?;
        Ok(choice)
    }

    fn read(bytes: &[u8], wanted: &str) -> Result<Self, String> {
        let model = tiara_format_spice_library::models::select(bytes, wanted)?;
        let mut values = BTreeMap::new();
        for (key, raw) in model.assignments {
            let number = crate::spice_commands::library_number(&raw)?;
            if values.insert(key.clone(), number).is_some() {
                return Err(format!("Duplicate model parameter {key}"));
            }
        }
        Ok(Self {
            name: model.name,
            family: model.family,
            values,
        })
    }

    /// Apply to one placement. Recheck even if the UI previously selected it.
    /// # Errors
    /// Invalid or conflicting data leaves the original symbol intact.
    pub fn bind(&self, symbol: &mut Symbol) -> Result<(), String> {
        let replacement = self.fields(symbol)?;
        if let Symbol::Library { fields, .. } = symbol {
            *fields = replacement;
        }
        Ok(())
    }

    fn fields(&self, symbol: &Symbol) -> Result<Fields, String> {
        let (original, numbers) = active(symbol)?;
        let name = assigned(original);
        if self.name.is_empty()
            || self.name.len() > 256
            || !self
                .name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.+-".contains(&b))
            || (!name.is_empty() && !name.eq_ignore_ascii_case(&self.name))
        {
            return Err(format!(
                "Invalid or mismatched model name. Expected {name}."
            ));
        }
        if original
            .iter()
            .any(|(key, _)| key.starts_with("TIARA.Model."))
        {
            return Err("Reserved model provenance fields already present.".into());
        }
        let mut fields = original.clone();
        let mut seen = std::collections::BTreeSet::new();
        let mut combined = String::new();
        for (key, value) in &mut fields {
            if matches!(key.as_str(), "Sim.Library" | "Sim.Name" | "Sim.Params") {
                if !seen.insert(key.clone()) {
                    return Err(format!("Duplicate {key}"));
                }
                if key == "Sim.Params" {
                    combined.clone_from(value);
                }
                *key = format!("TIARA.Model.{}", &key[4..]);
            }
        }
        fields.push(("TIARA.Model.Selected".into(), self.name.clone()));
        let binding = Binding::from_fields(&fields, numbers)?;
        let family = Family::select(&binding)?;
        if family.model != self.family {
            return Err(format!(
                "Expected {} model, found {}.",
                family.model, self.family
            ));
        }
        binding.ordered(family.terminals)?;

        let overrides = parameters(&combined)?
            .into_keys()
            .collect::<std::collections::BTreeSet<_>>();
        self.append(&family, &overrides, &mut combined)?;
        family.cards(Params(parameters(&combined)?), &self.name)?;
        fields.push(("Sim.Params".into(), combined.trim().into()));
        Ok(fields)
    }

    fn append(
        &self,
        family: &Family,
        overrides: &std::collections::BTreeSet<String>,
        combined: &mut String,
    ) -> Result<(), String> {
        for (key, value) in &self.values {
            if key == "LEVEL" && value.to_bits() == 1.0_f64.to_bits() {
                continue;
            }
            if !value.is_finite() || !family.model_keys.split_ascii_whitespace().any(|k| k == key) {
                return Err(format!(
                    "Unsupported {} model parameter {key}={value}",
                    self.family
                ));
            }
            if !overrides.contains(&key.to_ascii_lowercase()) {
                let _ = write!(combined, " {key}={value:e}");
            }
        }
        Ok(())
    }

    /// Rebuild a subcircuit's local diode definition with an instance-private name.
    pub(in crate::spice_netlist) fn scoped_diode(
        text: &str,
        name: &str,
    ) -> Result<(String, String), String> {
        let chosen = Self::read(text.as_bytes(), "")?;
        if chosen.family != "D" {
            return Err(format!("Unsupported local model family {}.", chosen.family));
        }
        let family = Family::diode();
        let mut combined = String::new();
        chosen.append(&family, &std::collections::BTreeSet::new(), &mut combined)?;
        let (_, card) = family.cards(Params(parameters(&combined)?), name)?;
        Ok((chosen.name, card))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn diode() -> Symbol {
        Symbol::Library {
            unit: 1,
            subcircuit: None,
            drawing: None,
            fields: [
                ("Sim.Device", "D"),
                ("Sim.Name", "Example"),
                ("Sim.Library", "never-open.lib"),
                ("Sim.Pins", "A=K B=A"),
                ("Sim.Params", "rs=1M temp=24"),
            ]
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .to_vec(),
            numbers: vec!["A".into(), "B".into()],
            pin_names: vec!["K".into(), "A".into()],
            exclude_from_sim: false,
            include_in_bom: true,
            on_board: true,
        }
    }

    #[test]
    fn overrides_are_si_and_selected_file_values_use_spice_scales() -> Result<(), String> {
        let mut symbol = diode();
        let choice = LocalModel::select(
            &symbol,
            b".model other npn\n.model EXAMPLE d (level=1 is=2M rs=3k bv=1meg)",
            "",
        )?;
        choice.bind(&mut symbol)?;
        let (fields, numbers) = active(&symbol)?;
        assert!(fields.contains(&("TIARA.Model.Library".into(), "never-open.lib".into())));
        assert!(fields.contains(&("TIARA.Model.Params".into(), "rs=1M temp=24".into())));
        let binding = Binding::from_fields(fields, numbers)?;
        let device = super::super::element(&binding, Params(parameters(binding.params)?), 9)?;
        assert_eq!(device.pads, ["B", "A"]);
        assert_eq!(device.value, "TIARA_K9 TEMP=2.4e1");
        assert_eq!(
            device.model.ok_or("missing model")?.1,
            ".MODEL TIARA_K9 D (BV=1e6 IS=2e-3 RS=1e6)"
        );
        Ok(())
    }

    #[test]
    fn rejects_conflicts_and_rechecks_incoming_values() -> Result<(), String> {
        let mut symbol = diode();
        let before = symbol.clone();
        for card in [
            "other d",
            "Example NPN",
            "Example D LEVEL=2",
            "Example D RS=1 rs=2",
            "Example D RS={x}",
            "Example D RS=1k2",
            "Example D TEMP=42",
            "Example D FOO=1",
            "Example D IS=1e999",
        ] {
            assert!(
                LocalModel::select(&symbol, format!(".model {card}").as_bytes(), "").is_err(),
                "{card}"
            );
        }
        let mut choice = LocalModel::select(&symbol, b".model Example d", "")?;
        choice.values.insert("RS=2\n.include x".into(), 2.0);
        assert!(choice.bind(&mut symbol).is_err());
        assert_eq!(symbol, before);
        let Symbol::Library { fields, .. } = &mut symbol else {
            return Err("symbol".into());
        };
        fields.push(("Sim.Pins".into(), "A=K".into()));
        assert!(LocalModel::select(&symbol, b".model Example d", "").is_err());
        Ok(())
    }
}
