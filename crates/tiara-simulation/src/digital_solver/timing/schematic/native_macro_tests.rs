use super::{
    Document, Transition, Waveforms, analyze, analyze_with_inputs, fixture, step_sequence,
};
use std::path::Path;
use tiara_circuit::{
    schematic_document::{Pin, Point, Rotation, Sheet, WireKind},
    schematic_file,
    stock_components::MACRO_PIN_TAG,
};

fn circuit(name: &str) -> Document {
    let path = Path::new(env!("TIARA_TEST_FIXTURES"))
        .join("digital")
        .join(name);
    schematic_file::read_with_symbols(&path, &mut fixture::symbols()).unwrap()
}

#[test]
fn native_half_adder_routes_by_contact_name_in_continuous_and_stepped_timing() {
    let doc = circuit("native-half-adder.tsc");
    let part = doc.parts().iter().find(|p| p.label == "HA").unwrap();
    let body = doc.macro_body(part.id).unwrap();
    let inner: Vec<_> = body
        .parts()
        .iter()
        .filter(|p| body.native_component_class(p.id) == Some(MACRO_PIN_TAG))
        .map(|p| p.label.as_str())
        .collect();
    assert_eq!(inner, ["Y", "C", "B", "A"]);
    assert_eq!(
        part.pins
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>(),
        ["A", "B", "Y", "C"]
    );
    let initial = analyze(&doc, &|_| None, 4e-6, true).unwrap();
    assert_eq!(initial.inputs.len(), 2);
    let input = |name| {
        *initial
            .inputs
            .iter()
            .find(|(_, label)| *label == name)
            .unwrap()
            .0
    };
    let edge = |at_ps, high: bool| Transition {
        at_ps,
        level: high.into(),
    };
    // Gray code exercises all four combinations, with a single changed input.
    let changes = Waveforms::from([
        (input("A"), vec![edge(0, false), edge(2_000_000, true)]),
        (
            input("B"),
            vec![
                edge(0, false),
                edge(1_000_000, true),
                edge(3_000_000, false),
            ],
        ),
    ]);
    let ideal = analyze_with_inputs(&doc, &|_| None, 4e-6, true, &changes).unwrap();
    let stepped = step_sequence(&doc, &|_| None, &changes, 0).unwrap();
    for result in [&ideal, &stepped] {
        assert_eq!(result.lanes.len(), 2);
        for lane in &result.lanes {
            for row in 0..4 {
                let a = row >= 2;
                let b = matches!(row, 1 | 2);
                let expected = match lane.name.as_str() {
                    "Y" => a ^ b,
                    "C" => a && b,
                    other => panic!("unexpected half-adder output {other}"),
                };
                let sample = result.nets[&lane.net]
                    .iter()
                    .rev()
                    .find(|e| e.at_ps <= row * 1_000_000 + 900_000)
                    .unwrap();
                assert_eq!(sample.level, expected.into(), "{} row {row}", lane.name);
            }
        }
    }
}

fn rejected(edit: impl FnOnce(&mut Sheet)) -> String {
    let mut outer = Sheet::holding(circuit("native-half-adder.tsc"));
    let id = outer.part_called("HA").unwrap();
    let mut inner = Sheet::holding(outer.document().macro_body(id).unwrap().clone());
    edit(&mut inner);
    assert!(outer.set_macro_body(id, inner.project_document()));
    let why = analyze(outer.document(), &|_| None, 1e-6, true).unwrap_err();
    assert!(why.contains("HA"), "{why}");
    why
}

#[test]
fn native_macro_rejects_ambiguous_names_and_shorted_contacts() {
    let why = rejected(|sheet| {
        assert!(sheet.rename(sheet.part_called("C").unwrap(), "Y"));
    });
    assert!(why.contains("duplicate"), "{why}");
    let why = rejected(|sheet| {
        let terminal = |label| {
            sheet
                .document()
                .parts()
                .iter()
                .find(|p| p.label == label)
                .unwrap()
                .at
        };
        sheet.draw_wire(terminal("C"), terminal("Y"), WireKind::Wire);
    });
    assert!(why.contains("shorts distinct external nets"), "{why}");
}

#[test]
fn mixed_macro_names_the_instance_and_the_analog_component() {
    let why = rejected(|sheet| {
        sheet.place_with_pins(
            "Resistor",
            Point::new(8, 8),
            Rotation::None,
            false,
            "Rbad",
            vec![
                Pin::new("1", Point::new(0, 0)),
                Pin::new("2", Point::new(4, 0)),
            ],
        );
    });
    assert!(why.contains("Rbad") && why.contains("unsupported"), "{why}");
}

#[test]
fn native_unmapped_instances_and_analog_parts_cannot_fall_back_to_ideal_gates() {
    for (name, label) in [("nested-46.tsc", "Macro"), ("opamp.tsc", "Stage")] {
        let why = analyze(
            &circuit(name),
            &|_| panic!("native gate fallback"),
            1e-6,
            true,
        )
        .unwrap_err();
        assert!(why.contains(label), "{why}");
    }
}
