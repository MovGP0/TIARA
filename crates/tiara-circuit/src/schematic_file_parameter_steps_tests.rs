use super::{AXIS_TAG, axes, read};
use crate::global_parameters::GlobalParameterRow;
use crate::schematic_document::{Point, Sheet};
use crate::schematic_file::{Error, checked, decode, decode_container, encode_container, header};

const RLC: &str = "1st Steps/RLC_1.TSC";

fn example(relative: &str) -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("TIARA_EXAMPLES"))
            .to_path_buf()
            .join(relative),
    )
    .unwrap()
}

#[test]
fn saved_parameter_steps_decode_component_order_and_sweep_modes() {
    for (path, expected) in [
        (RLC, (3, false)),
        (
            "Parameter Stepping/RLC_1 Combinational Paremeter Stepping.TSC",
            (6, false),
        ),
        (
            "Parameter Stepping/RLC_1 Parallel Parameter Stepping.TSC",
            (3, false),
        ),
        (
            "Parameter Stepping/RLC_1 Combinational Stepping with Separate Cases in Diagrams.TSC",
            (3, true),
        ),
    ] {
        let document = decode(&example(path)).unwrap();
        let steps = read(&document).unwrap().unwrap();
        assert_eq!((steps.count, steps.separate), expected, "{path}");
        let resistor = document
            .parts()
            .iter()
            .find(|part| part.kind == "R")
            .unwrap()
            .id;
        let cap = document
            .parts()
            .iter()
            .find(|part| part.kind == "C")
            .unwrap()
            .id;
        let first = steps.case(0).unwrap();
        let second = steps.case(1).unwrap();
        let last = steps.case(steps.count - 1).unwrap();
        assert_eq!(first.components[&resistor].to_bits(), 100.0_f64.to_bits());
        if path == RLC {
            assert_eq!(second.components[&resistor].to_bits(), 600.0_f64.to_bits());
            assert_eq!(last.components[&resistor].to_bits(), 1_100.0_f64.to_bits());
            assert!(!first.components.contains_key(&cap));
        } else if steps.parallel {
            assert_eq!(second.components[&resistor].to_bits(), 200.0_f64.to_bits());
            assert_eq!(first.components[&cap].to_bits(), 500e-12_f64.to_bits());
            assert_eq!(last.components[&cap].to_bits(), 2e-9_f64.to_bits());
        } else {
            assert_eq!(
                first.components[&cap].to_bits(),
                second.components[&cap].to_bits()
            );
            assert!(last.components[&cap] > first.components[&cap]);
            assert_eq!(last.components[&resistor].to_bits(), 1_100.0_f64.to_bits());
        }
    }
}

#[test]
fn saved_parameter_steps_compile_nodal_and_transient_cases_without_unit_drive() {
    use crate::spice_netlist::{Analysis, Sweep, native_stepped_analysis};
    let mut symbols = crate::symbol_library::SymbolLibrary::at(None);
    let bytes = example(RLC);
    let document = crate::schematic_file::decode_with_symbols(&bytes, Some(&mut symbols)).unwrap();
    let source = document.parts().iter().find(|p| p.kind == "VG").unwrap().id;
    let mut sheet = Sheet::holding(document);
    let signal = crate::schematic_file::GeneratorSignal {
        kind: crate::schematic_file::GeneratorSignalKind::Sine,
        values: vec!["2".into(), "1000".into(), "0".into()],
    };
    assert!(
        sheet
            .set_properties_with_signal(source, "Source".into(), "3".into(), Some(&signal))
            .unwrap()
    );
    let document = sheet.document();
    let before = checked::encode(document).unwrap().0;
    let analyses = [
        Analysis::OperatingPoint,
        Analysis::Ac {
            sweep: Sweep::Linear,
            points: 1,
            from: "1000".into(),
            to: "1000".into(),
        },
        Analysis::Transient {
            step: "1u".into(),
            stop: "10u".into(),
            start: "0".into(),
        },
    ];
    for analysis in &analyses {
        let cases = native_stepped_analysis(document, "RLC", analysis, None)
            .unwrap()
            .unwrap();
        assert_eq!(cases.len(), 3);
        for ((label, deck), resistance) in cases.iter().zip([100.0, 600.0, 1100.0]) {
            assert!(label.contains("R = "), "{label}");
            assert!(
                deck.lines
                    .iter()
                    .any(|card| card.starts_with("R ")
                        && card.ends_with(&format!(" {resistance:e}")))
            );
            let source = deck
                .lines
                .iter()
                .find(|line| line.starts_with("V_Source "))
                .unwrap();
            match analysis {
                Analysis::OperatingPoint => assert!(source.ends_with("DC 3e0 AC 0"), "{source}"),
                Analysis::Ac { .. } => {
                    let rms = source
                        .split_whitespace()
                        .nth(6)
                        .unwrap()
                        .parse::<f64>()
                        .unwrap();
                    assert!((rms - std::f64::consts::SQRT_2).abs() < 1e-12, "{source}");
                }
                _ => assert!(source.contains("SIN(3e0 2e0 1e3"), "{source}"),
            }
        }
    }
    assert_eq!(checked::encode(document).unwrap().0, before);
}

