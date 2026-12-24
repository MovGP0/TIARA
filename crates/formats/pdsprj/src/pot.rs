//! Linear potentiometer parameters. The saved STATE is a model-specific
//! integer. It does not specify a resistance fraction in the project.
use crate::Component;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LinearPot<'a> {
    pub resistance: &'a str,
    pub state: &'a str,
    pub package: &'a str,
}

impl Component {
    /// Read the inline declaration used by the 3059Y in version 830.
    /// No model files or paths are resolved.
    #[must_use]
    pub fn linear_pot(&self) -> Option<LinearPot<'_>> {
        if self.device != "3059Y-1-103LF"
            || self.subcircuit.text != self.device
            || self.property_block.is_some()
            || self.pins.len() != 3
            || !["1", "2", "3"].iter().all(|&name| {
                self.pins.iter().any(|pin| {
                    pin.name.as_deref() == Some(name)
                        && pin
                            .number
                            .as_deref()
                            .is_none_or(|n| n.is_empty() || n == name)
                })
            })
        {
            return None;
        }
        parse(&self.properties.text, &self.value.text)
    }
}

fn parse<'a>(block: &'a str, resistance: &'a str) -> Option<LinearPot<'a>> {
    let (mut model, mut state, mut package) = (None, None, None);
    for line in block.strip_suffix('\n')?.split('\n') {
        let (key, value) = line.strip_prefix('{')?.strip_suffix('}')?.split_once('=')?;
        let slot = match key {
            "MODFILE" => &mut model,
            "STATE" => &mut state,
            "PACKAGE" => &mut package,
            _ => return None,
        };
        if slot.replace(value).is_some() {
            return None;
        }
    }
    let state = state?;
    let package = package?;
    if model? != "POT_LIN"
        || package != "PRE-MT1.25"
        || state.parse::<u32>().ok()?.to_string() != state
        || !crate::records::is_resistance(resistance)
    {
        return None;
    }
    Some(LinearPot {
        resistance,
        state,
        package,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const BLOCK: &str = "{MODFILE=POT_LIN}\n{STATE=5}\n{PACKAGE=PRE-MT1.25}\n";

    #[test]
    fn exact_inline_declaration_preserves_raw_state_and_value() {
        for resistance in ["3k", "50K", "10K", "4.7k"] {
            let pot = parse(BLOCK, resistance).unwrap();
            assert_eq!(pot.resistance, resistance);
            assert_eq!(pot.state, "5");
            assert_eq!(pot.package, "PRE-MT1.25");
        }
        assert_eq!(
            parse(
                "{STATE=12}\n{PACKAGE=PRE-MT1.25}\n{MODFILE=POT_LIN}\n",
                "3k"
            )
            .unwrap()
            .state,
            "12"
        );
    }

    #[test]
    fn substitutions_and_other_models_are_not_potentiometers() {
        for bad in [
            "", "0", "NaN", "-10K", "5Kohm", "1k2", "{RV}", "0.1.3", "1KK",
        ] {
            assert!(parse(BLOCK, bad).is_none());
        }
        for state in ["-1", "+1", "01", "5.0", "", "4294967296", "%V%"] {
            assert!(parse(&BLOCK.replace("STATE=5", &format!("STATE={state}")), "10K").is_none());
        }
        for bad in [
            BLOCK.replace("POT_LIN", "POT_LOG"),
            BLOCK.replace("POT_LIN", "../POT_LIN"),
            BLOCK.replace("PRE-MT1.25", "user.dll"),
            BLOCK.replace("{STATE=5}\n", ""),
            format!("{BLOCK}{{STATE=5}}\n"),
            format!("{BLOCK}{{MODDLL=READOUT}}\n"),
        ] {
            assert!(parse(&bad, "10K").is_none());
        }
    }
}
