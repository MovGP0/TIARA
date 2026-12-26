use super::*;
use tiara_circuit::{
    device_catalogue::Entry,
    schematic_document::Point,
    spice_netlist::{self, LocalSubcircuit},
};

const LIBRARY: &[u8] = b"* Only the two required definitions belong in the draft.
.subckt Unused A B
Rsecret A B 9876
.ends
.subckt Leg A B PARAMS: R=1k
R1 A N {R}
R2 N B {R}
.ends
.subckt Divider VDD OUT VSS PARAMS: top=2k
Xupper VDD OUT Leg R={top}
Rbottom OUT VSS 1k
.ends
";

fn divider(f: &Fixture) -> Result<Entry, String> {
    f.write(
        "local.kicad_sym",
        r#"(kicad_symbol_lib(version 20241209)
      (symbol "Divider"
        (property "Reference" "U")(property "Value" "Divider")
        (property "Sim.Device" "SUBCKT")(property "Sim.Name" "divider")
        (property "Sim.Library" "does-not-exist.lib")
        (property "Sim.Pins" "3=vss 1=out 2=vdd")(property "Sim.Params" "top=1k")
        (symbol "Divider_1_1"
          (pin output line(at 5.08 0 180)(length 2.54)(name "Out")(number "1"))
          (pin power_in line(at 0 5.08 270)(length 2.54) hide (name "VCC")(number "2"))
          (pin power_in line(at 0 -5.08 90)(length 2.54) hide (name "GND")(number "3")))))"#,
    )?;
    placement(&files::load(&f.0.join("local.kicad_sym"), None)?[0], 1, 1)
}

#[test]
fn bound_subcircuits_preserve_hidden_rails_and_scope_after_reload() -> Result<(), String> {
    let f = Fixture::new()?;
    let mut entry = divider(&f)?;
    let choice = LocalSubcircuit::select(&entry.symbol, LIBRARY, "Divider")?;
    let snapshot =
        serde_json::to_string(&Selection::Subcircuit(choice)).map_err(|why| why.to_string())?;
    assert!(!snapshot.contains("Rsecret"));
    let Selection::Subcircuit(selected) =
        serde_json::from_str::<Selection>(&snapshot).map_err(|why| why.to_string())?
    else {
        return Err("Wrong placement model".into());
    };
    selected.bind(&mut entry.symbol)?;
    let mut editor = crate::Editor::default();
    let mut outputs = Vec::new();
    for x in [30, 60] {
        let state = editor.place_model(&entry, Point::new(x, 40))?;
        let chip = state.parts.last().ok_or("chip")?;
        assert_eq!(chip.pins.len(), 1);
        let from = chip.pin_places()[0].1;
        editor.edit(crate::Edit::Wire {
            from,
            to: Point::new(from.x + 3, from.y),
        })?;
        outputs.push(from);
    }
    for (name, x) in [("VCC", 10), ("GND", 20)] {
        let from = Point::new(x, 10);
        editor.place_model(&power::power(name)?, from)?;
        editor.edit(crate::Edit::Wire {
            from,
            to: Point::new(x, 15),
        })?;
    }
    let doc = power::load(&mut editor, &f.0.join("divider.tsm"))?;
    let mut deck = spice_netlist::of(&doc, "two dividers");
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    assert_eq!(deck.lines.len(), 6);
    let internal: std::collections::BTreeSet<_> = deck
        .lines
        .iter()
        .flat_map(|line| line.split_ascii_whitespace().skip(1).take(2))
        .filter(|node| node.starts_with("XM"))
        .collect();
    assert_eq!(internal.len(), 2);
    let vcc = spice_netlist::node_at(&doc, Point::new(10, 10)).ok_or("rail")?;
    deck.lines.push(format!("Vrail {vcc} 0 9"));
    let result = tiara_core::dc_solver::operating_point(&deck).map_err(|why| why.to_string())?;
    for output in outputs {
        let node = spice_netlist::node_at(&doc, output).ok_or("output")?;
        let actual = result.column(&format!("V({node})")).ok_or("voltage")?[0];
        let expected = 9.0 * 1000.0 / (1000.0 + 1000.0 + 1000.0);
        assert!((actual - expected).abs() < 1e-8, "{actual}");
    }
    Ok(())
}

#[test]
fn local_subcircuit_rejects_bad_inputs_and_untrusted_snapshots() -> Result<(), String> {
    let f = Fixture::new()?;
    let mut entry = divider(&f)?;
    for source in [
        ".include x\n.subckt divider vdd out vss top=1k\nR1 vdd out {top}\n.ends",
        ".subckt divider vdd out vss top=1k\n.control\n.ends",
        ".subckt divider vdd out vss top=1k\nX1 vdd out vss divider\n.ends",
        ".subckt divider vdd out bad top=1k\nR1 vdd out {top}\n.ends",
        ".subckt divider vdd out vss\nR1 vdd out 1k\n.ends",
        ".subckt divider vdd out vss optional: ref=other params: top=2k\nR1 vdd out {top}\n.ends",
    ] {
        assert!(
            LocalSubcircuit::select(&entry.symbol, source.as_bytes(), "Divider").is_err(),
            "{source}"
        );
    }
    let bad=serde_json::from_value::<LocalSubcircuit>(serde_json::json!({
        "name":"divider","definition":".subckt divider vdd out vss params: top=1k\n.include secret\n.ends"
    })).map_err(|why|why.to_string())?;
    let before = entry.symbol.clone();
    assert!(bad.bind(&mut entry.symbol).is_err());
    assert_eq!(before, entry.symbol);
    Ok(())
}
