use super::{Asset, Fixture, Item, cern::find, files, placement};
use crate::{Edit, Editor};
use std::path::Path;
use tiara_circuit::{netlist, schematic_document::Point};
use tiara_core::{electrical_rules::PinElectricalType, macro_file, rules_check};

fn drivers() -> Result<Vec<Item>, String> {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/Driver_FET.kicad_sym");
    files::load(&file, None)
}

#[test]
fn shared_gate_output_is_one_driver_even_when_only_its_second_lead_is_wired() -> Result<(), String>
{
    let f = Fixture::new()?;
    let path = f.0.join("gate.tsm");
    let items = drivers()?;
    let entry = placement(find(&items, "HCPL-3120")?, 1, 1)?;
    let mut editor = Editor::default();
    let state = editor.place_model(&entry, Point::new(40, 40))?;
    let pads = state.parts[0].pin_places();
    let pad = |number: &str| {
        pads.iter()
            .find(|(n, _)| *n == number)
            .map(|(_, at)| *at)
            .ok_or("missing output")
    };
    let out = pad("6")?;
    let copy = pad("7")?;
    assert_ne!(out, copy);
    for from in [copy, out] {
        editor.edit(Edit::Wire {
            from,
            to: Point::new(from.x + 3, from.y),
        })?;
        editor.save(&path)?;
        let doc = macro_file::read(&path)
            .map_err(|why| why.to_string())?
            .circuit;
        let net = netlist::net_at(&doc, copy).ok_or("lost output")?;
        assert!(net.holds(out));
        assert_eq!(net.pins.len(), 2);
        let nodes = rules_check::schematic_of(&doc).connectivity_source;
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].pins.len(), 1);
        assert_eq!(nodes[0].pins[0].electrical_type, PinElectricalType::Output);
    }
    Ok(())
}

#[test]
fn package_and_control_roles_follow_the_driver_pin_tables() -> Result<(), String> {
    let items = drivers()?;
    let pin = |name: &str, number: &str, label: &str, role: &str| -> Result<(), String> {
        let Asset::Symbol(symbol) = &find(&items, name)?.asset else {
            return Err(name.into());
        };
        let terminal = symbol
            .pins
            .iter()
            .find(|p| p.number == number)
            .ok_or_else(|| format!("{name} pad {number}"))?;
        assert_eq!(terminal.name, label, "{name} pad {number}");
        assert_eq!(terminal.electrical, role, "{name} pad {number}");
        Ok(())
    };
    for name in ["HIP4080A", "HIP4081A"] {
        pin(name, "1", "BHB", "power_in")?;
        pin(name, "3", "DIS", "input")?;
        pin(name, "10", "AHB", "power_in")?;
    }
    pin("HIP4080A", "2", "HEN", "input")?;
    pin("HIP4081A", "2", "BHI", "input")?;
    for name in ["FL5150MX", "FL5160MX"] {
        pin(name, "3", "VDD", "power_out")?;
        pin(name, "5", "GND", "power_in")?;
        pin(name, "6", "VS", "power_in")?;
    }
    pin("HCPL-3120", "5", "VEE", "power_in")?;
    pin("HCPL-3120", "6", "VO", "output")?;
    pin("HCPL-3120", "7", "VO", "passive")?;
    for family in ["HIP2100", "HIP2101"] {
        for (package, ep) in [("DFN", "13"), ("QFN", "17"), ("EPSOIC", "9")] {
            pin(&format!("{family}_{package}"), ep, "EP", "passive")?;
        }
        let Asset::Symbol(part) = &find(&items, &format!("{family}_DFN"))?.asset else {
            return Err(family.into());
        };
        assert_eq!(part.pins.len(), 13);
        assert!(part.field("Description").contains("DFN-12"));
    }
    Ok(())
}
