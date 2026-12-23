use super::{Asset, Fixture, Item, files, wiring::probe_unit};
use std::path::Path;
use tiara_circuit::schematic_document::Point;
use tiara_core::{electrical_rules::ElectricalRulesSettings, rules_check};
use tiara_parts::drawing::{Drawing, Geometry};

mod digits;
mod modules;

const MIDAS: &str = "DS_MIDAS_MCCOG42005A6W-BNMLWI";
const OLED: &str = "DS_DV_EA OLEDL128-6LWA";
const DOG: &str = "DS_EA_DOGXL160-7";

fn check_pad(body: &Drawing, number: &str, name: &str, role: &str) {
    let pin = body.terminal(number);
    assert_eq!(
        pin.map(|p| (p.name.as_str(), p.electrical.as_str())),
        Some((name, role)),
        "pad {number}"
    );
}

fn check_reserved(path: &Path, body: &Drawing, pads: &[&str]) -> Result<(), String> {
    let doc = tiara_core::macro_file::read(path)
        .map_err(|why| why.to_string())?
        .circuit;
    let report = rules_check::check(&doc, &ElectricalRulesSettings::built_in_defaults());
    let errors: Vec<_> = report
        .rows
        .iter()
        .filter(|row| row.message.contains("must remain unconnected"))
        .collect();
    assert_eq!(errors.len(), pads.len());
    for pad in pads {
        assert_eq!(
            body.terminal(pad).map(|p| p.electrical.as_str()),
            Some("no_connect")
        );
        assert!(errors.iter().any(|row| {
            row.message
                .contains(&format!(".{pad} must remain unconnected"))
        }));
    }
    Ok(())
}

pub(super) fn is_display(name: &str) -> bool {
    name.starts_with("DS_") || name.starts_with("7-Segment ")
}

fn check_artwork(name: &str, unit: u16, body: &Drawing) {
    let labels: Vec<_> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Text { label } => Some(label.value.as_str()),
            _ => None,
        })
        .collect();
    if digits::check(name, unit, body, &labels) {
        return;
    }
    let expected: &[&str] = match name {
        "DS_BURROUGHS_B-5440" => &["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"],
        "DS_PHILIPS_ZM1000" => &["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "dp"],
        "DS_LASCAR_SP200" => &["V", "U", "d", "3½ LCD"],
        "DS_LASCAR_DPM160" | "DS_LASCAR_DPM160_b" | "DS_MURATA_DMS-40LCD-1/2-5-C" => {
            &["V", "U", "d", "4½ LCD"]
        }
        "DS_LASCAR_OEM 1L-LED" => &["V", "U", "d", "3½ LED"],
        "DS_BATRON_BTHQ21605V" => &["DPY", "LCD", "16 × 2", "5 × 8"],
        MIDAS | "DS_DISTAR_DS-C2004A2-YFSDYE-NAA" => &["DPY", "LCD", "20 × 4", "5 × 8"],
        "DS_MIDAS_MDT0096A" => &["DPY", "TFT", "80 × 160", "RGB"],
        "DS_OSRAM_DLR1414" => &["DPY", "LED", "4 × 1", "5 × 7", "Red"],
        "DS_OSRAM_SLG2016" => &["DPY", "LED", "4 × 1", "5 × 7", "Green"],
        DOG => &["DPY", "LCD", "160 × 104"],
        OLED | "DS_MIDAS_MDOB128064V2V-WI" | "DS_MIDAS_MDOB128064V1V-YS" => {
            &["DPY", "OLED", "128 × 64"]
        }
        _ if name.starts_with("7-Segment ") => {
            let (common, sign) = if name.contains(" CA ") {
                ("A", "U+")
            } else {
                ("C", "U−")
            };
            assert_eq!(body.pins.iter().filter(|p| p.name == common).count(), 2);
            assert_eq!(labels.iter().filter(|&&s| s == sign).count(), 2);
            &["DPY", "a", "b", "c", "d", "e", "f", "g"]
        }
        _ => panic!("missing display expectations for {name}"),
    };
    for text in expected {
        assert!(labels.contains(text), "{name} missing {text}");
    }
}

fn check_backlight(item: &Item, saved: &Path, body: &Drawing) -> Result<(), String> {
    let pads = ["1", "2", "3", "14", "15", "16"];
    let mut bare = Vec::new();
    for number in pads {
        assert_eq!(
            body.terminal(number).map(|p| p.electrical.as_str()),
            Some("passive")
        );
        bare.push((number.to_owned(), 1));
    }
    let (_, drawing) = probe_unit(item, 1, body.style, &bare, saved)?;
    check_reserved(saved, &drawing, &pads)
}

