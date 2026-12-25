use crate::{Export, Import, Macro, Tsm};
use std::{collections::BTreeSet, path::Path};
use tiara_circuit::{
    schematic_document::{DigitalBinding, DigitalModel, Document, PasteLabels, Point, Sheet},
    schematic_file::{self, digital},
};

type TestResult = Result<(), Box<dyn std::error::Error>>;
type Bindings = Vec<(u16, DigitalBinding)>;

const SHIFT: Point = Point::new(40, 20);

fn round_trip(circuit: Document) -> Result<Document, crate::Error> {
    let mut bytes = Vec::new();
    Tsm.export(
        &Macro {
            circuit,
            ..Macro::default()
        },
        &mut bytes,
    )?;
    Ok(Tsm.import(&bytes)?.circuit)
}

fn bindings(document: &Document) -> Bindings {
    let parts = document.parts().iter();
    parts
        .filter_map(|part| document.digital_binding(part))
        .collect()
}

fn models(bindings: &[(u16, DigitalBinding)]) -> usize {
    let devices = bindings.iter().map(|(_, binding)| &binding.model);
    devices
        .filter(|model| matches!(model, DigitalModel::Device(_)))
        .count()
}

#[test]
fn pasted_half_adder_keeps_digital_models_through_undo_and_tsm() -> TestResult {
    let path = Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/adder.tsc");
    let reopened = round_trip(schematic_file::read(&path)?)?;
    let expected = digital::devices(&reopened)?;
    let original = bindings(&reopened);
    assert_eq!((expected.len(), models(&original)), (6, 6));
    assert!(original.iter().all(|(_, binding)| binding.grid.is_some()));

    let mut source = Sheet::holding(reopened.clone());
    source.select_all();
    source.capture_selection()?;
    let mut draft = Sheet::default();
    draft.place("R", Point::new(-30, -30));
    let prior = draft.document().clone();
    draft.set_clipboard(source.clipboard().clone());
    draft.paste_selection_with_labels(SHIFT, PasteLabels::Preserve)?;
    let pasted = draft.document().clone();

    let copies = &pasted.parts()[prior.parts().len()..];
    assert_eq!(copies.len(), reopened.parts().len());
    let ids = copies.iter().map(|part| part.id).collect::<BTreeSet<_>>();
    assert_eq!(ids.len(), copies.len());
    assert!(prior.parts().iter().all(|part| !ids.contains(&part.id)));
    for (from, to) in reopened.parts().iter().zip(copies) {
        assert_eq!((&to.kind, &to.label), (&from.kind, &from.label));
        assert_eq!((&to.value, to.rotation), (&from.value, from.rotation));
        assert_eq!(to.mirrored, from.mirrored);
        assert_eq!(to.at, from.at.moved(SHIFT.x, SHIFT.y));
        let class = reopened.native_component_class(from.id);
        assert_eq!(pasted.native_component_class(to.id), class);
    }

    let shifted: Bindings = original
        .iter()
        .map(|(class, binding)| {
            let grid = binding.grid.map(|at| at.moved(SHIFT.x, SHIFT.y));
            let model = binding.model.clone();
            (*class, DigitalBinding { grid, model })
        })
        .collect();
    assert_eq!(bindings(&pasted), shifted, "paste dropped digital models");
    assert_eq!(digital::devices(&pasted)?.len(), expected.len());

    draft.undo();
    assert!(draft.document().same_contents(&prior));
    assert!(bindings(draft.document()).is_empty());
    draft.redo();
    assert!(draft.document().same_contents(&pasted));
    assert_eq!(bindings(draft.document()), shifted);

    let reloaded = round_trip(draft.project_document())?;
    assert_eq!(bindings(&reloaded), shifted);
    assert_eq!(digital::devices(&reloaded)?.len(), 6);
    Ok(())
}

#[test]
fn nested_macro_body_keeps_timing_when_pasted_into_a_new_instance() -> TestResult {
    let path = Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/adder.tsc");
    let body = round_trip(schematic_file::read(&path)?)?;
    let expected = bindings(&body);
    let mut source = Sheet::default();
    let instance = source.place("Macro", Point::new(0, 0));
    assert!(source.set_macro_body(instance, body));
    source.select_all();
    source.capture_selection()?;
    let mut target = Sheet::default();
    target.place("Macro", Point::new(-8, 0));
    target.set_clipboard(source.clipboard().clone());
    target.paste_selection_checked(SHIFT)?;
    let reloaded = round_trip(target.project_document())?;
    let id = reloaded.parts()[1].id;
    assert_ne!(id, instance);
    assert_eq!(
        bindings(reloaded.macro_body(id).ok_or("missing copied body")?),
        expected
    );
    Ok(())
}

#[test]
fn draft_models_cannot_supply_a_native_record_for_a_tsc_save() -> TestResult {
    let examples = Path::new(env!("TIARA_TEST_FIXTURES"));
    let mut source = Sheet::holding(round_trip(schematic_file::read(
        &examples.join("digital/adder.tsc"),
    )?)?);
    source.select_all();
    source.capture_selection()?;
    let mut target = Sheet::holding(schematic_file::read(&examples.join("analog/rlc.tsc"))?);
    target.set_clipboard(source.clipboard().clone());
    target.paste_selection_checked(SHIFT)?;
    assert!(!target.document().has_digital_models());
    let file = std::env::temp_dir().join(format!(
        "tiara-draft-no-template-{}.tsc",
        std::process::id()
    ));
    assert!(!file.exists());
    let result = schematic_file::write(&file, &mut target);
    let created = file.exists();
    if created {
        std::fs::remove_file(file)?;
    }
    assert!(result.is_err() && !created);
    Ok(())
}

#[test]
fn named_pulse_keeps_its_reference_through_draft_paste_and_row_edits() -> TestResult {
    let path = Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/named-gnd-44.tsc");
    let doc = round_trip(schematic_file::read(&path)?)?;
    let body = doc
        .parts()
        .iter()
        .filter_map(|p| doc.macro_body(p.id))
        .find(|body| {
            body.parts()
                .iter()
                .any(|p| p.native_pulse_sequence().is_some())
        })
        .ok_or("no embedded pulse")?;
    let pulse = body
        .parts()
        .iter()
        .find(|p| p.native_pulse_sequence().is_some())
        .ok_or("no source")?;
    let mut source = Sheet::holding(body.clone());
    source.select(pulse.id, false);
    source.capture_selection()?;
    let mut draft = Sheet::default();
    draft.set_clipboard(source.clipboard().clone());
    draft.paste_selection_with_labels(SHIFT, PasteLabels::Preserve)?;
    let id = draft.document().parts()[0].id;
    let sequence = digital::PulseSequence {
        rows: vec![
            (0.0, digital::PulseLevel::Low),
            (1.0, digital::PulseLevel::High),
        ],
        repeat_from: 1,
    };
    draft.set_pulse_sequence(id, "Input".into(), sequence.clone())?;
    let reloaded = round_trip(draft.project_document())?;
    let devices = digital::devices(&reloaded)?;
    assert_eq!(devices[&id].reference().ok_or("lost name")?.name(), "GND");
    assert_eq!(reloaded.parts()[0].native_pulse_sequence(), Some(&sequence));
    Ok(())
}
