use super::*;
use crate::ibis::Corner::{Maximum, Minimum, Typical};

const INPUT: &str = "[IBIS Ver] 4.0
[Component] Demo
[Pin] signal_name model_name R_pin L_pin C_pin
1 IN IN_A 0.1 3n 4p
2 OUT OUT_A 0.1 2n 1p
[Model] OUT_A
Model_type Output
[Vendor Output]
opaque
[Model] IN_A
Model_type Input
Vinl = 0.5
Vinh = 2
C_comp 4p 6p 2p
[Model Spec]
Vinl 0.7 0.6 NA
Vinh 1.8 1.6 2
[Voltage Range] 3 2 4
[GND Clamp]
-1 -2 -1 -3
5 0 0 0
[POWER Clamp]
-1 3 2 4
5 0 0 0
[End]
";

#[test]
fn explicit_and_default_rails_and_thresholds() -> io::Result<()> {
    let source = DeviceLibrary::read(INPUT.as_bytes())?;
    let rx = source.receiver("Demo", "1", None, Maximum)?;
    assert_eq!(rx.input_low, Some(0.7));
    assert_eq!(rx.input_high, Some(2.0));
    assert_eq!(
        rx.ground()[0],
        Sample {
            die_voltage: -1.0,
            current: -3.0
        }
    );
    assert_eq!(
        rx.power()[1],
        Sample {
            die_voltage: 5.0,
            current: 4.0
        }
    );
    assert!((rx.die_capacitance - 2e-12).abs() < 1e-25);
    assert!(
        source
            .receiver("Demo", "2", None, Typical)
            .is_err_and(|e| e.to_string().contains("Output"))
    );
    let explicit = INPUT.replace(
        "[GND Clamp]",
        "[GND Clamp Reference] 0 0.25 0\n[POWER Clamp Reference] 4 3 NA\n[GND Clamp]",
    );
    let source = DeviceLibrary::read(explicit.as_bytes())?;
    let rx = source.receiver("Demo", "1", None, Minimum)?;
    assert_eq!(
        rx.ground()[0],
        Sample {
            die_voltage: -0.75,
            current: -1.0
        }
    );
    assert_eq!(
        rx.power()[1],
        Sample {
            die_voltage: 4.0,
            current: 2.0
        }
    );
    assert_eq!(rx.input_low, Some(0.6));
    assert!(
        source
            .receiver("Demo", "1", None, Maximum)
            .is_err_and(|e| e.to_string().contains("POWER"))
    );
    Ok(())
}

#[test]
fn malformed_or_unmapped_electrical_data_cannot_disappear() {
    for (find, replacement, reason) in [
        ("[End]", "[Composite Current]\n[End]", "COMPOSITE CURRENT"),
        (
            "[End]",
            "[Model Selector] odd\n[Voltage Range] 7 6 8\n[End]",
            "Misplaced",
        ),
        ("[Pin]", "[Diff Pin]\n[Pin]", "DIFF PIN"),
        ("[GND Clamp]", "[GND Clamp]\n[GND Clamp]", "Duplicate"),
        ("Vinl = 0.5", "C_comp_pullup 1p 1p 1p", "C_comp_pullup"),
        (
            "Model_type Input",
            "Model_type Input\nModel_type Input",
            "Duplicate",
        ),
        ("0.7 0.6 NA", "2.1 0.6 NA", "Vinl"),
        ("4p 6p 2p", "-4p 6p 2p", "C_comp"),
        (
            "[GND Clamp]",
            "[GND Clamp Reference] 4 3 5\n[GND Clamp]",
            "POWER",
        ),
        ("-1 -2 -1 -3\n", "", "GroundClamp"),
        ("-1 -2 -1 -3", "5 -2 -1 -3", "GroundClamp"),
        ("-1 -2 -1 -3", "6 -2 -1 -3", "GroundClamp"),
        ("[POWER Clamp]", "[Pullup]", "PULLUP"),
        ("[Voltage Range] 3 2 4", "", "POWER"),
    ] {
        let bytes = INPUT.replace(find, replacement);
        let result = DeviceLibrary::read(bytes.as_bytes())
            .and_then(|lib| lib.receiver("Demo", "1", None, Typical).map(|_| ()));
        assert!(
            result
                .as_ref()
                .is_err_and(|e| e.to_string().contains(reason)),
            "{find} => {replacement} got {result:?}"
        );
    }
}

#[test]
fn all_repository_input_choices_have_usable_tables() -> io::Result<()> {
    for (name, expected) in [("buffer", 32 * 3), ("monitor", 13 * 3), ("matrix", 32 * 3)] {
        let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES"))
            .join("IBIS")
            .join(format!("{name}.ibs"));
        let lib = DeviceLibrary::read(&std::fs::read(path)?)?;
        let mut count = 0;
        for component in &lib.library().components {
            for pin in &component.pins {
                for model in lib
                    .library()
                    .models
                    .iter()
                    .filter(|m| m.model_type == "Input")
                {
                    let choice = Some(model.name.as_str());
                    if lib
                        .library()
                        .select_pin(&component.name, &pin.name, choice, Typical)
                        .is_err()
                    {
                        continue;
                    }
                    for corner in [Typical, Minimum, Maximum] {
                        let rx = lib.receiver(&component.name, &pin.name, choice, corner)?;
                        assert!(!rx.ground().is_empty());
                        assert_eq!(rx.power().is_empty(), name == "buffer");
                        assert!(rx.die_capacitance > 0.0);
                        if name == "monitor"
                            && pin.name == "3"
                            && model.name == "LowRange"
                            && corner == Minimum
                        {
                            assert!((rx.die_capacitance - 3.25e-12).abs() < 1e-24);
                            assert!((rx.power_reference - 2.25).abs() < 1e-14);
                        }
                        count += 1;
                    }
                }
            }
        }
        assert_eq!(count, expected);
    }
    Ok(())
}