fn check_display_pins(
    item: &Item,
    unit: u16,
    probes: &[(String, Point)],
    body: &Drawing,
    saved: &Path,
) -> Result<(), String> {
    match item.name.as_str() {
        "DS_BURROUGHS_B-5440" => {
            check_reserved(saved, body, &["6", "8", "11", "15", "16"])?;
        }
        "DS_PHILIPS_ZM1000" => {
            check_pad(body, "7", "PR", "passive");
            check_reserved(saved, body, &["3", "6"])?;
        }
        "DS_LASCAR_SP200" => {
            check_pad(body, "7", "RI", "input");
            check_pad(body, "8", "RO", "output");
            check_pad(body, "10", "COM", "output");
            check_pad(body, "3", "GND", "power_in");
            check_reserved(saved, body, &["2"])?;
        }
        MIDAS => {
            assert_eq!(body.grid_nm, 1_270_000);
            check_pad(body, "8", "VDD", "power_in");
            check_pad(body, "10", "VDDIO", "power_in");
            check_pad(body, "13", "SDA", "bidirectional");
            let (other, regulated) = probe_unit(item, unit, body.style, &[("8".into(), 1)], saved)?;
            assert_eq!(other, probes);
            check_pad(&regulated, "8", "VDD_OUT", "power_out");
        }
        OLED => {
            check_reserved(saved, body, &["2", "3", "18", "19"])?;
            check_pad(body, "33", "D1", "input");
            // KiCad orders alternatives alphabetically for each pad.
            for (clock, data, control) in [(2, 1, 0), (1, 2, 1)] {
                let functions = [
                    ("31".into(), control),
                    ("32".into(), clock),
                    ("33".into(), data),
                    ("34".into(), data),
                ];
                let (other, serial) = probe_unit(item, unit, body.style, &functions, saved)?;
                assert_eq!(other, probes);
                if data == 1 {
                    check_pad(&serial, "32", "SCLK", "input");
                    check_pad(&serial, "33", "MOSI", "input");
                    check_reserved(saved, &serial, &["2", "3", "18", "19", "34"])?;
                } else {
                    check_pad(&serial, "31", "SA0", "input");
                    check_pad(&serial, "32", "SCL", "input");
                    check_pad(&serial, "33", "SDA_IN", "input");
                    check_pad(&serial, "34", "SDA_OUT", "output");
                }
            }
        }
        DOG => {
            check_backlight(item, saved, body)?;
            check_pad(body, "31", "SDA", "bidirectional");
            let (i2c_probes, i2c) = probe_unit(item, unit, body.style, &[("28".into(), 1)], saved)?;
            assert_eq!(i2c_probes, probes);
            check_pad(&i2c, "28", "A2", "input");
            let (other, spi) = probe_unit(item, unit, body.style, &[("31".into(), 1)], saved)?;
            assert_eq!(other, probes);
            check_pad(&spi, "31", "SI", "input");
        }
        _ => modules::check(item, probes, body, saved)?,
    }
    Ok(())
}

#[test]
fn cern_display_pads_and_reserved_contacts_survive_reload() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("display.tsm");
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/LEDs & Displays.kicad_sym");
    let mut counts = (0, 0, 0);
    for item in files::load(&path, None)? {
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(item.name);
        };
        let name = item.name.as_str();
        if !is_display(name) || symbol.pins.is_empty() {
            continue;
        }
        counts.0 += 1;
        let units = symbol.pins.iter().map(|p| p.unit).max().unwrap_or(1);
        for unit in 1..=units {
            let (probes, body) = probe_unit(&item, unit, 1, &[], &saved)?;
            counts.1 += 1;
            counts.2 += probes.len();
            assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
            check_display_pins(&item, unit, &probes, &body, &saved)?;
            let (alternative, drawing) = probe_unit(&item, unit, 2, &[], &saved)?;
            assert_eq!(alternative, probes, "{name}");
            assert_eq!(body.pins, drawing.pins, "{name}");
            check_artwork(name, unit, &drawing);
            check_display_pins(&item, unit, &alternative, &drawing, &saved)?;
        }
    }
    assert_eq!(counts, (28, 34, 440));
    Ok(())
}
