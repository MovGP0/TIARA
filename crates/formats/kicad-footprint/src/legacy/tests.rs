use super::*;

// Synthetic. Also checked with KiCad 10's fp upgrade.
const DEMO: &str = r#"PCBNEW-LibModule-V1  2012
# encoding utf-8
Units mm
$INDEX
Demo
$EndINDEX
$MODULE Demo
Po 98 99 900 15 0 0 ~~
Li Demo
Cd Demo land
Kw test smd
T0 0 0 1 1 900 0.1 N V 21 N "REF**"
T1 0 0 1 1 900 0.1 N I 21 N "Demo"
DS -2 -1 2 -1 0.1 21
$PAD
Sh "1" R 1.6 0.8 0 0 1800
Dr 0 0 0
At SMD N 00888000
Ne 0 ""
Po 1.27 0
$EndPAD
$PAD
Sh "A2" O 2 3 0 0 900
Dr 1 0.1 0.2 O 1 2
At STD N 00E0FFFF
Ne 0 ""
Po 1 -2
$EndPAD
$SHAPE3D
Na "body.wrl"
Sc 1 1 1
Of 0.5 0 0
Ro 0 90 0
$EndSHAPE3D
$EndMODULE Demo
$EndLIBRARY
"#;

#[test]
fn local_frame_and_slotted_pad() -> Result<()> {
    let modules = LegacyFootprints.import(DEMO.as_bytes())?;
    assert_eq!(modules.len(), 1);
    let fp = &modules[0];
    assert_eq!(fp.name, "Demo");
    assert_eq!(fp.layer, "F.Cu");
    assert_eq!(fp.description, "Demo land");
    assert_eq!(fp.tags, "test smd");
    assert_eq!(fp.fields[0].value, "REF**");
    assert_eq!(fp.fields[1].name, "Value");
    assert_eq!(fp.pads.len(), 2);
    let top = &fp.pads[0];
    assert_eq!(top.kind, "smd");
    assert_eq!(top.shape, "rect");
    assert!(matches!(top.position_mm, [1.27, 0.0]));
    assert!(matches!(top.size_mm, [1.6, 0.8]));
    assert!((top.angle - 90.0).abs() < 1e-10);
    assert!(top.drill_mm.is_none());
    assert_eq!(top.layers, ["F.Cu", "F.Mask", "F.Paste"]);
    let slot = &fp.pads[1];
    assert_eq!(slot.number, "A2");
    assert_eq!(slot.kind, "thru_hole");
    assert_eq!(slot.shape, "oval");
    assert!(matches!(slot.position_mm, [1.0, -2.0]));
    assert!(matches!(slot.drill_mm, Some([1.0, 2.0])));
    assert!(matches!(slot.offset_mm, [0.1, 0.2]));
    assert!(slot.angle.abs() < 1e-10);
    assert_eq!(slot.layers, ["*.Cu", "*.Mask", "F.SilkS"]);
    let model = &fp.models[0];
    assert_eq!(model.path, "body.wrl");
    assert!(matches!(model.offset_mm, [0.5, 0.0, 0.0]));
    assert!(matches!(model.rotation_deg, [0.0, 90.0, 0.0]));
    Ok(())
}

