use super::{Component, check_mosfet};

const N: &[&str] = &[
    "AO4842",
    "AO4892",
    "FDS6890A",
    "FDS6892A",
    "FDS6898A",
    "FDS6930A",
    "FDS6930B",
    "FDS9926A",
    "IRF7311PBF",
    "IRF7341PBF",
    "STS2DNE60",
    "Si9634DY",
    "Si9945BDY",
];
const P: &[&str] = &["DMP6050SSD", "IRF7324", "Si9948AEY"];
const COMPLEMENTARY: &[&str] = &[
    "FDS4559",
    "FDS4897AC",
    "FDS4897C",
    "FDS8960C",
    "FDS9934C",
    "IRF7309PBF",
    "IRF7343PBF",
    "Si4532DY",
    "Si4542DY",
];

pub(in super::super) fn is_so8_pair(name: &str) -> bool {
    N.contains(&name) || P.contains(&name) || COMPLEMENTARY.contains(&name)
}

pub(super) fn avalanche(name: &str, unit: u16) -> bool {
    matches!(
        name,
        "AO4892"
            | "IRF7311PBF"
            | "IRF7341PBF"
            | "Si9634DY"
            | "Si9945BDY"
            | "DMP6050SSD"
            | "FDS4897AC"
            | "FDS4897C"
            | "FDS8960C"
            | "IRF7343PBF"
    ) || (name == "FDS4559" && unit == 1)
}

pub(super) fn check(component: &Component, name: &str) {
    // The unit owning pads 1 and 2 stays A, even when the vendor calls it Q2.
    let reversed = matches!(name, "AO4842" | "FDS6892A" | "FDS6898A" | "FDS9926A");
    assert_eq!(component.pins.len(), 8, "{name}");
    for (number, role, unit) in [
        ("1", "S", 1),
        ("2", "G", 1),
        ("3", "S", 2),
        ("4", "G", 2),
        ("5", "D", 2),
        ("6", "D", 2),
        ("7", "D", 1),
        ("8", "D", 1),
    ] {
        let pad = component
            .pins
            .iter()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("{name} pad {number}"));
        let die = if reversed { 3 - unit } else { unit };
        assert_eq!((pad.unit, pad.style), (unit, 0), "{name} pad {number}");
        assert_eq!(pad.name, format!("{role}{die}"), "{name} pad {number}");
    }
    for unit in [1, 2] {
        let p_channel = P.contains(&name) || (COMPLEMENTARY.contains(&name) && unit == 2);
        check_mosfet(component, name, unit, if p_channel { -1 } else { 1 });
    }
    assert_eq!(
        component.field("Footprint"),
        "Package_SO:SOIC-8_3.9x4.9mm_P1.27mm"
    );
    let desc = component.field("Description");
    let keywords = component.field("ki_keywords");
    for (word, part) in [
        ("obsolete", "STS2DNE60"),
        ("NRND", "FDS4897C"),
        ("discontinued", "FDS4897C"),
        ("shipments", "FDS6898A"),
    ] {
        assert_eq!(
            keywords.split_whitespace().any(|w| w == word),
            name == part,
            "{name} {word}"
        );
    }
    match name {
        "STS2DNE60" => assert!(
            desc.contains("Obsolete (ST)") && desc.contains("230mOhm Rds(on) max at Vgs=10V")
        ),
        "FDS4897C" => {
            assert!(desc.contains("Discontinued (onsemi), not recommended for new design"));
        }
        "FDS6898A" => assert!(desc.contains("Last Shipments (onsemi)")),
        _ => {}
    }
}
