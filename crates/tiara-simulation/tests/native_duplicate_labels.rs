//! Optional native examples with repeated captions.
//!
//! Edit and reopen the circuits in memory, leaving the installation untouched.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use tiara_circuit::schematic_document::{Document, Part, Sheet};
use tiara_circuit::schematic_file::{
    TransientIntegration, TransientIntegrationMethod, Tsc, read_bytes_with_symbols,
    read_with_symbols,
};
use tiara_circuit::spice_netlist::{
    Analysis, Netlist, TransientInitialState, native_operating_point, native_transient, node_at,
    voltage_outputs,
};
use tiara_circuit::symbol_library::SymbolLibrary;
use tiara_format_ports::Export;
use tiara_simulation::dc_solver::{operating_point, transient_with_integration};

fn library() -> SymbolLibrary {
    SymbolLibrary::at(std::env::var_os("TIARA_TINA_HOME").map(PathBuf::from))
}

fn example(relative: &str) -> Option<Document> {
    let root = std::env::var_os("TIARA_EXAMPLES")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("TIARA_TINA_HOME").map(|p| PathBuf::from(p).join("Examples"))
        })?;
    let path = root.join(relative);
    Some(
        read_with_symbols(&path, &mut library())
            .unwrap_or_else(|why| panic!("{}: {why}", path.display())),
    )
}

fn captions(doc: &Document) -> Vec<(&str, &str)> {
    doc.parts()
        .iter()
        .map(|p| (p.kind.as_str(), p.label.as_str()))
        .collect()
}

fn reopen(doc: &Document) -> Result<Document, Box<dyn std::error::Error>> {
    let mut bytes = vec![];
    Tsc.export(doc, &mut bytes)?;
    let restored = read_bytes_with_symbols(&bytes, &mut library())?;
    assert_eq!(captions(&restored), captions(doc));
    Ok(restored)
}

// Each example has at most one element of each kind per ordered node pair.
// Check the association as well as uniqueness so a name swap is detectable.
fn references(deck: &Netlist, expected: usize) -> BTreeMap<(char, &str, &str), &str> {
    let mut names = BTreeSet::new();
    let mut refs = BTreeMap::new();
    for line in &deck.lines {
        let fields: Vec<_> = line.split_whitespace().collect();
        let [name, a, b, ..] = fields.as_slice() else {
            panic!("Missing terminals: {line}")
        };
        assert!(names.insert(name.to_ascii_uppercase()), "Duplicate {name}");
        let kind = name.chars().next().unwrap_or_default();
        assert!(refs.insert((kind, *a, *b), *name).is_none());
    }
    assert_eq!(refs.len(), expected);
    refs
}

fn contacts(doc: &Document, part: &Part) -> [String; 2] {
    let places = part.pin_places();
    let [a, b] = places.as_slice() else {
        panic!("Expected two contacts on {}", part.label)
    };
    [a, b].map(|(_, pt)| node_at(doc, *pt).unwrap_or_else(|| panic!("Disconnected {}", part.label)))
}

fn check_linsys(doc: &Document, deck: &Netlist, bridge_ohms: f64) -> Result<(), String> {
    let solution = operating_point(deck).map_err(|why| why.to_string())?;
    let source = doc
        .parts()
        .iter()
        .find(|p| p.kind == "VS")
        .ok_or("Missing source")?;
    let [supply, ground] = contacts(doc, source);
    assert_eq!(ground, "0");
    // Identify F1 and F2 by the two feed resistors, independently of
    // SPICE name allocation, record order and the actual node numbers.
    let feed = |label: &str| {
        doc.parts()
            .iter()
            .filter(|p| p.label == label)
            .find_map(|r| {
                let [a, b] = contacts(doc, r);
                if a == supply {
                    Some(b)
                } else if b == supply {
                    Some(a)
                } else {
                    None
                }
            })
            .unwrap_or_else(|| panic!("Missing {label} feed"))
    };
    let first = feed("R2");
    let second = feed("R1");
    assert_ne!(first, second);
    // Nodal admittances in mS. Both nodes have a 1 kΩ return. The
    // 2 kΩ feed supplies F1 while the 1 kΩ feed supplies F2.
    let link = 1000.0 / bridge_ohms;
    let a = 1.5 + link;
    let b = 2.0 + link;
    let determinant = a.mul_add(b, -link * link);
    let f1 = 5.0 * (0.5_f64.mul_add(b, link)) / determinant;
    let f2 = 5.0 * (0.5_f64.mul_add(link, a)) / determinant;
    for (node, expected) in [(supply, 5.0), (first, f1), (second, f2)] {
        let volts = solution
            .column(&format!("V({node})"))
            .ok_or("Missing voltage")?;
        assert!((volts[0] - expected).abs() < 1e-10);
    }
    Ok(())
}

