use super::super::{Asset, Path, files};
use super::{Component, IEC_STYLE, iec_unit_lines, open_arrow, pin};

/// Each dual bipolar parent, named by unit polarity and pad order, with its derived parts.
const DUAL_BIPOLARS: [(&str, &[&str]); 14] = [
    ("Q_Dual_NPN_NPN_B1E2B2C2E1C1", &["MMDTA06"]),
    ("Q_Dual_NPN_NPN_C1E1C2E2B2B1", &[]),
    (
        "Q_Dual_NPN_NPN_E1B1C2E2B2C1",
        &[
            "BC846BDW1",
            "BC846BS",
            "BC847BDW1",
            "BC847BS",
            "FFB2222A",
            "FFB3904",
            "FFB5551",
            "MBT2222ADW1T1",
            "MBT3904DW1",
            "MMDT2222A",
            "MMDT3904",
            "MMDT5551",
            "PMBT2222AYS",
            "PMBT3904YS",
            "PUMX1",
        ],
    ),
    ("Q_Dual_NPN_PNP_B1E2B2C2E1C1", &["FMB2227A", "FMB3946"]),
    (
        "Q_Dual_NPN_PNP_E1B1C2E2B2C1",
        &[
            "BC846BPDW1",
            "BC846BPN",
            "BC847BPDW1",
            "BC847BPN",
            "FFB2227A",
            "FFB3946",
            "MBT3946DW1T1",
            "MMDT3946",
            "PMBT3946YPN",
        ],
    ),
    ("Q_Dual_PNP_PNP_C1B1B2C2E2E1", &["DMMT5401"]),
    ("Q_Dual_PNP_PNP_C1E1C2E2B2B1", &[]),
    (
        "Q_Dual_PNP_PNP_E1B1C2E2B2C1",
        &[
            "BC856BDW1",
            "BC856BS",
            "BC857BDW1",
            "BC857BS",
            "FFB3906",
            "MBT3906DW1",
            "MMDT3906",
            "MMDT5401",
            "PMBT3906YS",
            "PUMT1",
        ],
    ),
    (
        "Q_Dual_NPN_NPN_BRT_E1B1C2E2B2C1",
        &["MUN5211DW1", "MUN5212DW1", "MUN5213DW1", "MUN5214DW1"],
    ),
    ("Q_Dual_NPN_NPN_BRT_No_R2_C1B2E2C2B1E1", &["IMH3A"]),
    ("Q_Dual_NPN_NPN_BRT_No_R2_E1B1C2E2B2C1", &["EMH3", "UMH3N"]),
    (
        "Q_Dual_NPN_PNP_BRT_E1B1C2E2B2C1",
        &[
            "MUN5311DW1",
            "MUN5312DW1",
            "MUN5313DW1",
            "MUN5314DW1",
            "MUN5330DW1",
            "MUN5331DW1",
            "MUN5332DW1",
            "MUN5333DW1",
            "MUN5334DW1",
            "MUN5335DW1",
            "MUN5336DW1",
        ],
    ),
    ("Q_Dual_PNP_NPN_BRT_E1B1C2E2B2C1", &[]),
    (
        "Q_Dual_PNP_PNP_BRT_E1B1C2E2B2C1",
        &["MUN5111DW1", "MUN5112DW1", "MUN5113DW1", "MUN5114DW1"],
    ),
];

pub(super) fn parent(name: &str) -> Option<&'static str> {
    DUAL_BIPOLARS
        .iter()
        .find(|(parent, derived)| *parent == name || derived.contains(&name))
        .map(|(parent, _)| *parent)
}

#[test]
fn dual_transistors_keep_both_dies_and_their_pin_assignments() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_BJT.kicad_sym");
    let items = files::load(&path, None)?;
    let mut seen = std::collections::BTreeSet::new();
    for (template, variants) in DUAL_BIPOLARS {
        for name in std::iter::once(template).chain(variants.iter().copied()) {
            assert!(seen.insert(name), "{name} duplicate");
            let item = items
                .iter()
                .find(|item| item.name == name)
                .ok_or_else(|| format!("{name} missing"))?;
            let Asset::Symbol(component) = &item.asset else {
                return Err(format!("{name} is not a symbol"));
            };
            assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
            check_dies(component, name, template);
            if name != template {
                check_part(component, name);
            }
        }
    }
    assert_eq!(seen.len(), 74);
    Ok(())
}

