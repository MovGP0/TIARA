use super::{BTreeMap, Bindings, Fields, NativeValues, SignalInput, SignalInputs};
use crate::global_parameters::{GlobalParameterRow, GlobalParameters};
use crate::schematic_document::{Point, Sheet};
use crate::schematic_file::{new_document, place_stock};
use crate::symbol_library::SymbolLibrary;

fn scalar(inputs: &SignalInputs, key: &str) -> Option<f64> {
    inputs.entries().find_map(|(name, input)| match input {
        SignalInput::Scalar { bits, .. } if name == key => Some(f64::from_bits(*bits)),
        _ => None,
    })
}

#[test]
fn captures_each_case_after_global_and_component_overrides() -> Result<(), String> {
    let mut sheet = Sheet::holding(new_document().map_err(|why| why.to_string())?);
    let mut symbols = SymbolLibrary::default();
    let resistor = place_stock(&mut sheet, &mut symbols, "R", Point::new(0, 0), "12")
        .map_err(|why| why.to_string())?;
    let source = place_stock(&mut sheet, &mut symbols, "VG", Point::new(4, 5), "2")
        .map_err(|why| why.to_string())?;
    sheet.set_global_parameters(GlobalParameters {
        rows: vec![
            GlobalParameterRow::new("Scale", "3*Base", true),
            GlobalParameterRow::new("Base", "5", false),
        ],
        objects: Vec::new(),
    });
    sheet.set_properties(resistor, "Load,999".into(), "2*Scale".into());
    sheet.set_properties(source, "Drive".into(), "3".into());
    let document = sheet.document();
    let saved = SignalInputs::from_document(document);
    let mut globals =
        Bindings::new(&document.global_parameters().rows).map_err(|why| why.to_string())?;
    globals.apply_overrides(&BTreeMap::from([("base".into(), 7.)]));
    let overridden = SignalInputs::capture(document, &globals, None);
    let steps = BTreeMap::from([(resistor, 47.), (source, 11.)]);
    let stepped = SignalInputs::capture(document, &globals, Some(&steps));
    assert_eq!(scalar(&saved, "Load"), Some(30.));
    assert_eq!(scalar(&overridden, "Base"), Some(7.));
    assert_eq!(scalar(&overridden, "Scale"), Some(21.));
    assert_eq!(scalar(&overridden, "Load"), Some(42.));
    assert_eq!(scalar(&stepped, "Load"), Some(47.));
    assert_eq!(scalar(&stepped, "Drive"), Some(11.));
    assert_eq!(scalar(&saved, "Drive"), Some(3.));
    assert_eq!(saved, SignalInputs::from_document(document));
    assert_ne!(stepped, overridden);
    Ok(())
}

#[test]
fn resistance_suffixes_identify_only_the_saved_losses() {
    let mut fields = Fields(Vec::new());
    fields.native_fields(
        "C1",
        &NativeValues {
            nominal: 1e-6,
            parallel_resistance: Some(2200.),
            ..NativeValues::default()
        },
    );
    fields.native_fields(
        "L1",
        &NativeValues {
            nominal: 1e-3,
            series_resistance: Some(5.),
            ..NativeValues::default()
        },
    );
    let inputs = SignalInputs(fields.0.into());
    assert_eq!(scalar(&inputs, "C1RPar"), Some(2200.));
    assert_eq!(scalar(&inputs, "L1RSer"), Some(5.));
    assert_eq!(scalar(&inputs, "C1RSer"), None);
    assert_eq!(scalar(&inputs, "L1RPar"), None);
}