#[test]
fn original_linsys_preserves_f1_f2_and_the_link_identity_through_an_edit() {
    let Some(doc) = example("Interpreter/LINSYS.TSC") else {
        return;
    };
    let count = |label: &str| doc.parts().iter().filter(|p| p.label == label).count();
    assert_eq!((count("R1"), count("R2")), (3, 2));
    let initial = native_operating_point(&doc, "Linear system").unwrap();
    let names = references(&initial, 6);
    check_linsys(&doc, &initial, 2000.0).unwrap();
    let source = doc.parts().iter().find(|p| p.kind == "VS").unwrap();
    let [supply, _] = contacts(&doc, source);
    let bridge = doc
        .parts()
        .iter()
        .find(|p| p.label == "R2" && !contacts(&doc, p).contains(&supply))
        .unwrap();
    let mut sheet = Sheet::holding(doc.clone());
    sheet.set_value(bridge.id, "4k");
    let reopened = reopen(sheet.document()).unwrap();
    for edited in [sheet.document(), &reopened] {
        assert_eq!(captions(edited), captions(&doc));
        let deck = native_operating_point(edited, "Edited link").unwrap();
        assert_eq!(references(&deck, 6), names);
        check_linsys(edited, &deck, 4000.0).unwrap();
    }
}

// Response of the loaded three-section high-pass ladder to a unit ramp.
// With x = sRC, H(x) = x³/(1 + 5x + 6x² + x³). The dimensionless poles
// are minus the reciprocal eigenvalues of the three-node capacitor matrix.
fn ramp(seconds: f64) -> f64 {
    if seconds <= 0.0 {
        return 0.0;
    }
    let tau = 27_000.0 * 4.7e-9;
    let mut response = 0.0;
    for odd in [1.0, 3.0, 5.0] {
        let angle = odd * std::f64::consts::PI / 7.0;
        let pole = -0.5 / (1.0 - angle.cos());
        let derivative = 3.0_f64.mul_add(pole, 12.0).mul_add(pole, 5.0);
        response = (pole / derivative).mul_add((pole * seconds / tau).exp(), response);
    }
    tau * response
}

#[test]
fn original_phase_shift_network_solves_all_three_sections_and_reopens() {
    let Some(doc) = example("MEAS/Analog/05 - BJT oscillator/Phase shift network.TSC") else {
        return;
    };
    for label in ["R", "C"] {
        assert_eq!(doc.parts().iter().filter(|p| p.label == label).count(), 3);
    }
    // At equilibrium the first capacitor carries the 2.5 V source bias.
    let initial_state = TransientInitialState::OperatingPoint;
    let integration = Some(TransientIntegration {
        method: TransientIntegrationMethod::Gear,
        order: 2,
    });
    let request = Analysis::TransientConfigured {
        step: "1u".into(),
        start: "0".into(),
        stop: "52m".into(),
        max_step: None,
        initial_state,
        integration,
    };
    let deck = native_transient(&doc, "Phase shift", request.clone()).unwrap();
    let reopened = reopen(&doc).unwrap();
    let restored = native_transient(&reopened, "Phase shift", request).unwrap();
    assert_eq!(references(&deck, 7), references(&restored, 7));
    let outputs = voltage_outputs(&reopened).unwrap();
    assert_eq!(outputs.len(), 1);
    assert_eq!(outputs[0].name, "Vout");
    let data =
        transient_with_integration(&restored, 1e-6, 0.052, initial_state, integration).unwrap();
    let time = data.column("time").unwrap();
    let volts = data.column(&outputs[0].expression()).unwrap();
    assert_eq!(time.len(), 52_001);
    // The 10 Hz square drive rises from its midpoint in 1 ms, then
    // falls through 5 V between 49 and 51 ms. Superpose four ramps.
    for (&t, &v) in time.iter().zip(&volts) {
        let expected = 2500.0 * (ramp(t) - ramp(t - 0.001) - ramp(t - 0.049) + ramp(t - 0.051));
        assert!((v - expected).abs() < 1e-4, "{t}: {v} vs {expected}");
    }
}