fn check_dies(component: &Component, name: &str, template: &str) {
    let fields = template.split('_').collect::<Vec<_>>();
    let ["Q", "Dual", first, second, .., roles] = fields.as_slice() else {
        panic!("{template} is not a dual transistor name");
    };
    assert_eq!(component.pins.len(), 6, "{name}");
    for (index, role) in roles.split_inclusive(['1', '2']).enumerate() {
        let pad = pin(component, name, role);
        let unit = if role.ends_with('1') { 1 } else { 2 };
        let electrical = if role.starts_with('B') {
            "input"
        } else {
            "passive"
        };
        assert_eq!(pad.number, (index + 1).to_string(), "{name} {role}");
        assert_eq!((pad.unit, pad.style), (unit, 0), "{name} {role}");
        assert_eq!(pad.electrical, electrical, "{name} {role}");
    }
    let biased = template.contains("_BRT_");
    assert!(
        component.artwork.graphics.iter().all(|g| g.style == 1
            || g.style == IEC_STYLE && (matches!(g.unit, 1 | 2) || biased && g.unit == 0)),
        "{name} unexpected common graphics"
    );
    for (unit, kind, role) in [(1, *first, "E1"), (2, *second, "E2")] {
        let polarity = match kind {
            "NPN" => 1,
            "PNP" => -1,
            _ => panic!("{name} unknown polarity"),
        };
        let lines = iec_unit_lines(component, unit);
        let shunt = biased && !template.contains("_No_R2_");
        assert_eq!(lines.len(), if shunt { 7 } else { 5 }, "{name} unit {unit}");
        let resistors = component
            .artwork
            .graphics
            .iter()
            .filter(|g| {
                g.style == IEC_STYLE
                    && (g.unit == 0 || g.unit == unit)
                    && matches!(g.geometry, tiara_parts::drawing::Geometry::Rectangle { .. })
            })
            .count();
        assert_eq!(
            resistors,
            usize::from(biased) + usize::from(shunt),
            "{name} unit {unit}"
        );
        let emitter = pin(component, name, role).position_nm[1].signum();
        let (tip, direction) = open_arrow(&lines, name);
        assert_eq!(tip[1].signum(), emitter, "{name} {role}");
        assert_eq!(direction, [polarity, polarity * emitter], "{name} {role}");
    }
}

fn check_part(component: &Component, name: &str) {
    let package = match name {
        "EMH3" => "Package_TO_SOT_SMD:SOT-563",
        "IMH3A" => "Package_TO_SOT_SMD:ROHM_SOT-457_ClockwisePinNumbering",
        "DMMT5401" => "Package_TO_SOT_SMD:SOT-23-6",
        "FMB2227A" | "FMB3946" => "Package_TO_SOT_SMD:SuperSOT-6",
        "MMDTA06" => "Package_TO_SOT_SMD:SC-74-6_1.55x2.9mm_P0.95mm",
        _ => "Package_TO_SOT_SMD:SOT-363_SC-70-6",
    };
    assert_eq!(component.field("Footprint"), package, "{name}");
    assert!(
        component.field("Datasheet").starts_with("https://"),
        "{name}"
    );
    let description = component.field("Description");
    match name {
        "EMH3" | "IMH3A" | "UMH3N" => {
            assert!(description.contains("R1 = 4.7kohms, no R2"));
            assert!(
                component
                    .field("Datasheet")
                    .starts_with("https://fscdn.rohm.com/")
            );
        }
        n if n.starts_with("MUN53") => assert!(description.contains("A NPN, B PNP")),
        "FFB2222A" => assert!(description.starts_with("500mA IC, 45V Vce,")),
        "MMDT5401" | "DMMT5401" => assert!(description.starts_with("200mA IC, 150V Vce,")),
        "FFB3906" => assert!(description.contains("Obsolete (onsemi)")),
        "FFB5551" => assert!(description.contains("Discontinued (onsemi)")),
        "FMB3946" => {
            assert!(description.contains("Not recommended for new design (onsemi)"));
            assert!(
                component
                    .field("ki_keywords")
                    .split_whitespace()
                    .any(|k| k == "NRND")
            );
        }
        _ => {}
    }
}
