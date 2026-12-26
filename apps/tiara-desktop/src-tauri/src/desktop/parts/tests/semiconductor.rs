use super::*;
use tiara_circuit::{
    device_catalogue::Entry,
    schematic_document::Point,
    spice_netlist::{self, Netlist},
};
use tiara_core::{ac_solver, dc_solver};

// Wire each pin separately so an incorrect interchange of pads remains visible.
fn placed(entry: &Entry, order: &str) -> Result<Netlist, String> {
    let f = Fixture::new()?;
    let mut editor = crate::Editor::default();
    let state = editor.place_model(entry, Point::new(40, 40))?;
    let pins = state.parts[0].pin_places();
    for &(_, from) in &pins {
        let to = Point::new(from.x, from.y + if from.y < 40 { -2 } else { 2 });
        editor.edit(crate::Edit::Wire { from, to })?;
    }
    let doc = power::load(&mut editor, &f.0.join("mapped.tsm"))?;
    let deck = spice_netlist::of(&doc, "semiconductor");
    if order.is_empty() {
        assert!(deck.lines.is_empty() && deck.wanting.iter().any(|e| e.contains("VDMOS")));
        return Ok(deck);
    }
    assert!(deck.wanting.is_empty(), "{} {:?}", entry.name, deck.wanting);
    assert_eq!(deck.lines.len(), 2);
    let words: Vec<_> = deck.lines[0].split_whitespace().collect();
    let mut unique = std::collections::BTreeSet::new();
    for (i, pad) in order.chars().enumerate() {
        let (_, point) = pins
            .iter()
            .find(|(n, _)| *n == pad.to_string())
            .ok_or("missing pad")?;
        let node = spice_netlist::node_at(&doc, *point).ok_or("missing node")?;
        assert!(unique.insert(node.clone()));
        assert_eq!(words[i + 1], node, "{} pad {pad}", entry.name);
    }
    assert_eq!(
        words[order.len() + 1],
        deck.lines[1]
            .split_whitespace()
            .nth(1)
            .ok_or("model name")?
    );
    Ok(deck)
}

fn library(name: &str) -> Result<Vec<Item>, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../../libraries/kicad/{name}.kicad_sym"));
    files::load(&path, None)
}

fn symbol(items: &[Item], name: &str) -> Result<Entry, String> {
    placement(
        items
            .iter()
            .find(|item| item.name == name)
            .ok_or_else(|| format!("Missing {name}"))?,
        1,
        1,
    )
}

#[test]
fn every_bipolar_permutation_uses_collector_base_emitter_order() -> Result<(), String> {
    let items = library("Transistor_BJT")?;
    for polarity in ["NPN", "PNP"] {
        for (suffix, order) in [
            ("BCE", "213"),
            ("BEC", "312"),
            ("CBE", "123"),
            ("CEB", "132"),
            ("EBC", "321"),
            ("ECB", "231"),
        ] {
            let entry = symbol(&items, &format!("Q_{polarity}_{suffix}"))?;
            let deck = placed(&entry, order)?;
            assert!(deck.lines[1].ends_with(polarity));
        }
    }
    Ok(())
}

#[test]
fn simulation_library_preserves_substrates_and_distinct_model_types() -> Result<(), String> {
    let items = library("Simulation_SPICE")?;
    for (name, order, family) in [
        ("NPN", "123", "NPN"),
        ("PNP", "123", "PNP"),
        ("NPN_Substrate", "1234", "NPN"),
        ("PNP_Substrate", "1234", "PNP"),
        ("NJFET", "123", "NJF"),
        ("PJFET", "123", "PJF"),
        ("NMOS_Substrate", "1234", "NMOS"),
        ("PMOS_Substrate", "1234", "PMOS"),
    ] {
        let mut deck = placed(&symbol(&items, name)?, order)?;
        assert_eq!(deck.lines[1].split_whitespace().nth(2), Some(family));
        // Tie each terminal individually to a known potential.
        for n in 1..=order.len() {
            deck.lines.push(format!("R{n} {n} 0 1k"));
        }
        let op = dc_solver::operating_point(&deck).map_err(|why| format!("{name} {why}"))?;
        assert_eq!(op.columns.len(), order.len());
        assert!(op.rows[0].iter().all(|v| v.abs() < 1e-10));
    }
    for name in ["NMOS", "PMOS"] {
        placed(&symbol(&items, name)?, "")?;
    }
    Ok(())
}

#[test]
fn library_diode_capacitance_changes_the_ac_response() -> Result<(), String> {
    diode_response(&symbol(&library("Simulation_SPICE")?, "D")?, 10e-12)
}

#[test]
fn selected_diode_survives_placement_and_reopen_without_a_file() -> Result<(), String> {
    use tiara_circuit::device_catalogue::Symbol;
    let items = library("Simulation_SPICE")?;
    let mut entry = symbol(&items, "D")?;
    let Symbol::Library { fields, .. } = &mut entry.symbol else {
        return Err("library".into());
    };
    fields.retain(|(key, _)| key != "Sim.Params");
    fields.extend([
        ("Sim.Name".into(), "Example".into()),
        ("Sim.Library".into(), "missing.lib".into()),
        ("Sim.Params".into(), "rs=50m".into()),
    ]);
    let model = LocalModel::select(
        &entry.symbol,
        b".model unrelated npn\n.model example d (cjo=25p rs=100)",
        "",
    )?;
    let wire = serde_json::to_string(&model).map_err(|why| why.to_string())?;
    assert!(!wire.contains("missing.lib"));
    serde_json::from_str::<LocalModel>(&wire)
        .map_err(|why| why.to_string())?
        .bind(&mut entry.symbol)?;
    diode_response(&entry, 25e-12)?;
    diode_response(&symbol(&items, "D")?, 10e-12)
}

fn diode_response(entry: &Entry, capacitance: f64) -> Result<(), String> {
    let mut deck = placed(entry, "21")?;
    let words: Vec<_> = deck.lines[0].split_whitespace().collect();
    let (a, k) = (words[1], words[2]);
    // Drive the anode through a resistor and hold the cathode at zero.
    let output = format!("V({a})");
    deck.lines.extend([
        format!("Vref {k} 0 0"),
        format!("Rfeed in {a} 1k"),
        "Vin in 0 DC 0 AC 1".into(),
    ]);
    let frequency = 1. / (std::f64::consts::TAU * 1000. * capacitance);
    let ac = ac_solver::ac_sweep_at(&deck, &[frequency]).map_err(|why| why.to_string())?;
    // At zero bias C=CJO. At this frequency its reactance is 1 kΩ.
    let actual = ac.column(&output).ok_or("AC voltage")?[0];
    let expected = 0.05_f64.hypot(1000.) / 1000.05_f64.hypot(1000.);
    assert!((actual - expected).abs() < 1e-7, "{actual} vs {expected}");
    Ok(())
}
