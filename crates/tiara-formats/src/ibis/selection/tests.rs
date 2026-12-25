use super::*;
use crate::ibis::Ibis;
use tiara_format_ports::Import;

const TINY: &str = "[IBIS Ver]   4.0
[File Name]  tiny.ibs
[File Rev]   1.0
[Component]  TINY1
[Manufacturer] TIARA Test
[Package]
|        typ     min     max
R_pkg    0.20    0.15    0.25
L_pkg    2.0nH   1.5nH   2.5nH
C_pkg    0.5pF   0.4pF   0.6pF
[Pin]  signal_name  model_name  R_pin  L_pin  C_pin
1      DATA         OUT_A       0.30   2.2nH  0.6pF
2      DATA         IN_A        0.28   2.1nH  0.5pF
3      SEL_IO       IO_SEL      0.25   1.8nH  0.4pF
4      BAD_IO       BAD_SEL     0.26   1.9nH  0.4pF
5      VSS          GND         0.10   1.0nH  0.2pF
[Model Selector] IO_SEL
OUT_A    Strong output
IN_A     Input receiver
[Model Selector] BAD_SEL
IN_A     Input receiver
MISSING_X  Not in library
[Model] OUT_A
Model_type Output
C_comp   1.0pF   0.8pF   1.2pF
[Model] IN_A
Model_type Input
C_comp   2.0pF   1.6pF   2.4pF
[Model] SPARE_B
Model_type Input
C_comp   3.0pF   2.5pF   3.5pF
[End]
";
const CORNERS: [Corner; 3] = [Corner::Typical, Corner::Minimum, Corner::Maximum];

#[test]
fn repeated_signals_keep_their_own_models_and_fixed_pin_values() -> io::Result<()> {
    let lib = Ibis.import(TINY.as_bytes())?;
    for (corner, expected) in CORNERS.into_iter().zip([1e-12, 0.8e-12, 1.2e-12]) {
        let first = lib.select_pin("TINY1", "1", None, corner)?;
        let second = lib.select_pin("TINY1", "2", Some("IN_A"), corner)?;
        assert_eq!(first.pin.signal, second.pin.signal);
        assert_eq!(first.model.name, "OUT_A");
        assert_eq!(second.model.name, "IN_A");
        let selected = lib.select_pin("TINY1", "3", Some("OUT_A"), corner)?;
        assert!((selected.parasitics.resistance - 0.25).abs() < 1e-14);
        assert!((selected.parasitics.inductance - 1.8e-9).abs() < 1e-23);
        assert!((selected.parasitics.capacitance - 0.4e-12).abs() < 1e-26);
        let cap = selected
            .model
            .die_capacitance
            .ok_or_else(|| io::Error::other("missing C_comp"))?;
        assert!((selected.corner.value(cap) - expected).abs() < 1e-25);
    }
    Ok(())
}

#[test]
fn invalid_choices_cannot_redirect_a_pin_to_an_unrelated_model() -> io::Result<()> {
    let lib = Ibis.import(TINY.as_bytes())?;
    lib.select_pin("TINY1", "4", Some("IN_A"), Corner::Typical)?;
    for (pin, name, expected) in [
        ("1", Some("IN_A"), "OUT_A"),
        ("3", None, "IO_SEL"),
        ("3", Some("SPARE_B"), "SPARE_B"),
        ("4", Some("MISSING_X"), "MISSING_X"),
        ("5", Some("OUT_A"), "GND"),
        ("9", None, "pin 9"),
        ("DATA", None, "pin DATA"),
        ("3", Some("in_a"), "in_a"),
    ] {
        let result = lib.select_pin("TINY1", pin, name, Corner::Typical);
        assert!(
            result.is_err_and(|e| e.to_string().contains(expected)),
            "{pin} {name:?}"
        );
    }
    assert!(
        lib.select_pin("tiny1", "3", Some("IN_A"), Corner::Typical)
            .is_err()
    );
    Ok(())
}