#[test]
fn decimils_duplicate_numbers_mechanical_drill_and_multiple_modules() -> Result<()> {
    let source = r#"PCBNEW-LibModule-V1
$INDEX
stale
$EndINDEX
$MODULE First
Po 0 0 0 15 0 0 ~~
T0 0 0 100 100 0 10 N V 21 N"Réf" L T
$PAD
Sh "1" R 700 800 0 0 2700
Dr 0 0 0 O 0 0
At SMD N 00440001
Po 1000 0
$EndPAD
$PAD
Sh "1" O 500 500 0 0 -900
Dr 20 1 2
At STD N 00C0FFFF
Po 1 -2
$EndPAD
$SHAPE3D
Na "library/body 1.wrl"
Of 0.5 0 0
Sc 1 2 3
$EndSHAPE3D
$SHAPE3D
Na "other.wrl"
$EndSHAPE3D
$EndMODULE First
$MODULE Second Name
Po 0 0 0 0 0 0 ~~
$PAD
Sh "" C 1000 1000 0 0 0
Dr 1000 0 0
At HOLE N 00C0FFFF
Po 0 0
$EndPAD
DP 0 0 0 0 3 10 21
Dl 0 0
Dl 1 2
Dl 2 1
$EndMODULE Second Name
$EndLIBRARY
"#;
    let modules = LegacyFootprints.import(source.replace('\n', "\r\n").as_bytes())?;
    assert_eq!(modules.len(), 2);
    let first = &modules[0];
    assert_eq!(first.fields[0].value, "Réf");
    assert_eq!(first.pads.len(), 2);
    assert_eq!(first.pads[0].number, first.pads[1].number);
    assert_eq!(first.pads[0].layers, ["B.Cu", "B.Mask", "B.Paste"]);
    assert!(matches!(first.pads[0].position_mm, [2.54, 0.0]));
    assert!(matches!(first.pads[0].size_mm, [1.778, 2.032]));
    assert!((first.pads[1].angle - 270.0).abs() < 1e-10);
    assert!(matches!(first.pads[1].position_mm, [0.00254, -0.00508]));
    assert!(matches!(first.pads[1].drill_mm, Some([0.0508, 0.0508])));
    assert!(matches!(first.pads[1].offset_mm, [0.00254, 0.00508]));
    assert_eq!(first.models.len(), 2);
    assert_eq!(first.models[0].path, "library/body 1.wrl");
    assert!(matches!(first.models[0].offset_mm, [0.5, 0.0, 0.0]));
    assert!(matches!(first.models[0].scale, [1.0, 2.0, 3.0]));
    assert!(matches!(first.models[1].scale, [1.0, 1.0, 1.0]));
    let second = &modules[1];
    assert_eq!(second.name, "Second Name");
    assert_eq!(second.layer, "B.Cu");
    assert_eq!(second.pads[0].number, "");
    assert_eq!(second.pads[0].kind, "np_thru_hole");
    assert_eq!(second.pads[0].shape, "circle");
    assert!(matches!(second.pads[0].drill_mm, Some([2.54, 2.54])));
    Ok(())
}

#[test]
fn reject_ambiguous_or_incomplete_libraries_by_name() {
    for (old, new, expected) in [
        ("PCBNEW-LibModule-V1", "PCBNEW-BOARD", "PCBNEW-LibModule-V1"),
        ("Units mm", "Units inches", "Units"),
        ("$EndINDEX", "", "$EndINDEX"),
        ("$EndLIBRARY", "", "$EndLIBRARY"),
        (
            "$EndLIBRARY",
            "$MODULE Demo\n$EndLIBRARY",
            "Duplicate module",
        ),
        ("$EndMODULE Demo", "$EndMODULE Other", "Mismatched"),
        ("$EndSHAPE3D", "", "3D record"),
        ("$EndPAD", "", "pad record"),
        ("Sh \"1\" R", "Sh \"1\" T", "trapezoid"),
        ("0 0 1800", "0 1 1800", "shape delta"),
        ("00888000", "00888002", "inner copper"),
        ("00888000", "00000000", "layer mask"),
        ("SMD", "UNKNOWN", "pad type"),
        ("Ne 0 \"\"", "Ne 1 \"GND\"", "board net"),
        ("Dr 0 0 0", "Dr 1 0 0", "pad drill"),
        ("Dr 0 0 0", "Dr -1 0 0", "Negative drill"),
        ("O 1 2", "O 0 2", "size"),
        ("Po 1.27 0", "Po 999999 0", "coordinate"),
        ("Po 1.27 0", "Po NaN 0", "number"),
        ("Po 1.27 0", "", "Missing pad Po"),
        ("Of 0.5 0 0", "Of 1 0 inf", "number"),
        ("Of 0.5 0 0", "Of 0 0", "Missing"),
        ("DS -2 -1 2 -1 0.1 21", "DS -2 -1 2 -1 0.1 15", "drawing"),
        ("Kw test smd", "$TRACK", "$TRACK"),
    ] {
        let input = DEMO.replacen(old, new, 1);
        let Err(error) = LegacyFootprints.import(input.as_bytes()) else {
            panic!("Accepted {old} replaced by {new}");
        };
        let details = error.to_string();
        assert!(
            details.contains("line ") && details.contains(expected),
            "{old} -> {new}: {details}"
        );
    }
}

#[test]
fn bound_each_record_before_parsing() {
    let oversized = DEMO.replace("Demo land", &"x".repeat(65_536));
    assert!(LegacyFootprints.import(oversized.as_bytes()).is_err());
    assert!(LegacyFootprints.import(&[0xFF, 0xF0]).is_err());
}
