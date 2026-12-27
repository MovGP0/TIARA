//! `KiCad` simulation property syntax. Values remain data, never SPICE statements.
use std::collections::{BTreeMap, BTreeSet};
use tiara_formats::numeric_format::parse_scaled_decimal;

/// Legacy X instances list physical pins in call order. They do not refer
/// to terminal names, even if a subcircuit declares numeric terminals.
pub struct LegacySubcircuit<'a> {
    pub name: &'a str,
    sequence: Vec<&'a str>,
}

impl<'a> LegacySubcircuit<'a> {
    /// Validate a legacy assignment without opening the referenced file.
    /// # Errors
    /// Refuse mixed, disabled, ambiguous or incomplete bindings.
    pub fn read(
        fields: impl Iterator<Item = (&'a str, &'a str)>,
        physical: &BTreeSet<&str>,
    ) -> Result<Option<Self>, String> {
        let mut legacy = BTreeMap::new();
        let mut modern = false;
        for (key, value) in fields {
            modern |= key.starts_with("Sim.") && !value.is_empty();
            if key.starts_with("Spice_") && !value.is_empty() {
                if !matches!(
                    key,
                    "Spice_Primitive"
                        | "Spice_Model"
                        | "Spice_Node_Sequence"
                        | "Spice_Netlist_Enabled"
                        | "Spice_Lib_File"
                ) {
                    return Err(format!("Unsupported legacy simulation field {key}"));
                }
                if legacy.insert(key, value.trim()).is_some() {
                    return Err(format!("Duplicate simulation field {key}"));
                }
            }
        }
        if legacy.is_empty() {
            return Ok(None);
        }
        if modern {
            return Err("Cannot mix Sim.* and Spice_* assignments.".into());
        }
        let field = |key| legacy.get(key).copied().unwrap_or_default();
        if !field("Spice_Primitive").eq_ignore_ascii_case("X") {
            return Err("Only explicit X subcircuits support legacy Spice_* assignments.".into());
        }
        if let Some(enabled) = legacy.get("Spice_Netlist_Enabled")
            && !matches!(
                enabled.to_ascii_lowercase().as_str(),
                "y" | "yes" | "true" | "1"
            )
        {
            return Err("Legacy SPICE assignment is not enabled.".into());
        }
        let name = field("Spice_Model");
        if name.is_empty() || name.contains(char::is_whitespace) {
            return Err("Spice_Model must specify one subcircuit name.".into());
        }
        let sequence: Vec<_> = field("Spice_Node_Sequence")
            .split(['{', '}', ':', ',', ';', ' ', '\t'])
            .filter(|pin| !pin.is_empty())
            .collect();
        if sequence.is_empty()
            || sequence.len() != physical.len()
            || &sequence.iter().copied().collect::<BTreeSet<_>>() != physical
        {
            return Err("Spice_Node_Sequence must list every physical pad exactly once.".into());
        }
        Ok(Some(Self { name, sequence }))
    }

    /// # Errors
    /// Reject mismatched interfaces, including explicit optional overrides.
    pub fn pads(&self, terminals: &[String]) -> Result<Vec<&'a str>, String> {
        if self.sequence.len() != terminals.len() {
            return Err("Spice_Node_Sequence must match the required subcircuit terminals.".into());
        }
        Ok(self.sequence.clone())
    }
}

/// Index physical pad numbers by case-insensitive model terminal.
/// # Errors
/// Reject malformed assignments, absent pads and ambiguous connections.
pub fn assignments<'a>(
    pins: &'a str,
    numbers: &BTreeSet<&str>,
) -> Result<BTreeMap<String, &'a str>, String> {
    let mut used = BTreeSet::new();
    let mut map = BTreeMap::new();
    for pair in pins.split_whitespace() {
        let (pin, terminal) = pair
            .split_once('=')
            .ok_or("Expected Sim.Pins assignments such as 1=IN 2=OUT.")?;
        if pin.is_empty() || terminal.is_empty() || terminal.contains('=') || !numbers.contains(pin)
        {
            return Err(format!("Invalid symbol pin assignment {pair}."));
        }
        if !used.insert(pin) || map.insert(terminal.to_ascii_lowercase(), pin).is_some() {
            return Err(format!("Duplicate pin or terminal assignment {pair}."));
        }
    }
    Ok(map)
}