#[test]
fn selected_names_must_be_unambiguous_and_target_real_models() -> io::Result<()> {
    let original = Ibis.import(TINY.as_bytes())?;
    let check = |lib: &Library, choice: &str| {
        assert!(
            lib.select_pin("TINY1", "3", Some(choice), Corner::Typical)
                .is_err()
        );
    };
    let mut lib = original.clone();
    lib.components.push(original.components[0].clone());
    check(&lib, "IN_A");
    let mut lib = original.clone();
    lib.components[0]
        .pins
        .push(original.components[0].pins[2].clone());
    check(&lib, "IN_A");
    let mut lib = original.clone();
    lib.add_model("IN_A");
    check(&lib, "IN_A");
    let mut lib = original.clone();
    lib.add_model("IO_SEL");
    check(&lib, "IN_A");
    let mut lib = original.clone();
    lib.add_selector("IO_SEL");
    check(&lib, "IN_A");
    let mut lib = original;
    lib.selectors[0].choices.clear();
    check(&lib, "IN_A");
    for name in ["IN_A", "IN_A", "gNd", "power", "NC", "BAD_SEL"] {
        lib.selectors[0].choices.push((name.into(), String::new()));
    }
    for name in ["gNd", "power", "NC"] {
        lib.add_model(name);
        check(&lib, name);
    }
    check(&lib, "IN_A");
    check(&lib, "BAD_SEL");
    Ok(())
}

#[test]
fn inheritance_uses_only_missing_fields_and_preserves_zero() -> io::Result<()> {
    let src = TINY.replace("0.25   1.8nH  0.4pF", "0 NA 0.4pF");
    let lib = Ibis.import(src.as_bytes())?;
    for (corner, l) in CORNERS.into_iter().zip([2e-9, 1.5e-9, 2.5e-9]) {
        let selected = lib.select_pin("TINY1", "3", Some("IN_A"), corner)?;
        assert!((selected.parasitics.resistance - 0.0).abs() < 1e-14);
        assert!((selected.parasitics.inductance - l).abs() < 1e-23);
        assert!((selected.parasitics.capacitance - 0.4e-12).abs() < 1e-26);
    }
    for (from, to) in [
        ("1.5nH", "NA"),
        ("1.5nH", "-2nH"),
        ("L_pkg", "C_pkg"),
        ("L_pkg", "L_pkg 1n 2n 3n\nl_PKG"),
        ("[Pin]", "[Package Model] complex\n[Pin]"),
    ] {
        let lib = Ibis.import(src.replace(from, to).as_bytes())?;
        assert!(
            lib.select_pin("TINY1", "3", Some("IN_A"), Corner::Minimum)
                .is_err(),
            "{from} {to}"
        );
    }
    Ok(())
}

#[test]
fn a_large_pin_bank_resolves_local_parasitics_through_a_shared_selector() -> io::Result<()> {
    use std::fmt::Write as _;
    let mut bank = String::new();
    for index in 1..=640 {
        writeln!(bank, "P{index} DATA IO_SEL {index}m 1n 2p").map_err(io::Error::other)?;
    }
    let text = TINY.replace(
        "[Model Selector] IO_SEL",
        &format!("{bank}[Model Selector] IO_SEL"),
    );
    let lib = Ibis.import(text.as_bytes())?;
    for index in 1..=640 {
        let pin = format!("P{index}");
        for choice in ["IN_A", "OUT_A"] {
            for corner in CORNERS {
                let found = lib.select_pin("TINY1", &pin, Some(choice), corner)?;
                assert_eq!(found.pin.name, pin);
                assert_eq!(found.model.name, choice);
                assert!((found.parasitics.resistance - f64::from(index) / 1000.).abs() < 1e-14);
            }
        }
    }
    Ok(())
}

#[test]
fn every_repository_pin_resolves_at_all_three_corners_or_is_reserved() -> io::Result<()> {
    for (name, expected, reserved) in [
        ("buffer", 2 * 24, 6),
        ("monitor", 6 * 2 + 2, 2),
        ("matrix", 2 * 16 * 3, 4),
    ] {
        let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES"))
            .join("IBIS")
            .join(format!("{name}.ibs"));
        let lib = Ibis.import(&std::fs::read(path)?)?;
        let mut count = 0;
        let mut skipped = 0;
        for component in &lib.components {
            for pin in &component.pins {
                let select = |choice: Option<&str>, corner| {
                    lib.select_pin(&component.name, &pin.name, choice, corner)
                };
                if matches!(pin.model.as_str(), "GND" | "POWER" | "NC") {
                    assert!(select(None, Corner::Typical).is_err());
                    skipped += 1;
                    continue;
                }
                let selector = lib.selectors.iter().find(|s| s.name == pin.model);
                let choices: Vec<_> = selector.map_or_else(
                    || vec![&pin.model],
                    |s| s.choices.iter().map(|(key, _)| key).collect(),
                );
                for choice in choices {
                    for corner in CORNERS {
                        let found = select(Some(choice), corner)?;
                        assert!(std::ptr::eq(found.pin, pin));
                        assert_eq!(&found.model.name, choice);
                        count += 1;
                    }
                }
            }
        }
        assert_eq!((count, skipped), (expected * 3, reserved), "{name}");
    }
    Ok(())
}
