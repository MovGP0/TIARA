use super::*;

#[test]
fn generated_dividers_keep_values_independent_of_labels() -> Result<(), Box<dyn std::error::Error>>
{
    for inline in [false, true] {
        let bytes = divider::generated_divider("0.003", inline)?;
        let project = Proteus.import(&bytes)?;
        assert_eq!(project.manifest()?.file_version, 830);
        let source = project.schematic()?;
        let [generator] = source.generators.as_slice() else {
            return Err("Missing generator".into());
        };
        assert_eq!(generator.label.text, "24V");
        assert_eq!(generator.dc_value(), Some("0.003"));
        assert_eq!(generator.property_block.is_none(), inline);
        assert_eq!(generator.wires[1] != 0, inline);
        let report = inspect(&source)?;
        assert_eq!(report.nets, ["", "", "GND"]);
        assert_eq!(report.devices.len(), 4 + usize::from(inline));
    }
    Ok(())
}

use crate::Workspace;
use serde_json::{Value, json};
type ResultTest = Result<(), Box<dyn std::error::Error>>;

pub(super) fn verify_sources(
    state: &Mutex<Workspace>,
    picker: &super::tests::Picker,
    dir: &Path,
    invoke: impl Fn(&str, &Value) -> Result<Value, String>,
) -> ResultTest {
    for (inline, drive, value) in [
        (false, "voltage", "3.3"),
        (true, "inject", "0.003"),
        (false, "sink", "0.003"),
        (true, "voltage", "-6"),
    ] {
        let path = dir.join(format!("drive-{drive}-{inline}.pdsprj"));
        let original = divider::generated_divider(value, inline)?;
        std::fs::write(&path, &original)?;
        picker
            .0
            .lock()
            .map_err(|_| "picker")?
            .push(Some(path.clone()));
        let owner = state
            .lock()
            .map_err(|_| "lock")?
            .active_mut()
            .interactive_owner();
        let report = invoke("open_proteus", &json!({"owner":owner}))?;
        let device = 3 + usize::from(inline);
        assert_eq!(
            report["dc"],
            json!([{"device":device,"label":"24V","ground":2,"output":0,"inline":inline}])
        );
        assert_eq!(report["devices"][device]["value"], value);
        let token = &report["session"];
        assert!(invoke("convert_proteus", &json!({"session":token})).is_err());
        for assignment in [
            json!({"device":0,"drive":drive}),
            json!({"device":device,"drive":"ac"}),
            json!({"device":device,"drive":drive,"value":"1000"}),
        ] {
            assert!(
                invoke(
                    "convert_proteus",
                    &json!({"session":token,"dcSources":[assignment]})
                )
                .is_err()
            );
        }
        let args = json!({"session":token,"dcSources":[{"device":device,"drive":drive}]});
        let native = invoke("convert_proteus", &args)?;
        assert_eq!(native["parts"].as_array().ok_or("parts")?.len(), device + 1);
        assert!(invoke("convert_proteus", &args).is_err());
        let target = path.with_extension("tsc");
        {
            let mut guard = state.lock().map_err(|_| "lock")?;
            let editor = guard.active_mut();
            editor.save(&target)?;
            editor.open(&target)?;
            drop(guard);
        }
        let result = invoke(
            "analysis_run",
            &json!({"request":{"type":"operatingPoint"}}),
        )?;
        let level = value.parse::<f64>()?;
        let resistance = if inline {
            1. / (1. / 3000. + 1. / (1000. + 2000.))
        } else {
            1000. + 2000.
        };
        let supply = match drive {
            "inject" => level * resistance,
            "sink" => -level * resistance,
            _ => level,
        };
        check_results(&target, &result["table"], supply, inline)?;
        assert_eq!(std::fs::read(path)?, original);
    }
    Ok(())
}

fn check_results(path: &Path, table: &Value, supply: f64, inline: bool) -> ResultTest {
    use tiara_circuit::{schematic_file, spice_netlist, symbol_library::SymbolLibrary};
    let doc = schematic_file::read_with_symbols(path, &mut SymbolLibrary::default())?;
    let node = |label: &str, pin: &str| {
        let part = doc.parts().iter().find(|p| p.label == label)?;
        let (_, point) = part.pin_places().into_iter().find(|p| p.0 == pin)?;
        spice_netlist::node_at(&doc, point)
    };
    if inline {
        assert_eq!(node("R3", "1"), node("R1", "1"));
    }
    assert_eq!(node("R2", "2").as_deref(), Some("0"));
    for (pin, expected) in [("1", supply), ("2", supply * 2000. / (1000. + 2000.))] {
        let id = node("R1", pin).ok_or("Missing resistor contact")?;
        let name = format!("V({id})");
        let index = table["columns"]
            .as_array()
            .and_then(|names| names.iter().position(|v| v == &name))
            .ok_or("Voltage column")?;
        let actual = table["rows"][0][index].as_f64().ok_or("Voltage value")?;
        assert!(
            (actual - expected).abs() < 1e-8,
            "{name} expected {expected}, got {actual}: {table}"
        );
    }
    Ok(())
}