/// Resolve a subcircuit's required terminals in declaration order. A terminal
/// name (including a numeric one) takes priority over a one-based position.
/// # Errors
/// Reject optional overrides, missing pads and two keys for the same position.
pub fn subcircuit_pads<'a>(
    pads: &BTreeMap<String, &'a str>,
    terminals: &[String],
    optional: &[(String, String)],
) -> Result<Vec<&'a str>, String> {
    let mut names = BTreeMap::new();
    for (index, name) in terminals.iter().enumerate() {
        if names.insert(name.to_ascii_lowercase(), index).is_some() {
            return Err(format!("Duplicate subcircuit terminal {name}."));
        }
    }
    for (name, _) in optional {
        if pads.contains_key(&name.to_ascii_lowercase()) {
            return Err(format!(
                "Optional terminal {name} uses its declared default. Explicit overrides are unsupported."
            ));
        }
    }
    let mut ordered = vec![None; terminals.len()];
    for (key, &pad) in pads {
        let index = names.get(key).copied().or_else(|| {
            let position = key.parse::<usize>().ok()?;
            (key == &position.to_string())
                .then_some(position)?
                .checked_sub(1)
        });
        let Some(index) = index.filter(|&i| i < ordered.len()) else {
            return Err(format!("Unknown subcircuit terminal {key}."));
        };
        if ordered[index].replace(pad).is_some() {
            return Err(format!(
                "Duplicate assignment to terminal {}.",
                terminals[index]
            ));
        }
    }
    ordered
        .into_iter()
        .zip(terminals)
        .map(|(pin, name)| pin.ok_or_else(|| format!("No symbol pin assigned to terminal {name}.")))
        .collect()
}

/// Read scalar or quoted Sim.Params values, including PWL time/value lists.
/// # Errors
/// Reject missing, duplicate or malformed parameters.
pub fn parameters(mut text: &str) -> Result<BTreeMap<String, &str>, String> {
    let mut result = BTreeMap::new();
    let invalid = "Invalid Sim.Params assignment";
    loop {
        text = text.trim_start();
        if text.is_empty() {
            return Ok(result);
        }
        let (name, rest) = text.split_once('=').ok_or(invalid)?;
        let name = name.trim_end().to_ascii_lowercase();
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            return Err(invalid.into());
        }
        let rest = rest.trim_start();
        let (value, tail) = if let Some(quoted) = rest.strip_prefix('"') {
            quoted.split_once('"').ok_or(invalid)?
        } else {
            rest.split_at(rest.find(char::is_whitespace).unwrap_or(rest.len()))
        };
        if value.is_empty()
            || value.contains(['=', '"'])
            || !(tail.is_empty() || tail.starts_with(char::is_whitespace))
        {
            return Err(invalid.into());
        }
        if result.insert(name.clone(), value).is_some() {
            return Err(format!("Duplicate Sim.Params parameter {name}"));
        }
        text = tail;
    }
}

const fn power(prefix: char) -> Option<i8> {
    Some(match prefix {
        'a' => -18,
        'f' => -15,
        'p' => -12,
        'n' => -9,
        'u' | 'µ' | 'μ' => -6,
        'm' => -3,
        'R' => 0,
        'k' | 'K' => 3,
        'M' => 6,
        'G' => 9,
        'T' => 12,
        'P' => 15,
        'E' => 18,
        _ => return None,
    })
}

fn scaled(text: &str, scale: i8) -> Option<f64> {
    let number = parse_scaled_decimal(text, scale)?;
    let mantissa = text.split(['e', 'E']).next()?;
    (number.is_finite()
        && (number != 0.0 || !mantissa.contains(['1', '2', '3', '4', '5', '6', '7', '8', '9'])))
    .then_some(number)
}

/// Numeric gain in a raw E or G symbol. `KiCad` exports `M` as `Meg`. Reject
/// embedded multipliers here because the raw card can pass through unchanged.
#[must_use]
pub fn gain(value: &str) -> Option<f64> {
    let value = value.trim();
    if let Some((base, suffix)) = value.split_at_checked(value.len().saturating_sub(3))
        && suffix.eq_ignore_ascii_case("meg")
    {
        return scaled(base, 6);
    }
    if let Some(n) = scaled(value, 0) {
        return Some(n);
    }
    let (at, last) = value.char_indices().next_back()?;
    if last == 'R' {
        return None;
    }
    scaled(value[..at].trim_end(), power(last)?)
}

