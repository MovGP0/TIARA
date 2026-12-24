use super::*;
use tiara_circuit::{proteus, spice_netlist, symbol_library::SymbolLibrary};
type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn anonymous_meter_with_reversed_contacts_preserves_the_connection() -> TestResult {
    for reversed in [true, false] {
        let bytes = divider::metered_divider("100M", reversed)?;
        let project = Proteus.import(&bytes)?;
        assert_eq!(project.manifest()?.file_version, 830);
        let source = project.schematic()?;
        let report = inspect(&source)?;
        let meter = &report.devices[3];
        assert_eq!(meter.model, Ok("Voltmeter"));
        assert_eq!(meter.reference, "");
        assert_eq!(meter.pins[0].name, "-");
        assert_eq!(meter.pins[0].net, Some(if reversed { 1 } else { 2 }));
        assert_eq!(meter.pins[1].name, "+");
        let doc = proteus::to_native(&source, &mut SymbolLibrary::default())?;
        let outputs = spice_netlist::voltage_outputs(&doc)?;
        let [probe] = outputs.as_slice() else {
            return Err("Missing voltmeter".into());
        };
        assert_eq!(probe.name, "VM1");
        assert_eq!(probe.node == "0", reversed);
        assert_ne!(probe.reference == "0", reversed);
    }
    Ok(())
}

use crate::Workspace;
use serde_json::{Value, json};

pub(super) fn verify(
    state: &Mutex<Workspace>,
    picker: &super::tests::Picker,
    dir: &Path,
    invoke: impl Fn(&str, &Value) -> Result<Value, String>,
) -> TestResult {
    for (index, (load, ohms, reversed)) in [
        ("", f64::INFINITY, false),
        ("100M", 1e8, false),
        ("100000000", 1e8, true),
        ("100m", 0.1, false),
    ]
    .into_iter()
    .enumerate()
    {
        let path = dir.join(format!("meter-{index}.pdsprj"));
        let original = divider::metered_divider(load, reversed)?;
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
        let meter = &report["devices"][3]["meter"];
        assert_eq!(meter["name"], "VM1");
        assert_eq!(
            meter["shunt"],
            if load.is_empty() {
                Value::Null
            } else {
                json!(["RVM1", load])
            }
        );
        let native = invoke("convert_proteus", &json!({"session":report["session"]}))?;
        assert_eq!(
            native["parts"].as_array().ok_or("parts")?.len(),
            5 + usize::from(!load.is_empty())
        );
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
        let actual = reading(&target, &result["table"])?;
        let table = &result["table"];
        let leg = (1.0 / 1e8 + ohms.recip()).recip();
        let expected = if reversed { -9.0 } else { 9.0 } * leg / (1e8 + leg);
        assert!(
            (actual - expected).abs() < 1e-6 * expected.abs(),
            "{load}: {actual} vs {expected}, {table}"
        );
        assert_eq!(std::fs::read(path)?, original);
    }
    Ok(())
}

pub(super) fn reading(target: &Path, table: &Value) -> Result<f64, Box<dyn std::error::Error>> {
    let doc =
        tiara_circuit::schematic_file::read_with_symbols(target, &mut SymbolLibrary::default())?;
    let outputs = spice_netlist::voltage_outputs(&doc)?;
    let [probe] = outputs.as_slice() else {
        return Err("Expected one voltage output".into());
    };
    assert_eq!(probe.name, "VM1");

    let voltage = |node: &str| {
        if node == "0" {
            return Some(0.0);
        }
        let name = format!("V({node})");
        let index = table["columns"]
            .as_array()?
            .iter()
            .position(|v| v == &name)?;
        table["rows"][0][index].as_f64()
    };
    let actual = voltage(&probe.node).ok_or("positive pin")?
        - voltage(&probe.reference).ok_or("negative pin")?;

    Ok(actual)
}
