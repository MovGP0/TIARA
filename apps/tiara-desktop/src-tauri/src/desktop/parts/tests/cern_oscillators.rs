use super::{Fixture, files, wiring::probe_unit, wiring::verify_wired_styles};
use std::path::Path;

#[test]
fn cern_oscillator_outputs_stay_distinct_from_control_and_supply_pads() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Crystals & Oscillators.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("oscillators.tsm");
    // Ordered by physical pad, independently of symbol drawing order.
    for (name, expected) in [
        (
            "LTC6909",
            "V+A GND PH0 PH1 OUT1 OUT2 OUT3 OUT4 OUT5 OUT6 OUT7 OUT8 V+D MOD PH2 SET",
        ),
        ("Oscillator 1V+ 2 CLK 3GND", "V+ CLK GND"),
        ("Oscillator ABRACON_AOCJY4A", "CTRLV VREF VDD RF_OUT GND"),
    ] {
        let item = items.iter().find(|i| i.name == name).ok_or(name)?;
        let body = if name == "Oscillator ABRACON_AOCJY4A" {
            probe_unit(item, 1, 1, &[], &saved)?.1
        } else {
            verify_wired_styles(item, 1, &saved)?
        };
        assert_eq!(body.pins.len(), expected.split_whitespace().count());
        for (index, label) in expected.split_whitespace().enumerate() {
            let number = (index + 1).to_string();
            let pin = body.terminal(&number).ok_or(label)?;
            let role = match label {
                "V+" | "V+A" | "V+D" | "VDD" | "GND" => "power_in",
                "CLK" | "RF_OUT" => "output",
                "VREF" => "passive",
                _ if label.starts_with("OUT") => "tri_state",
                _ => "input",
            };
            assert_eq!(
                (pin.name.as_str(), pin.electrical.as_str()),
                (label, role),
                "{name} pad {number}"
            );
        }
    }
    Ok(())
}
