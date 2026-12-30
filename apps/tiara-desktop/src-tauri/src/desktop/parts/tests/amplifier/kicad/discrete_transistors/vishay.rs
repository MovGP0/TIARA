use super::super::{Asset, Path, files};
use super::{Component, Geometry};
use std::collections::BTreeSet;

// Name, polarity (-1 for P-channel), Vishay document number, and ratings.
type Part = (&'static str, i32, u32, &'static str);

struct Package {
    footprint: &'static str,
    // Roles of pads 1, 2, ... in order. A dash is a number the symbol omits.
    roles: &'static str,
    parts: &'static [Part],
}

#[rustfmt::skip]
const PACKAGES: &[Package] = &[
    Package { footprint: "Package_SO:PowerPAK_SO-8_Single", roles: "SSSGD", parts: &[
        ("Si7141DP", -1, 65596, "-20V Vds, -60A Id (Tc=25°C, package limit), -42.7A Id (Ta=25°C, 10s), 1.9mOhm Rds(on) max at Vgs=-10V and Id=-25A, PowerPAK SO-8"),
        ("Si7336ADP", 1, 73152, "30V Vds, 30A Id (Ta=25°C, 1in² FR4), 3mOhm Rds(on) max at Vgs=10V and Id=25A, PowerPAK SO-8"),
        ("Si7450DP", 1, 71432, "200V Vds, 19.8A Id (Tc=25°C), 3.2A Id (Ta=25°C, steady state), 80mOhm Rds(on) max at Vgs=10V and Id=4A, PowerPAK SO-8"),
        ("SiR696DP", 1, 65689, "125V Vds, 60A Id (Tc=25°C, package limit), 16.4A Id (Ta=25°C, 10s), 11.5mOhm Rds(on) max at Vgs=10V and Id=20A, PowerPAK SO-8"),
    ] },
    Package { footprint: "TIARA:Vishay_PowerPAK_SO-8L_Single_P1.27mm", roles: "SSSGD", parts: &[
        ("SQJ409EP", -1, 77707, "-40V Vds, -60A Id (Tc=25°C, package limit), 7mOhm Rds(on) max at Vgs=-10V and Id=-10A, PowerPAK SO-8L"),
    ] },
    Package { footprint: "Package_SO:Vishay_PowerPAK_1212-8_Single", roles: "SSSGD", parts: &[
        ("Si7617DN", -1, 65164, "-30V Vds, -35A Id (Tc=25°C, package limit), -13.9A Id (Ta=25°C, 10s), 12.3mOhm Rds(on) max at Vgs=-10V and Id=-13.9A, PowerPAK 1212-8"),
        ("SiS415DNT", -1, 63684, "-20V Vds, -35A Id (Tc=25°C, package limit), -22.6A Id (Ta=25°C, 10s), 4mOhm Rds(on) max at Vgs=-10V and Id=-20A, PowerPAK 1212-8, thin 0.8mm max"),
        ("SiS443DN", -1, 63253, "-40V Vds, -35A Id (Tc=25°C, package limit), -13.3A Id (Ta=25°C, 10s), 11.7mOhm Rds(on) max at Vgs=-10V and Id=-15A, PowerPAK 1212-8"),
        ("SiS454DN", 1, 66707, "20V Vds, 35A Id (Tc=25°C, package limit), 25A Id (Ta=25°C, 10s), 3.7mOhm Rds(on) max at Vgs=10V and Id=20A, PowerPAK 1212-8"),
        ("SiSS27DN", -1, 62847, "-30V Vds, -50A Id (Tc=25°C, package limit), -23A Id (Ta=25°C, 10s), 5.6mOhm Rds(on) max at Vgs=-10V and Id=-15A, PowerPAK 1212-8S"),
    ] },
    Package { footprint: "Package_TO_SOT_SMD:Vishay_PowerPAK_SC70-6L_Single", roles: "D-GS", parts: &[
        ("SiA449DJ", -1, 62644, "-30V Vds, -12A Id (Tc=25°C, package limit), -10.4A Id (Ta=25°C, 5s), 20mOhm Rds(on) max at Vgs=-10V and Id=-6A, PowerPAK SC70-6L"),
        ("SiA453EDJ", -1, 62864, "-30V Vds, -24A Id (Tc=25°C), -10A Id (Ta=25°C, 5s), 18.5mOhm Rds(on) max at Vgs=-10V and Id=-5A, gate-source ESD protection (4kV HBM typ), PowerPAK SC70-6L"),
        ("SiA462DJ", 1, 63269, "30V Vds, 12A Id (Tc=25°C, package limit), 12A Id (Ta=25°C, 5s, package limit), 18mOhm Rds(on) max at Vgs=10V and Id=9A, PowerPAK SC70-6L"),
    ] },
    Package { footprint: "TIARA:Vishay_PowerPAK_8x8L_BWL_P2mm", roles: "GSSSD", parts: &[
        ("SQJQ131EL", -1, 77936, "-30V Vds, -280A Id (Tc=25°C), 1.4mOhm Rds(on) max at Vgs=-10V and Id=-10A, 82nC Qgd typ at Vds=-15V and Id=-30A, -55 to 175°C, PowerPAK 8x8L BWL"),
    ] },
];

