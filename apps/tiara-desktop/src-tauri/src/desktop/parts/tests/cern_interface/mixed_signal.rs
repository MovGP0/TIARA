//! Datasheet contact maps for the remaining mixed-signal interface packages.
use super::{Fixture, check, find, library, probe_groups};
use crate::desktop::parts::Asset;
use std::path::Path;
use tiara_parts::drawing::Drawing;

// Each row specifies the default function and number of optional assignments
// at a numbered terminal. The unit identifies the signal or supply drawing.
const CONTACTS: &str = include_str!(concat!(
    env!("TIARA_TEST_FIXTURES"),
    "/KiCadEdit/cern-interface.tsv"
));

fn verify_contacts(model: &str, body: &Drawing, rows: &[&str]) -> Result<(), String> {
    assert_eq!(rows.len(), body.pins.len(), "{model}");
    for row in rows {
        let fields: Vec<_> = row.split('\t').collect();
        let [pad, name, role, shape, alternatives] = fields.as_slice() else {
            return Err((*row).into());
        };
        check(body, pad, name, role)?;
        let pin = body.terminal(pad).ok_or(*row)?;
        let expected = match (*shape, body.style) {
            ("input_low" | "output_low", 1) => "line",
            _ => shape,
        };
        assert_eq!(pin.shape, expected, "{model} pad {pad}");
        assert!(!pin.hidden, "{model} pad {pad}");
        let count = alternatives
            .parse::<usize>()
            .map_err(|why| why.to_string())?;
        assert_eq!(
            pin.functions.len().saturating_sub(1),
            count,
            "{model} pad {pad}"
        );
    }
    Ok(())
}

fn verify_unit(item: &super::Item, unit: u16, rows: &[&str], saved: &Path) -> Result<(), String> {
    let model = item.name.as_str();
    let mut baseline = None;
    let mut keys = None;
    for style in [1, 2] {
        let (wires, body) = probe_groups(item, unit, style, &[], saved, &[])?;
        assert_eq!(
            baseline.get_or_insert_with(|| wires.clone()),
            &wires,
            "{model}"
        );
        verify_contacts(model, &body, rows)?;
        let functions: Vec<_> = body
            .pins
            .iter()
            .flat_map(|pin| {
                pin.functions
                    .iter()
                    .map(|f| (pin.number.clone(), f.name.clone(), f.electrical.clone()))
            })
            .collect();
        assert_eq!(
            keys.get_or_insert_with(|| functions.clone()),
            &functions,
            "{model}"
        );
        // Exercise every selectable function. Different pins can change in
        // the same document, so one pass per index covers even the FTDI ports.
        for index in 1..body
            .pins
            .iter()
            .map(|p| p.functions.len())
            .max()
            .unwrap_or_default()
        {
            let choice = u16::try_from(index).map_err(|e| e.to_string())?;
            let assignments: Vec<_> = body
                .pins
                .iter()
                .filter(|p| p.functions.len() > index)
                .map(|p| (p.number.clone(), choice))
                .collect();
            let (after, selected) = probe_groups(item, unit, style, &assignments, saved, &[])?;
            assert_eq!(after, wires, "{model}");
            for (pad, _) in assignments {
                let function = &body.terminal(&pad).ok_or(model)?.functions[index];
                check(&selected, &pad, &function.name, &function.electrical)?;
                assert_eq!(selected.terminal(&pad).ok_or(model)?.shape, function.shape);
            }
        }
        check_alternates(model, &body, unit);
    }
    Ok(())
}

fn check_alternates(model: &str, body: &Drawing, unit: u16) {
    let has = |pad: &str, name: &str, role: &str, shape: &str| {
        assert!(
            body.terminal(pad).is_some_and(|p| p
                .functions
                .iter()
                .any(|f| f.name == name && f.electrical == role && f.shape == shape)),
            "{model} pad {pad} {name}"
        );
    };
    match model {
        "ADC3668IRTD" => {
            has("27", "OVR_A", "output", "line");
            has("28", "VREF", "input", "line");
            has("37", "FCLKM", "output", "line");
            has("38", "FCLKP", "output", "line");
        }
        "ADS124S08IPBS" => {
            has("22", "IDAC2", "output", "line");
            has("22", "GPIO0", "bidirectional", "line");
            has("29", "PSW", "passive", "line");
        }
        "FT4232HPQ" | "FT4233HPQ" if unit == 1 => {
            let pad = if model == "FT4232HPQ" { "11" } else { "13" };
            has(pad, "A_TDO", "input", "line");
            if body.style == 1 {
                has(pad, "A_RTS", "output", "inverted");
            } else {
                has(pad, "A_RTS", "output", "output_low");
            }
        }
        "HMC7043B" => {
            has("34", "MUTE", "input", "line");
            has("34", "ALARM_OD", "open_collector", "line");
        }
        _ => {}
    }
}

#[test]
fn converter_driver_and_clock_modes_preserve_every_pad() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("interface-modes.tsm");
    let items = library("Analog & Interface")?;
    let mut contact_count = 0;
    let normalized = CONTACTS.replace("\r\n", "\n");
    for block in normalized.trim().split("\n\n") {
        let mut lines = block.lines();
        let (model, unit) = lines
            .next()
            .and_then(|header| header.split_once('\t'))
            .ok_or("missing model and unit")?;
        let item = find(&items, model)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(model.into());
        };
        assert_eq!(symbol.body_styles, ["Standard", "Alternate"], "{model}");
        let rows: Vec<_> = lines.collect();
        contact_count += rows.len();
        verify_unit(
            item,
            unit.parse::<u16>().map_err(|e| e.to_string())?,
            &rows,
            &saved,
        )?;
    }
    assert_eq!(contact_count, 727);
    Ok(())
}
