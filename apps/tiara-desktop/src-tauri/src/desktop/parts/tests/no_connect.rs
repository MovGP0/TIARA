use super::{Fixture, files, placement};
use tiara_circuit::{netlist, schematic_document::Point};
use tiara_core::{electrical_rules::ElectricalRulesSettings, rules_check};

#[test]
fn visible_no_connect_pads_must_remain_unwired() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write(
        "nc.kicad_sym",
        r#"(kicad_symbol_lib(version 20241209)
      (symbol "Package"(property "Reference" "U")(symbol "Package_1_1"
        (pin no_connect line(at -2.54 0 0)(length 1.27)(name "Reserved")(number "1"))
        (pin passive line(at 2.54 0 180)(length 1.27)(name "NC")(number "2"))
        (pin no_connect line(at -2.54 2.54 0)(length 1.27)(name "NC")(number "3")))))"#,
    )?;
    let items = files::load(&f.0.join("nc.kicad_sym"), None)?;
    let mut editor = crate::Editor::default();
    let state = editor.place_model(&placement(&items[0], 1, 1)?, Point::new(30, 30))?;
    let part = &state.parts[0];
    let at = |pad: &str| {
        part.pin_places()
            .into_iter()
            .find(|(n, _)| *n == pad)
            .map(|p| p.1)
            .ok_or("missing endpoint")
    };
    let from = at("1")?;
    let path = f.0.join("nc.tsm");
    let load = |editor: &mut crate::Editor| -> Result<_, String> {
        editor.save(&path)?;
        Ok(tiara_core::macro_file::read(&path)
            .map_err(|why| why.to_string())?
            .circuit)
    };
    let loose = load(&mut editor)?;
    assert_eq!(netlist::loose_pins(&loose).len(), 3);
    let warnings = rules_check::loose_wire_pins(&loose);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].1.ends_with("pin 2 is joined to nothing"));
    assert_eq!(rules_check::loose_pins(&loose), [warnings[0].1.clone()]);
    let mut settings = ElectricalRulesSettings::built_in_defaults();
    settings.rules.warn_unconnected_pins = true;
    assert!(!rules_check::check(&loose, &settings).has_issue_counts());

    // A stub already violates the NC constraint. It must not also
    // produce a floating-node warning or enter the native pin matrix.
    let stub = Point::new(from.x - 2, from.y);
    editor.edit(crate::Edit::Wire { from, to: stub })?;
    let wired = load(&mut editor)?;
    let report = rules_check::check(&wired, &settings);
    assert_eq!(report.packed_result, 1 + 100);
    let error = report
        .rows
        .iter()
        .find(|r| r.metadata.as_deref() == Some("error"))
        .ok_or("missing NC error")?;
    assert!(error.message.contains(".1 must remain unconnected"));
    assert_eq!(error.targets[0].object.0, u64::from(part.id.number()));

    // Two NC pins on one net still need separate errors when loose-pin
    // warnings and the user-editable pin comparison matrix are disabled.
    editor.edit(crate::Edit::Wire { from, to: at("3")? })?;
    settings.rules.warn_unconnected_pins = false;
    settings.rules.apply_rules = false;
    let both = load(&mut editor)?;
    let report = rules_check::check(&both, &settings);
    assert_eq!(report.packed_result, 1 + 2 * 100);
    assert!(
        report
            .rows
            .iter()
            .any(|r| r.message.contains(".3 must remain unconnected"))
    );
    Ok(())
}

#[test]
fn bonded_unused_lands_report_only_the_wired_sites_after_reload() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write(
        "unused.kicad_sym",
        r#"(kicad_symbol_lib(version 20260101)
        (symbol "Package"(property "Reference" "U")(property "TIARA_Bonds" "2,4")
          (symbol "Package_1_1"
            (pin no_connect line(at 2.54 0 180)(length 1.27)(name "NC")(number "2"))
            (pin no_connect line(at 2.54 5.08 180)(length 1.27)(name "NC")(number "4")))))"#,
    )?;
    let items = files::load(&f.0.join("unused.kicad_sym"), None)?;
    let mut editor = crate::Editor::default();
    let state = editor.place_model(&placement(&items[0], 1, 1)?, Point::new(30, 30))?;
    let at = |number: &str| {
        state.parts[0]
            .pin_places()
            .into_iter()
            .find(|(n, _)| *n == number)
            .map(|p| p.1)
            .ok_or("missing unused pad")
    };
    let path = f.0.join("unused.tsm");
    let settings = ElectricalRulesSettings::built_in_defaults();
    for (wire, expected) in [
        (None, &[][..]),
        (Some("4"), &["4"]),
        (Some("2"), &["2", "4"]),
    ] {
        if let Some(pad) = wire {
            let from = at(pad)?;
            editor.edit(crate::Edit::Wire {
                from,
                to: Point::new(from.x + 2, from.y),
            })?;
        }
        editor.save(&path)?;
        let doc = tiara_core::macro_file::read(&path)
            .map_err(|why| why.to_string())?
            .circuit;
        let report = rules_check::check(&doc, &settings);
        let errors: Vec<_> = report
            .rows
            .iter()
            .filter(|row| row.message.contains("must remain unconnected"))
            .collect();
        assert_eq!(errors.len(), expected.len());
        for pad in expected {
            assert!(errors.iter().any(|row| {
                row.message
                    .contains(&format!(".{pad} must remain unconnected"))
            }));
        }
        if wire.is_some() {
            let net = netlist::net_at(&doc, at("4")?).ok_or("missing bond")?;
            assert!(net.holds(at("2")?));
            assert_eq!(net.pins.len(), 2);
        } else {
            assert!(netlist::nets(&doc).is_empty());
        }
    }
    Ok(())
}

#[test]
fn no_connect_error_preserves_other_pin_conflicts_on_the_net() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write(
        "mixed.kicad_sym",
        r#"(kicad_symbol_lib(version 20241209)
      (symbol "Driver"(property "Reference" "U")(symbol "Driver_1_1"
        (pin output line(at 2.54 2.54 180)(length 1.27)(name "A")(number "1"))
        (pin no_connect line(at 2.54 0 180)(length 1.27)(name "NC")(number "2"))
        (pin output line(at 2.54 -2.54 180)(length 1.27)(name "B")(number "3")))))"#,
    )?;
    let items = files::load(&f.0.join("mixed.kicad_sym"), None)?;
    let mut editor = crate::Editor::default();
    let state = editor.place_model(&placement(&items[0], 1, 1)?, Point::new(30, 30))?;
    let pins = state.parts[0].pin_places();
    let at = |pad: &str| {
        pins.iter()
            .find(|(n, _)| *n == pad)
            .map(|p| p.1)
            .ok_or("missing endpoint")
    };
    for other in ["1", "3"] {
        editor.edit(crate::Edit::Wire {
            from: at("2")?,
            to: at(other)?,
        })?;
    }
    let path = f.0.join("mixed.tsm");
    editor.save(&path)?;
    let doc = tiara_core::macro_file::read(&path)
        .map_err(|why| why.to_string())?
        .circuit;
    let mut settings = ElectricalRulesSettings::built_in_defaults();
    settings.rules.apply_rules = true;
    let report = rules_check::check(&doc, &settings);
    assert_eq!(report.packed_result, 1 + 2 * 100, "{:?}", report.rows);
    assert!(
        report
            .rows
            .iter()
            .any(|r| r.message.contains(".2 must remain unconnected"))
    );
    assert!(
        report
            .rows
            .iter()
            .any(|r| r.message.starts_with("Incompatible pins")
                && r.message.contains(".1")
                && r.message.contains(".3"))
    );
    Ok(())
}
