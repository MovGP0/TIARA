use super::{Asset, Fixture, Item, files, placement, power::load, wiring::probe_groups};
use std::path::Path;
use tiara_circuit::schematic_document::Point;
use tiara_core::{electrical_rules::ElectricalRulesSettings, rules_check};
use tiara_parts::drawing::Drawing;

fn library(name: &str) -> Result<Vec<Item>, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib")
        .join(format!("{name}.kicad_sym"));
    files::load(&path, None)
}

fn check(body: &Drawing, number: &str, name: &str, role: &str) -> Result<(), String> {
    let p = body
        .terminal(number)
        .ok_or_else(|| format!("missing {name} contact {number}"))?;
    assert_eq!(
        (p.name.as_str(), p.electrical.as_str()),
        (name, role),
        "pad {number}"
    );
    Ok(())
}

#[test]
fn cern_supply_drawings_keep_drivers_sense_and_mounting_contacts_separate() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("supply.tsm");
    let items = library("Power Supplies")?;
    assert_eq!(items.len(), 72);
    for item in items {
        let name = item.name.as_str();
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(item.name);
        };
        if matches!(name, "Battery No Pin" | "PWS_TRACO_TXM075") {
            assert!(symbol.pins.is_empty() && !symbol.artwork.graphics.is_empty());
            continue;
        }
        let (_, body) =
            probe_groups(&item, 1, 1, &[], &saved, &[]).map_err(|why| format!("{name} {why}"))?;
        assert!(body.supplies.is_empty() && !body.pins.is_empty(), "{name}");
        for pin in &body.pins {
            let role = match pin.name.as_str() {
                "NC" => "no_connect",
                "CASE" | "TRIM" | "TRM" | "Mech" | "MECH" => "passive",
                "+S" | "-S" => "input",
                "+VOUT" | "+Vo" | "+Vout" | "HVOUT" | "HV-OUT" | "HV_Output" | "+VOUT1" | "+V" => {
                    "power_out"
                }
                _ => continue,
            };
            assert_eq!(pin.electrical, role, "{name} pad {}", pin.number);
        }
        match name {
            "PWS_COSEL_TUNS300F" | "PWS_LAMBDA_PFE300SA" => {
                check(&body, "4", "+BC", "passive")?;
                check(&body, "5", "-BC", "passive")?;
                check(&body, "8", "+S", "input")?;
                check(&body, "9", "-S", "input")?;
                check(&body, "10", "+V", "power_out")?;
                check(&body, "11", "-V", "passive")?;
                if name == "PWS_COSEL_TUNS300F" {
                    check(&body, "6", "IOG", "output")?;
                } else {
                    check(&body, "6", "ENA", "open_collector")?;
                }
            }
            "PWS_MATSUSADA_TS" => {
                for n in ["11", "12", "13", "14"] {
                    check(&body, n, "CASE", "passive")?;
                }
            }
            "PWS_MEANWELL_IRM-03" => {
                check(&body, "2", "AC/L", "power_in")?;
                check(&body, "1", "AC/N", "power_in")?;
                check(&body, "3", "NC", "no_connect")?;
                check(&body, "14", "-Vo", "passive")?;
                check(&body, "16", "+Vo", "power_out")?;
            }
            "PWS_TRACO_TOP100" | "PWS_TRACO_TOP200" | "PWS_TRACO_TPP40A" | "PWS_TRACO_TPP65A"
            | "PWS_TRACO_TPP65-1" => {
                assert_eq!(body.pins.len(), 4);
                assert!(body.pins.iter().all(|p| p.name.ends_with("EARTH")));
            }
            "PWS_RECOM_RAC10-K_Dual Outputs" => {
                check(&body, "3", "-Vout", "power_out")?;
                check(&body, "4", "COM", "passive")?;
                check(&body, "5", "+Vout", "power_out")?;
            }
            _ => {}
        }
    }
    Ok(())
}

#[test]
fn cern_supply_erc_flags_shorted_dual_outputs_and_wired_nc() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("fault.tsm");
    let items = library("Power Supplies")?;
    for (name, pad, other, message) in [
        (
            "PWS_RECOM_RAC10-K_Dual Outputs",
            "3",
            Some("5"),
            "conflicting power outputs",
        ),
        (
            "PWS_MEANWELL_IRM-03",
            "3",
            None,
            ".3 must remain unconnected",
        ),
    ] {
        let item = items
            .iter()
            .find(|i| i.name == name)
            .ok_or("missing supply")?;
        let mut editor = crate::Editor::default();
        let state = editor.place_model(&placement(item, 1, 1)?, Point::new(50, 50))?;
        let at = |n: &str| {
            state.parts[0]
                .pin_places()
                .into_iter()
                .find(|(num, _)| *num == n)
                .map(|p| p.1)
                .ok_or("missing endpoint")
        };
        let from = at(pad)?;
        let end = Point::new(from.x + if other.is_some() { 3 } else { -3 }, from.y);
        editor.edit(crate::Edit::Wire { from, to: end })?;
        if let Some(n) = other {
            let to = at(n)?;
            let corner = Point::new(end.x, to.y);
            editor.edit(crate::Edit::Wire {
                from: end,
                to: corner,
            })?;
            editor.edit(crate::Edit::Wire { from: corner, to })?;
        }
        let doc = load(&mut editor, &saved)?;
        let report = rules_check::check(&doc, &ElectricalRulesSettings::built_in_defaults());
        assert!(
            report.rows.iter().any(|r| r.message.contains(message)),
            "{name}"
        );
    }
    Ok(())
}

#[test]
fn cern_isolators_keep_real_contacts_and_cmos_outputs_after_reload() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("isolator.tsm");
    let items = library("Optocouplers")?;
    for (name, count) in [
        ("MID400", 8),
        ("HCPL-7720", 6),
        ("RV1S9060A", 5),
        ("TLP3910", 6),
        ("CN024DXX", 4),
    ] {
        let item = items
            .iter()
            .find(|i| i.name == name)
            .ok_or("missing isolator")?;
        let groups: &[&[&str]] = if name == "TLP3910" {
            &[&["4", "5"]]
        } else {
            &[]
        };
        let (_, body) = probe_groups(item, 1, 1, &[], &saved, groups)?;
        assert_eq!(body.pins.len(), count, "{name}");
        match name {
            "MID400" => {
                // The original drawing ran a separate LED to each NC contact.
                // Both branches must terminate on the two active input leads.
                let mut leads = Vec::new();
                for g in &body.artwork.graphics {
                    if let tiara_parts::drawing::Geometry::Polyline { points } = &g.geometry
                        && let [[0, y], [x, end]] = points.as_slice()
                        && y == end
                    {
                        leads.push((*y, *x));
                    }
                }
                leads.sort_unstable();
                assert_eq!(leads, [(-10_160_000, 4_064_000), (-2_540_000, 4_064_000)]);
                check(&body, "1", "VIN1", "input")?;
                check(&body, "3", "VIN2", "input")?;
                check(&body, "7", "AUX", "input")?;
                for n in ["2", "4"] {
                    check(&body, n, "N/C", "no_connect")?;
                }
            }
            "HCPL-7720" => {
                check(&body, "6", "VO", "output")?;
                assert!(body.terminal("3").is_none() && body.terminal("7").is_none());
            }
            "RV1S9060A" => check(&body, "4", "Vo", "output")?,
            "TLP3910" => check(&body, "2", "NC", "no_connect")?,
            _ => {}
        }
    }
    Ok(())
}
