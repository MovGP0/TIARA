use super::{Asset, Fixture, files, wiring::probe_unit};
use std::path::Path;
use tiara_core::{electrical_rules::ElectricalRulesSettings, rules_check};
use tiara_parts::drawing::Drawing;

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
        if !(name.starts_with("DS_") || name.starts_with("7-Segment ")) || symbol.pins.is_empty() {
            continue;
        }
        counts.0 += 1;
        let units = symbol.pins.iter().map(|p| p.unit).max().unwrap_or(1);
        for unit in 1..=units {
            let (probes, body) = probe_unit(&item, unit, 1, &[], &saved)?;
            counts.1 += 1;
            counts.2 += probes.len();
            match name {
                "DS_BURROUGHS_B-5440" => {
                    check_reserved(&saved, &body, &["6", "8", "11", "15", "16"])?;
                }
                "DS_PHILIPS_ZM1000" => {
                    check_pad(&body, "7", "PR", "passive");
                    check_reserved(&saved, &body, &["3", "6"])?;
                }
                "DS_LASCAR_SP200" => {
                    check_pad(&body, "7", "RI", "input");
                    check_pad(&body, "8", "RO", "output");
                    check_pad(&body, "10", "COM", "output");
                    check_pad(&body, "3", "GND", "power_in");
                    check_reserved(&saved, &body, &["2"])?;
                }
                MIDAS => {
                    assert_eq!(body.grid_nm, 1_270_000);
                    check_pad(&body, "8", "VDD", "power_in");
                    check_pad(&body, "10", "VDDIO", "power_in");
                    check_pad(&body, "13", "SDA", "bidirectional");
                    let (other, regulated) =
                        probe_unit(&item, unit, 1, &[("8".into(), 1)], &saved)?;
                    assert_eq!(other, probes);
                    check_pad(&regulated, "8", "VDD_OUT", "power_out");
                }
                OLED => {
                    check_reserved(&saved, &body, &["2", "3", "18", "19"])?;
                    check_pad(&body, "33", "D1", "input");
                    // KiCad orders alternatives alphabetically for each pad.
                    for (clock, data, control) in [(2, 1, 0), (1, 2, 1)] {
                        let functions = [
                            ("31".into(), control),
                            ("32".into(), clock),
                            ("33".into(), data),
                            ("34".into(), data),
                        ];
                        let (other, serial) = probe_unit(&item, unit, 1, &functions, &saved)?;
                        assert_eq!(other, probes);
                        if data == 1 {
                            check_pad(&serial, "32", "SCLK", "input");
                            check_pad(&serial, "33", "MOSI", "input");
                            check_reserved(&saved, &serial, &["2", "3", "18", "19", "34"])?;
                        } else {
                            check_pad(&serial, "31", "SA0", "input");
                            check_pad(&serial, "32", "SCL", "input");
                            check_pad(&serial, "33", "SDA_IN", "input");
                            check_pad(&serial, "34", "SDA_OUT", "output");
                        }
                    }
                }
                DOG => {
                    check_pad(&body, "31", "SDA", "bidirectional");
                    let (i2c_probes, i2c) =
                        probe_unit(&item, unit, 1, &[("28".into(), 1)], &saved)?;
                    assert_eq!(i2c_probes, probes);
                    check_pad(&i2c, "28", "A2", "input");
                    let (other, spi) = probe_unit(&item, unit, 1, &[("31".into(), 1)], &saved)?;
                    assert_eq!(other, probes);
                    check_pad(&spi, "31", "SI", "input");
                }
                _ => {}
            }
        }
    }
    assert_eq!(counts, (28, 34, 440));
    Ok(())
}
