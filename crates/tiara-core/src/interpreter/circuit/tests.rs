use std::sync::atomic::AtomicBool;

use tiara_circuit::global_parameters::{GlobalParameterRow, GlobalParameters};
use tiara_circuit::schematic_document::values::NativeValues;
use tiara_circuit::schematic_document::{Point, Sheet};
use tiara_circuit::schematic_file::{
    GeneratorSignal, GeneratorSignalKind, new_document, place_stock,
};
use tiara_circuit::symbol_library::SymbolLibrary;

use crate::interpreter::{Bindings, Diagnostic, Options, run_bound};

fn evaluate(sheet: &Sheet, expression: &str) -> Result<String, Diagnostic> {
    let mut bindings = Bindings::default();
    bindings.bind_circuit(sheet.document());
    run_bound(
        expression,
        true,
        &AtomicBool::new(false),
        &Options::default(),
        &bindings,
    )
    .map(|report| report.output)
}

#[test]
fn captions_name_values_and_only_equal_duplicates_can_share_a_name() {
    let mut sheet = Sheet::default();
    let first = sheet.place("R", Point::new(0, 0));
    sheet.set_properties(first, "R,250".into(), "470".into());
    let second = sheet.place("R", Point::new(4, 0));
    sheet.set_properties(second, "r = 820".into(), "470".into());
    assert_eq!(evaluate(&sheet, "R"), Ok("470".into()));
    sheet.set_value(second, "820");
    assert!(evaluate(&sheet, "r").is_err());
    sheet.select(second, false);
    sheet.hide_or_reconnect_selection();
    assert_eq!(evaluate(&sheet, "r"), Ok("470".into()));
}

#[test]
fn active_sheet_parameters_include_non_displayed_rows_and_resolve_forward_references() {
    let mut sheet = Sheet::default();
    let id = sheet.place("C", Point::new(0, 0));
    sheet.set_properties(id, "Cap".into(), "2*Scale".into());
    let set = |sheet: &mut Sheet, base| {
        sheet.set_global_parameters(GlobalParameters {
            rows: vec![
                GlobalParameterRow::new("Scale", "3*Base", true),
                GlobalParameterRow::new("Base", base, false),
                GlobalParameterRow::new("Bad", "Bad+1", false),
            ],
            objects: Vec::new(),
        });
    };
    set(&mut sheet, "5");
    assert_eq!(evaluate(&sheet, "cap+Scale+base"), Ok("50".into()));
    assert!(evaluate(&sheet, "Bad").is_err());
    set(&mut sheet, "10");
    assert_eq!(evaluate(&sheet, "Cap"), Ok("60".into()));
}

#[test]
fn captions_cannot_supply_a_missing_value_or_change_device_identity() {
    let mut sheet = Sheet::default();
    for (kind, label, value, name) in [
        ("R", "R1=52", "", "R1"),
        ("D", "R2", "100", "R2"),
        ("V", "Vin", "Unknown", "Vin"),
        ("L", "Coil", "4m", "Coil"),
    ] {
        let id = sheet.place(kind, Point::new(0, 0));
        sheet.set_properties(id, label.into(), value.into());
        if kind == "L" {
            sheet.hide_or_reconnect_selection();
        }
        assert!(evaluate(&sheet, name).is_err(), "{name}");
    }
}

#[test]
fn stock_generator_uses_edited_dc_and_signal_parameters() -> Result<(), String> {
    let mut sheet = Sheet::holding(new_document().map_err(|why| why.to_string())?);
    let mut symbols = SymbolLibrary::default();
    let id = place_stock(&mut sheet, &mut symbols, "VG", Point::new(4, 5), "")
        .map_err(|why| why.to_string())?;
    sheet.set_global_parameters(GlobalParameters {
        rows: vec![GlobalParameterRow::new("Rate", "1k", true)],
        objects: Vec::new(),
    });
    let sine = GeneratorSignal {
        kind: GeneratorSignalKind::Sine,
        values: vec!["2".into(), "Rate".into(), "30".into()],
    };
    let coil = place_stock(&mut sheet, &mut symbols, "L", Point::new(10, 5), "1m")
        .map_err(|why| why.to_string())?;
    assert!(sheet.set_properties(coil, "L,8m".into(), "1/Rate".into()));
    assert!(sheet.set_properties_with_signal(id, "VG".into(), "3".into(), Some(&sine))?);
    assert_eq!(evaluate(&sheet, "VG+VGA"), Ok("5".into()));
    assert_eq!(evaluate(&sheet, "VGw/(2*pi*Rate)"), Ok("1".into()));
    assert_eq!(evaluate(&sheet, "VGphase"), Ok("30".into()));
    assert_eq!(evaluate(&sheet, "Abs(VGA/(j*VGw*L))*pi"), Ok("1".into()));
    sheet.set_global_parameters(GlobalParameters {
        rows: vec![GlobalParameterRow::new("Rate", "2k", true)],
        objects: Vec::new(),
    });
    assert_eq!(evaluate(&sheet, "VGf/1k"), Ok("2".into()));
    assert_eq!(evaluate(&sheet, "L*2k"), Ok("1".into()));
    Ok(())
}

#[test]
fn draft_source_keeps_explicit_dc_ac_and_time_domain_parameters_separate() {
    let mut sheet = Sheet::default();
    let id = sheet.place("IG", Point::new(0, 0));
    sheet.set_properties(id, "Drive".into(), "DC 5 AC 6 90 SIN(1 3 2k 0 0 45)".into());
    assert_eq!(
        evaluate(&sheet, "Drive+DriveAC+DriveACphase"),
        Ok("101".into())
    );
    assert_eq!(
        evaluate(&sheet, "Driveoffset+DriveA+Drivephase"),
        Ok("49".into())
    );
    assert_eq!(evaluate(&sheet, "Drivef/1k"), Ok("2".into()));
    sheet.set_value(id, "SIN(1 3 -2k)");
    assert!(evaluate(&sheet, "DriveA").is_err());
    sheet.set_value(id, "SIN(2)");
    assert!(evaluate(&sheet, "Drive").is_err());
}

#[test]
fn resistance_suffixes_identify_only_the_saved_losses() {
    let mut bindings = Bindings::default();
    bindings.native_fields(
        "C1",
        &NativeValues {
            nominal: 1e-6,
            parallel_resistance: Some(2200.),
            ..NativeValues::default()
        },
    );
    bindings.native_fields(
        "L1",
        &NativeValues {
            nominal: 1e-3,
            series_resistance: Some(5.),
            ..NativeValues::default()
        },
    );
    let read = |name: &str| {
        bindings
            .symbols()
            .into_iter()
            .find(|symbol| symbol.name == name)
            .and_then(|symbol| symbol.value)
    };
    assert_eq!(read("C1RPar"), Some(2200.));
    assert_eq!(read("L1RSer"), Some(5.));
    assert_eq!(read("C1RSer"), None);
    assert_eq!(read("L1RPar"), None);
}