fn find(name: &str) -> Option<(&'static Package, &'static Part)> {
    PACKAGES
        .iter()
        .find_map(|package| Some((package, package.parts.iter().find(|part| part.0 == name)?)))
}

pub(super) fn stacked_sources(name: &str) -> bool {
    find(name).is_some_and(|(package, _)| package.roles == "SSSGD")
}

pub(super) fn contains(name: &str) -> bool {
    find(name).is_some()
}

pub(super) fn avalanche(name: &str) -> bool {
    contains(name) && !matches!(name, "SiA449DJ" | "SiA462DJ")
}

pub(super) fn clamped(name: &str) -> bool {
    name == "SiA453EDJ"
}

pub(super) fn parts_on(footprint: &str) -> impl Iterator<Item = &'static str> {
    PACKAGES
        .iter()
        .filter(move |package| package.footprint == footprint)
        .flat_map(|package| package.parts.iter().map(|part| part.0))
}

pub(super) fn check(component: &Component, name: &str) {
    let Some((package, &(_, polarity, ..))) = find(name) else {
        panic!("{name} is not listed")
    };
    assert!(
        component
            .artwork
            .graphics
            .iter()
            .all(|graphic| graphic.style != 0),
        "{name} unexpected common graphics"
    );
    let roles = package.roles.chars().enumerate();
    let expected: Vec<_> = roles
        .filter(|(_, role)| *role != '-')
        .map(|(index, role)| ((index + 1).to_string(), role.to_string()))
        .collect();
    let mut actual: Vec<_> = component
        .pins
        .iter()
        .map(|p| (p.number.clone(), p.name.clone()))
        .collect();
    actual.sort_unstable();
    assert_eq!(actual, expected, "{name} pads");
    for pin in &component.pins {
        let (at, kind) = match pin.name.as_str() {
            "G" => ([-5_080_000, 0], "input"),
            "S" => ([2_540_000, -5_080_000], "passive"),
            _ => ([2_540_000, 5_080_000], "passive"),
        };
        assert_eq!((pin.unit, pin.style), (1, 0), "{name} {}", pin.number);
        assert_eq!(pin.position_nm, at, "{name} {}", pin.number);
        assert_eq!(pin.shape, "line", "{name} {}", pin.number);
        assert_eq!(pin.electrical, kind, "{name} {}", pin.number);
    }
    check_standard_polarity(component, name, polarity);
    super::directfet::check_rails(component, name, 1);
    super::check_mosfet(component, name, 1, polarity);
    if clamped(name) {
        check_gate_clamp(component, name);
    }
}

// The substrate arrow and body diode are the only closed triangles.
fn check_standard_polarity(component: &Component, name: &str, polarity: i32) {
    let mut actual = Vec::new();
    for graphic in &component.artwork.graphics {
        if graphic.style == 1
            && let Geometry::Polyline { points } = &graphic.geometry
            && let [tip, a, b, end] = points.as_slice()
            && tip == end
        {
            actual.push([0, 1].map(|axis| (2 * tip[axis] - a[axis] - b[axis]).signum()));
        }
    }
    actual.sort_unstable();
    let mut expected = [[-polarity, 0], [0, polarity]];
    expected.sort_unstable();
    assert_eq!(actual, expected, "{name} Standard polarity");
}