#[test]
fn saved_parameter_steps_parallel_uses_shared_count_for_full_ranges() {
    let source = example("Parameter Stepping/RLC_1 Combinational Paremeter Stepping.TSC");
    let mut container = decode_container(&source).unwrap();
    let mode = container
        .records
        .iter_mut()
        .find(|record| record.tag == 0xf280)
        .unwrap();
    mode.data[10] = 1;
    let document = decode(&encode_container(&container).unwrap()).unwrap();
    let steps = read(&document).unwrap().unwrap();
    assert_eq!(steps.count, 2);
    let resistance = document
        .parts()
        .iter()
        .find(|part| part.kind == "R")
        .unwrap()
        .id;
    let capacitance = document
        .parts()
        .iter()
        .find(|part| part.kind == "C")
        .unwrap()
        .id;
    let first = steps.case(0).unwrap();
    let second = steps.case(1).unwrap();
    assert_eq!(first.components[&resistance].to_bits(), 100.0_f64.to_bits());
    assert_eq!(
        second.components[&resistance].to_bits(),
        1_100.0_f64.to_bits()
    );
    assert_eq!(
        first.components[&capacitance].to_bits(),
        100e-12_f64.to_bits()
    );
    assert_eq!(
        second.components[&capacitance].to_bits(),
        1e-9_f64.to_bits()
    );
}

#[test]
fn saved_parameter_steps_logarithmic_uses_geometric_midpoint() {
    let mut container = decode_container(&example(RLC)).unwrap();
    let record = container
        .records
        .iter_mut()
        .find(|record| record.tag == AXIS_TAG)
        .unwrap();
    record.data[2 + 26] = 1;
    let document = decode(&encode_container(&container).unwrap()).unwrap();
    let resistance = document
        .parts()
        .iter()
        .find(|part| part.kind == "R")
        .unwrap()
        .id;
    let steps = read(&document).unwrap().unwrap();
    assert_eq!(steps.count, 3);
    for (index, expected) in [100.0, (100.0_f64 * 1_100.0).sqrt(), 1_100.0]
        .into_iter()
        .enumerate()
    {
        let value = steps.case(index).unwrap().components[&resistance];
        assert!((value - expected).abs() < 1e-10);
    }
}

