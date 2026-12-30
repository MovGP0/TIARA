mod optical;

use super::{
    Asset, Fixture,
    cern::{check, library},
    placement,
    power::load,
    wiring::probe_groups,
};
use tiara_circuit::schematic_document::Point;
use tiara_core::{electrical_rules::ElectricalRulesSettings, rules_check};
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

// Manufacturer terminal tables, independent of the order used in the drawings.
// The two channels of a dual package must never share LED returns or load pins.
#[test]
fn cern_solid_state_relays_preserve_form_and_contacts_in_both_views() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("relay.tsm");
    let items = library("Optocouplers")?;
    let bilateral = "1:A 2:K 3:OUT2 4:OUT1";
    let common = "1:A 2:K 3:DNC 4:D2 5:S 6:D1";
    let dc = "1:OUT+ 2:OUT- 3:IN+ 4:IN-";
    let ac = "1:AC1 2:AC2 3:IN+ 4:IN-";
    let channel_a = "1:A1 2:K1 7:OUT1B 8:OUT1A";
    let channel_b = "3:A2 4:K2 5:OUT2B 6:OUT2A";
    for (name, unit, expected) in [
        ("AQW61X", 1, "1:A1 2:K1 3:A2 4:K2 5:D2B 6:D2A 7:D1B 8:D1A"),
        ("CRYDOM_MP_AC", 1, ac),
        ("CRYDOM_MP_DC", 1, dc),
        ("MOC3020", 1, "1:A 2:K 3:NC 4:MT1 5:DNC 6:MT2"),
        ("Opto Relay x1 Type1", 1, ac),
        ("Opto Relay x1 Type2", 1, dc),
        (
            "PHOENIX Solid State Relay 2966595",
            1,
            "A1:IN+ A2:IN- 13:OUT+ 14:OUT-",
        ),
        (
            "Triac Solid State Relay x1Type1",
            1,
            "A1:A A2:K 11:MT2 14:MT1",
        ),
        ("PhotoMOS Relay x1 Type1", 1, common),
        ("PhotoMOS Relay x1 Type2", 1, bilateral),
        ("PhotoMOS Relay x1 Type3", 1, bilateral),
        ("PhotoMOS Relay x1 Type4", 1, common),
        ("PhotoMOS Relay x1 Type5", 1, bilateral),
        ("PhotoMOS Relay x1 Type5_a", 1, bilateral),
        ("PhotoMOS Relay x1 Type6", 1, "1:A 2:K 3:S 4:D"),
        ("PhotoMOS Relay x1 Type7", 1, "1:IN+ 2:IN- 3:OUT2 4:OUT1"),
        ("PhotoMOS Relay x1 Type8", 1, "1:A 2:K 3:DNC 4:D 5:NC 6:S"),
        (
            "PhotoMOS Relay x1 Type9",
            1,
            "1:NC 2:A 3:K 4:NC 5:D2 6:S 7:S 8:D1",
        ),
        ("PhotoMOS Relay x1 Type10", 1, bilateral),
        ("PhotoMOS Relay x1 Type11", 1, "1:IN- 2:IN+ 3:S 4:D"),
        ("PhotoMOS Relay x1 Type12", 1, "2:A 3:K 5:D2 8:D1"),
        ("PhotoMOS Relay x1 Type13", 1, "2:A 3:K 5:D 8:S"),
        ("PhotoMOS Relay x2 Type1", 1, channel_a),
        ("PhotoMOS Relay x2 Type1", 2, channel_b),
        ("PhotoMOS Relay x2 Type2", 1, channel_a),
        ("PhotoMOS Relay x2 Type2", 2, channel_b),
        ("PhotoMOS Relay x2 Type2 [alt]", 1, channel_a),
        ("PhotoMOS Relay x2 Type2 [alt]", 2, channel_b),
    ] {
        let item = items.iter().find(|row| row.name == name).ok_or(name)?;
        let bonds: &[&[&str]] = if name == "PhotoMOS Relay x1 Type9" {
            &[&["6", "7"]]
        } else {
            &[]
        };
        let (standard, first) = probe_groups(item, unit, 1, &[], &saved, bonds)?;
        let (iec, second) = probe_groups(item, unit, 2, &[], &saved, bonds)?;
        assert_eq!(standard, iec, "{name} unit {unit}");
        for body in [&first, &second] {
            assert_eq!(
                body.pins.len(),
                expected.split_whitespace().count(),
                "{name}"
            );
            for pad in expected.split_whitespace() {
                let (number, label) = pad.split_once(':').ok_or(pad)?;
                // AQY2C1R6PX drives an oscillator from a voltage input, not a series LED.
                let role = match (name, label) {
                    (_, "NC" | "DNC") => "no_connect",
                    ("PhotoMOS Relay x1 Type7", "IN+") => "input",
                    _ => "passive",
                };
                check(body, number, label, role)?;
            }
        }
    }
    Ok(())
}