/// Parse `KiCad` SI or RKM values with an optional matching unit, keeping
/// milli and mega distinct before the value reaches a SPICE reader.
#[must_use]
pub fn number(input: &str, unit: &str) -> Option<f64> {
    let text = input.trim();
    if unit != "Ω" && text.contains('R') {
        return None;
    }
    let text = text.strip_suffix(unit).unwrap_or(text).trim_end();
    if let Some(value) = scaled(text, 0) {
        return Some(value);
    }
    let (at, last) = text.char_indices().next_back()?;
    if let Some(prefix) = power(last) {
        return scaled(text[..at].trim_end(), prefix);
    }
    let at = text.find(|c| power(c).is_some() && c != 'E')?;
    let (whole, rest) = text.split_at(at);
    let mut chars = rest.chars();
    let prefix = power(chars.next()?)?;
    let fraction = chars.as_str();
    if !whole
        .trim_start_matches(['+', '-'])
        .bytes()
        .all(|c| c.is_ascii_digit())
        || !fraction.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    scaled(&format!("{whole}.{fraction}"), prefix)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_sequence_is_positional_and_never_guessed() -> Result<(), String> {
        let physical = BTreeSet::from(["1", "2", "3"]);
        let fields = [
            ("Spice_Primitive", "X"),
            ("Spice_Model", "Divider"),
            ("Spice_Node_Sequence", "{2:1, 3}"),
        ];
        let binding = LegacySubcircuit::read(fields.into_iter(), &physical)?.ok_or("missing")?;
        assert_eq!(
            binding.pads(&["3".into(), "1".into(), "2".into()])?,
            ["2", "1", "3"]
        );
        assert!(binding.pads(&["1".into(), "2".into()]).is_err());
        for extra in [
            ("Spice_Primitive", "X"),
            ("Sim.Device", "SUBCKT"),
            ("Spice_Netlist_Enabled", "N"),
            ("Spice_Unknown", "1"),
        ] {
            assert!(LegacySubcircuit::read(fields.into_iter().chain([extra]), &physical).is_err());
        }
        for bad in ["", "2 1", "1 1 3", "2 1 4", "1 2 3 3"] {
            let mut input = fields;
            input[2].1 = bad;
            assert!(LegacySubcircuit::read(input.into_iter(), &physical).is_err());
        }
        Ok(())
    }
    #[test]
    fn subcircuit_names_win_over_positions_and_collisions_are_refused() -> Result<(), String> {
        let physical = BTreeSet::from(["1", "2", "3"]);
        let map = |names: [&str; 3], pins: &'static str| {
            subcircuit_pads(
                &assignments(pins, &physical)?,
                &names.map(str::to_owned),
                &[],
            )
        };
        assert_eq!(map(["p", "n", "out"], "1=2 2=P 3=out")?, ["2", "1", "3"]);
        assert_eq!(map(["2", "1", "3"], "1=1 2=2 3=3")?, ["2", "1", "3"]);
        assert_eq!(map(["x", "y", "z"], "1=2 2=3 3=1")?, ["3", "1", "2"]);
        assert!(map(["2", "A", "B"], "1=1 2=2 3=3").is_err());
        for bad in [
            "1=0 2=2 3=3",
            "1=p 2=1 3=out",
            "1=01 2=2 3=3",
            "1=4 2=2 3=3",
        ] {
            assert!(map(["p", "n", "out"], bad).is_err());
        }
        Ok(())
    }

    #[test]
    fn prefixes_and_embedded_decimal_points() {
        for (text, unit, expected) in [
            ("4k7", "Ω", 4700.0),
            ("R47", "Ω", 0.47),
            ("10R", "Ω", 10.0),
            ("1MΩ", "Ω", 1e6),
            ("1m", "", 1e-3),
            ("3e-4k", "", 0.3),
            ("1P", "", 1e15),
            ("1p", "", 1e-12),
            ("1E-2", "", 0.01),
            ("-2µ2F", "F", -2.2e-6),
            ("1.5 mA", "A", 0.0015),
        ] {
            assert_eq!(number(text, unit), Some(expected), "{text}");
        }
        for text in [
            "", "NaN", "infinity", "2V", "4m7k", "1e-500", "1e309", "1\n.end", "2+3", "2.3k5",
        ] {
            assert_eq!(number(text, "Ω"), None, "{text}");
        }
    }
    #[test]
    fn quoted_values_and_repeated_parameters() -> Result<(), String> {
        let params = parameters(r#"pwL="0 1 1m -2" ac = 5"#)?;
        assert_eq!(params["pwl"], "0 1 1m -2");
        assert_eq!(params["ac"], "5");
        for bad in [
            "pwl=\"1 2",
            "ac=2 AC=3",
            "ac=",
            "a=b=c",
            "r=2 .end",
            "r=\"2\"foo=1",
        ] {
            assert!(parameters(bad).is_err(), "{bad}");
        }
        Ok(())
    }
}
