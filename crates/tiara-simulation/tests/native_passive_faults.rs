//! Compare a native divider, including saved startup and losses, with
//! independent SPICE controls. All records are created and edited in memory.
use std::collections::BTreeMap;
use tiara_circuit::{
    schematic_document::{Document, Point, Sheet, WireKind},
    schematic_file::{self, ComponentFault, Tsc},
    spice_netlist::{
        Analysis, Netlist, TransientInitialState, native_operating_point, native_transient, node_at,
    },
    symbol_library::{DEFAULT_LIBRARY, SymbolLibrary, native_fallback},
};
use tiara_format_ports::{Export, ExportMapper, ImportMapper};
use tiara_simulation::dc_solver::{operating_point, transient_with_initial_state};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
const OUTPUT: Point = Point::new(20, 20);

fn scalar(bytes: &mut Vec<u8>, value: &str, option: Option<u8>) -> Result {
    bytes.push(0); // Property state
    bytes.extend(value.parse::<f64>()?.to_le_bytes());
    bytes.extend(option);
    bytes.extend(u16::try_from(value.len() + 1)?.to_le_bytes());
    bytes.extend(value.bytes());
    bytes.push(0);
    Ok(())
}

// Only replace a known stock suffix. This keeps the assertion independent
// of label lengths and leaves the nominal value and tolerance alone.
fn suffix(kind: &str, configured: bool, mode: u8) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let value = |text| if configured { text } else { "0" };
    match kind {
        "R" => scalar(&mut bytes, "1", None)?,
        "C" => scalar(&mut bytes, value("1000"), Some(u8::from(!configured)))?,
        "L" => scalar(&mut bytes, value("10"), None)?,
        _ => {}
    }
    if kind != "R" {
        let initial = if matches!(kind, "C" | "ChargedCapacitor") {
            "2"
        } else {
            "0.01"
        };
        scalar(&mut bytes, value(initial), Some(0))?;
    }
    if matches!(kind, "R" | "C" | "L") {
        let warm = kind == "R" && configured;
        bytes.extend([0, u8::from(warm)]);
        scalar(&mut bytes, if warm { "37" } else { "0" }, None)?;
        scalar(&mut bytes, if warm { "0.01" } else { "0" }, None)?;
        scalar(&mut bytes, "0", None)?;
        if kind == "R" {
            scalar(&mut bytes, "0", None)?;
        }
        scalar(&mut bytes, "100", None)?;
        if kind != "R" {
            scalar(&mut bytes, if kind == "C" { "1" } else { "10" }, None)?;
        }
    }
    bytes.extend([0, mode]);
    Ok(bytes)
}

fn divider(kind: &str, mode: u8) -> Result<Document> {
    // The energy-storage classes use the same two horizontal test terminals.
    let mut symbols = SymbolLibrary::holding(
        DEFAULT_LIBRARY,
        BTreeMap::from([
            (
                "37".into(),
                native_fallback(0x020b).ok_or("Missing capacitor")?.clone(),
            ),
            (
                "38".into(),
                native_fallback(0x020c).ok_or("Missing inductor")?.clone(),
            ),
        ]),
    );
    let mut sheet = Sheet::holding(schematic_file::new_document()?);
    let (tag, nominal) = match kind {
        "R" => (0x020a, "1000"),
        "C" => (0x020b, "1u"),
        "L" => (0x020c, "10m"),
        "ChargedCapacitor" => (0x0226, "1u"),
        "EnergyStoringInductor" => (0x0227, "10m"),
        _ => return Err("Unknown passive".into()),
    };
    for (name, at, value) in [
        (kind, OUTPUT, nominal),
        ("R", Point::new(10, 20), "100"),
        ("VS", Point::new(10, 10), "10"),
        ("GND", Point::new(25, 10), ""),
    ] {
        schematic_file::place_stock(&mut sheet, &mut symbols, name, at, value)?;
    }
    for (from, to) in [
        ((10, 10), (10, 20)),
        ((15, 20), (20, 20)),
        ((25, 20), (25, 10)),
        ((15, 10), (25, 10)),
    ] {
        sheet.draw_wire(
            Point::new(from.0, from.1),
            Point::new(to.0, to.1),
            WireKind::Wire,
        );
    }
    let mut container = Tsc.to_record(sheet.document())?;
    let record = container
        .records
        .iter_mut()
        .find(|r| r.tag == tag)
        .ok_or("Missing test device")?;
    let original = suffix(kind, false, 0)?;
    assert!(
        record.data.ends_with(&original),
        "{kind} stock fields changed"
    );
    record.data.truncate(record.data.len() - original.len());
    record.data.extend(suffix(kind, true, mode)?);
    let mut bytes = Vec::new();
    Tsc.export(&Tsc.to_model(&container)?, &mut bytes)?;
    Ok(schematic_file::read_bytes_with_symbols(
        &bytes,
        &mut symbols,
    )?)
}