// Two opposed avalanche diodes with joined anodes run from gate to source.
fn check_gate_clamp(component: &Component, name: &str) {
    let lines = super::iec_unit_lines(component, 1);
    let mut clamps: Vec<_> = lines
        .iter()
        .filter_map(|line| match **line {
            [base, corner, apex, end] if base == end && base[1] == corner[1] && apex[0] < 0 => {
                Some((apex, (apex[1] - base[1]).signum()))
            }
            _ => None,
        })
        .collect();
    clamps.sort_unstable_by_key(|(apex, _)| apex[1]);
    let [(lower, -1), (upper, 1)] = clamps.as_slice() else {
        panic!("{name} needs two opposed gate clamps: {clamps:?}")
    };
    assert_eq!(lower[0], upper[0], "{name} clamps share one branch");
    for (apex, inward) in [(lower, 1), (upper, -1)] {
        assert!(
            lines.iter().any(|line| matches!(**line, [from, to, hook]
                if from[1] == apex[1] && to[1] == apex[1] && from[0] < apex[0] && apex[0] < to[0]
                    && hook[0] == to[0] && (hook[1] - to[1]).signum() == inward)),
            "{name} clamp cathode at {apex:?}"
        );
    }
    let source = super::unit_pin(component, name, "S", 1);
    let inner = source.position_nm[1] + source.length_nm;
    assert!(
        lines
            .iter()
            .any(|line| matches!(**line, [tap, down, across, up, end]
            if (-2_540_000..0).contains(&tap[0]) && tap == [upper[0], 0]
                && down[0] == tap[0] && down[1] < lower[1] && across[1] == down[1]
                && (0..800_000).contains(&across[0]) && up == [across[0], inner] && end[1] == inner
                && lines.iter().any(|rail| matches!(**rail, [_, _, _, last] if last == end)))),
        "{name} clamp must join gate and source"
    );
}

#[test]
fn vishay_parts_keep_package_rating_and_protection() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_FET.kicad_sym");
    let items = files::load(&path, None)?;
    let mut names = BTreeSet::new();
    for package in PACKAGES {
        let (_, pattern) = package.footprint.split_once(':').ok_or("missing library")?;
        for &(name, polarity, document, rating) in package.parts {
            assert!(names.insert(name), "{name} listed twice");
            let component = items
                .iter()
                .find_map(|item| match &item.asset {
                    Asset::Symbol(symbol) if item.name == name => Some(symbol),
                    _ => None,
                })
                .ok_or_else(|| format!("{name} is missing"))?;
            let channel = if polarity < 0 { "P" } else { "N" };
            let sheet = name.to_ascii_lowercase();
            for (field, expected) in [
                ("Value", name.to_owned()),
                ("Footprint", package.footprint.to_owned()),
                ("ki_fp_filters", pattern.replace('_', "?")),
                (
                    "Datasheet",
                    format!("https://www.vishay.com/docs/{document}/{sheet}.pdf"),
                ),
                ("Description", format!("{channel}-Channel MOSFET, {rating}")),
            ] {
                assert_eq!(component.field(field), expected, "{name} {field}");
            }
            assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
            let keywords = component.field("ki_keywords");
            assert!(!keywords.contains(','), "{name} keyword punctuation");
            let has = |word: &str| keywords.split_ascii_whitespace().any(|k| k == word);
            assert_eq!(
                (has("PMOS"), has("NMOS")),
                (polarity < 0, polarity > 0),
                "{name}"
            );
            assert_eq!(has("avalanche"), avalanche(name), "{name}");
            assert_eq!(has("ESD"), clamped(name), "{name}");
            assert_eq!(has("AEC-Q101"), name.starts_with("SQJ"), "{name}");
        }
    }
    assert_eq!(names.len(), 14);
    Ok(())
}