#[test]
fn saved_parameter_steps_report_unsupported_properties_and_apply_global_axes() {
    let mut container = decode_container(&example(RLC)).unwrap();
    let record = container
        .records
        .iter_mut()
        .find(|record| record.tag == AXIS_TAG)
        .unwrap();
    record.data[6] = 2;
    let document = decode(&encode_container(&container).unwrap()).unwrap();
    assert!(
        matches!(read(&document), Err(why) if why.contains("R: saved Parameter stepping property 2"))
    );

    let record = container
        .records
        .iter_mut()
        .find(|record| record.tag == AXIS_TAG)
        .unwrap();
    record.version = 0x13;
    record.data[2..6].copy_from_slice(&(-1_i32).to_le_bytes());
    record.data.splice(34..34, b"\x05Gain\0".iter().copied());
    let expected = [100.0_f64, 600.0, 1_100.0];
    header::update(
        &mut container.records,
        &[GlobalParameterRow::new("Gain", "3", true)],
    )
    .unwrap();
    let bytes = encode_container(&container).unwrap();
    let document = decode(&bytes).unwrap();
    let steps = read(&document).unwrap().unwrap();
    for (index, gain) in expected.into_iter().enumerate() {
        let case = steps.case(index).unwrap();
        assert_eq!(case.globals["gain"].to_bits(), gain.to_bits());
        assert!(case.components.is_empty());
    }
    assert_eq!(document.global_parameters().rows[0].value, "3");
    assert_eq!(checked::encode(&document).unwrap().0, bytes);

    if let Some(home) = std::env::var_os("TIARA_TINA_HOME") {
        use crate::spice_netlist::{Analysis, Sweep, native_stepped_transfer};
        let mut symbols = crate::symbol_library::SymbolLibrary::at(Some(home.into()));
        let mut sheet = Sheet::holding(
            crate::schematic_file::decode_with_symbols(&bytes, Some(&mut symbols)).unwrap(),
        );
        let resistor = sheet
            .document()
            .parts()
            .iter()
            .find(|part| part.label == "R")
            .unwrap()
            .id;
        sheet.set_value(resistor, "2 * Gain");
        let analysis = Analysis::Ac {
            sweep: Sweep::Linear,
            points: 2,
            from: "10k".into(),
            to: "20k".into(),
        };
        let decks = native_stepped_transfer(sheet.document(), "Global axis", &analysis)
            .unwrap()
            .unwrap();
        for ((_, deck), gain) in decks.cases.iter().zip(expected) {
            let resistance = deck
                .lines
                .iter()
                .find(|line| line.starts_with("R "))
                .unwrap();
            assert!(
                resistance.ends_with(&format!(" {:e}", 2.0 * gain)),
                "{resistance}"
            );
        }
    }
}

#[test]
fn saved_parameter_steps_remap_component_targets_on_write() {
    let source = example(RLC);
    let mut sheet = Sheet::holding(decode(&source).unwrap());
    let resistor = sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.label == "R")
        .unwrap()
        .id;
    let capacitor = sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.label == "C")
        .unwrap()
        .id;
    sheet.select(capacitor, false);
    sheet.delete_selection();
    let extra = sheet.place("R", Point::new(60, 60));
    sheet.set_value(extra, "1k");
    let (saved, _) = checked::encode(sheet.document()).unwrap();
    let reopened = decode(&saved).unwrap();
    let saved_target = reopened
        .parts()
        .iter()
        .find(|part| part.label == "R")
        .unwrap()
        .id;
    assert_eq!(
        read(&reopened)
            .unwrap()
            .unwrap()
            .case(2)
            .unwrap()
            .components[&saved_target]
            .to_bits(),
        1_100.0_f64.to_bits()
    );
    let mut records = decode_container(&saved).unwrap().records;
    let axis_index = records
        .iter()
        .position(|record| record.tag == AXIS_TAG)
        .unwrap();
    assert!(
        axis_index
            > records
                .iter()
                .rposition(|record| record.tag == 0x020a)
                .unwrap()
    );
    let new_component_record = records.remove(axis_index);
    assert_eq!(axes(&new_component_record).unwrap()[0].component, 4);
    assert_eq!(
        new_component_record.data,
        decode_container(&source)
            .unwrap()
            .records
            .into_iter()
            .find(|record| record.tag == AXIS_TAG)
            .unwrap()
            .data
    );

    sheet.select(extra, false);
    sheet.delete_selection();
    let (saved, _) = checked::encode(sheet.document()).unwrap();
    let changed = decode_container(&saved)
        .unwrap()
        .records
        .into_iter()
        .find(|record| record.tag == AXIS_TAG)
        .unwrap();
    assert_eq!(axes(&changed).unwrap()[0].component, 3);
    assert_eq!(&changed.data[6..], &new_component_record.data[6..]);

    sheet.select(resistor, false);
    sheet.delete_selection();
    assert!(
        matches!(checked::encode(sheet.document()), Err(Error::NativeParameterSteps(why)) if why.contains("was removed"))
    );
    sheet.undo();
    assert!(checked::encode(sheet.document()).is_ok());
}