fn control(kind: &str, mode: ComponentFault) -> Netlist {
    let mut lines = vec!["Vref 1 0 10".into(), "Rfeed 1 2 100".into()];
    match (kind, mode) {
        ("R", ComponentFault::Open) => lines.push("Rtest 2 0 1e9".into()),
        ("R", ComponentFault::Short) => lines.push("Rtest 2 0 1e-6".into()),
        (_, ComponentFault::Open) => {} // Remove the device entirely.
        (_, ComponentFault::Short) => lines.push("Vsense 2 0 0".into()),
        // 1 kΩ at 27 °C, raised by 1% per degree to 37 °C.
        ("R", ComponentFault::Normal) => lines.push("Rtest 2 0 1100".into()),
        ("C", ComponentFault::Normal) => {
            lines.push("Rleak 2 0 1000".into());
            lines.push("Ctest 2 0 1u IC=2".into());
        }
        ("L", ComponentFault::Normal) => {
            lines.push("Rwinding 2 3 10".into());
            lines.push("Ltest 3 0 10m IC=0.01".into());
        }
        ("ChargedCapacitor", ComponentFault::Normal) => lines.push("Ctest 2 0 1u IC=2".into()),
        (_, ComponentFault::Normal) => lines.push("Ltest 2 0 10m IC=0.01".into()),
    }
    Netlist {
        lines,
        ..Netlist::default()
    }
}

fn compare(document: &Document, reference: &Netlist, branch: &str) -> Result {
    let column = format!(
        "V({})",
        node_at(document, OUTPUT).ok_or("Missing midpoint")?
    );
    let native = native_operating_point(document, "Fault divider")?;
    let card = native
        .lines
        .iter()
        .find(|line| line.split_whitespace().next() == Some(branch))
        .ok_or_else(|| format!("Missing {branch} in {:?}", native.lines))?;
    if branch.starts_with('R') {
        // The finite fault resistor still produces noise at the device
        // temperature, even though its resistance bypasses TC1.
        let temperature = card
            .split_whitespace()
            .find_map(|field| field.strip_prefix("TEMP="))
            .ok_or("Missing resistor noise temperature")?
            .parse::<f64>()?;
        assert_eq!(temperature.to_bits(), 37_f64.to_bits());
    }
    let expected = operating_point(reference)?
        .column("V(2)")
        .ok_or("Missing reference output")?[0];
    let actual = operating_point(&native)?
        .column(&column)
        .ok_or("Missing native output")?[0];
    assert!(
        (actual - expected).abs() < 1e-10,
        "{branch}: {actual} vs {expected}"
    );
    let request = Analysis::TransientConfigured {
        step: "1u".into(),
        stop: "10u".into(),
        start: "0".into(),
        max_step: None,
        initial_state: TransientInitialState::Saved,
        integration: None,
    };
    let transient = native_transient(document, "Saved energy", request)?;
    let run = |deck: &Netlist| {
        transient_with_initial_state(deck, 1e-6, 10e-6, TransientInitialState::Saved)
    };
    let samples = run(&transient)?
        .column(&column)
        .ok_or("Missing native trace")?;
    let target = run(reference)?
        .column("V(2)")
        .ok_or("Missing reference trace")?;
    assert_eq!(samples.len(), target.len());
    assert!(samples.len() > 1);
    for (actual, expected) in samples.iter().zip(target) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "{branch}: {actual} vs {expected}"
        );
    }
    Ok(())
}

#[test]
fn insertion_bypasses_only_the_faulted_device_and_restores_its_state() -> Result {
    for kind in ["R", "C", "L", "ChargedCapacitor", "EnergyStoringInductor"] {
        for (byte, fault) in [(1, ComponentFault::Open), (2, ComponentFault::Short)] {
            let mut document = divider(kind, byte)?;
            let device = document
                .parts()
                .iter()
                .find(|p| p.at == OUTPUT)
                .ok_or("Missing device")?;
            let label = device.label.clone();
            let id = device.id;
            let stored = device.native_storage_startup();
            assert_eq!(device.component_fault(), Some(fault));
            for enabled in [false, true, false] {
                document.set_faults_enabled(enabled);
                let current = document
                    .parts()
                    .iter()
                    .find(|p| p.id == id)
                    .ok_or("Lost device")?;
                assert_eq!(current.label, label);
                assert_eq!(current.component_fault(), Some(fault));
                assert_eq!(current.native_storage_startup(), stored);
                let mode = if enabled {
                    fault
                } else {
                    ComponentFault::Normal
                };
                let branch = match (kind, mode) {
                    ("R", _) | (_, ComponentFault::Normal) => label.clone(),
                    (_, ComponentFault::Open) => format!("I_TIARA_OPEN_{label}"),
                    (_, ComponentFault::Short) => format!("V_TIARA_SHORT_{label}"),
                };
                compare(&document, &control(kind, mode), &branch)?;
            }
        }
    }
    Ok(())
}
