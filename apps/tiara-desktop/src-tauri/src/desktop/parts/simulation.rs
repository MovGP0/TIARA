//! Verify an explicit pin map against a local subcircuit interface.
//! This does not evaluate expressions, load includes or run any SPICE statements.
use std::collections::{BTreeMap, BTreeSet};
use tiara_format_ports::Import;
use tiara_format_spice_library::Subcircuits;
use tiara_parts::Component;

#[derive(Debug, serde::Serialize)]
pub struct Mapping {
    name: String,
    /// In declaration order, with the original spelling of each terminal.
    terminals: Vec<(String, String)>,
    defaults: String,
}

pub(super) fn check(component: &Component, bytes: &[u8]) -> Result<Mapping, String> {
    let sim = component
        .simulation
        .as_ref()
        .ok_or("Missing simulation assignment.")?;
    if sim.model.is_empty() || sim.pins.is_empty() {
        return Err("Supply a model name and explicit pin-to-terminal assignments.".into());
    }
    let declarations = Subcircuits.import(bytes).map_err(|why| why.to_string())?;
    let interface = declarations
        .into_iter()
        .find(|candidate| candidate.name.eq_ignore_ascii_case(&sim.model))
        .ok_or_else(|| format!("No subcircuit named {} was found.", sim.model))?;
    let numbers = component
        .pins
        .iter()
        .filter(|pin| pin.style <= 1)
        .map(|p| p.number.as_str())
        .collect::<BTreeSet<_>>();
    let mut used = BTreeSet::new();
    let mut assignments = BTreeMap::new();
    for pair in sim.pins.split_whitespace() {
        let (pin, terminal) = pair
            .split_once('=')
            .ok_or("Expected assignments such as 1=IN 2=OUT.")?;
        if pin.is_empty() || terminal.is_empty() || !numbers.contains(pin) {
            return Err(format!("Invalid symbol pin assignment {pair}."));
        }
        if !used.insert(pin)
            || assignments
                .insert(terminal.to_ascii_lowercase(), pin)
                .is_some()
        {
            return Err(format!("Duplicate pin or terminal assignment {pair}."));
        }
    }
    let terminals = interface
        .terminals
        .into_iter()
        .map(|name| {
            let pin = assignments
                .remove(&name.to_ascii_lowercase())
                .ok_or_else(|| format!("No symbol pin assigned to terminal {name}."))?;
            Ok((name, pin.to_owned()))
        })
        .collect::<Result<Vec<_>, String>>()?;
    if let Some((name, _)) = assignments.first_key_value() {
        return Err(format!("Unknown subcircuit terminal {name}."));
    }
    Ok(Mapping {
        name: interface.name,
        terminals,
        defaults: interface.defaults,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiara_format_kicad_symbol::Symbols;

    #[test]
    fn maps_a_physical_pad_in_a_range() -> Result<(), String> {
        let file = br#"(kicad_symbol_lib(version 20251024)(symbol "Supply"
            (property "Sim.Name" "rail")(property "Sim.Pins" "3=NEG")
            (pin power_in line(at 0 0 0)(length 1)(name "V-")(number "[1-3]"))))"#;
        let mut part = Symbols
            .import(file)
            .map_err(|why| why.to_string())?
            .remove(0);
        let source = b".SUBCKT rail NEG\n.ENDS rail\n";
        assert_eq!(
            check(&part, source)?.terminals,
            [("NEG".into(), "3".into())]
        );
        "[1-3]=NEG".clone_into(&mut part.simulation.as_mut().ok_or("missing simulation")?.pins);
        assert!(check(&part, source).is_err());
        Ok(())
    }

    #[test]
    fn checks_order_and_rejects_bad_pin_maps() -> Result<(), String> {
        let file = br#"(kicad_symbol_lib(version 20241209)(symbol "Amplifier"
          (property "Sim.Name" "amp")(property "Sim.Pins" "B=POS A=NEG")
          (symbol "Amplifier_1_1"
            (pin input line (at 0 0 0) (length 1) (name "a") (number "A"))
            (pin input line (at 0 1 0) (length 1) (name "b") (number "B")))))"#;
        let mut part = Symbols
            .import(file)
            .map_err(|why| why.to_string())?
            .remove(0);
        let source = b".SUBCKT AMP neg pos PARAMS: gain=2\nR1 neg pos 10k\n.ENDS AMP\n";
        let map = check(&part, source)?;
        assert_eq!(
            map.terminals,
            [("neg".into(), "A".into()), ("pos".into(), "B".into())]
        );
        assert!(check(&part, b".SUBCKT OTHER neg pos\n.ENDS\n").is_err());
        for bad in [
            "A=neg",
            "A=neg A=pos",
            "A=neg B=NEG",
            "B=neg C=pos",
            "B=neg A=wrong",
            "1 2",
        ] {
            bad.clone_into(&mut part.simulation.as_mut().ok_or("missing simulation")?.pins);
            assert!(check(&part, source).is_err(), "{bad}");
        }
        Ok(())
    }
}
