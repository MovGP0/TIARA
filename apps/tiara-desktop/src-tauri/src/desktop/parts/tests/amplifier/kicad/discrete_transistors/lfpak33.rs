use super::super::{Asset, Path, files};
use super::Point;

// Rds(on) test current, gate charge test current (A), and parts.
const PARTS: &[(u32, u32, &str)] = &[
    (
        5,
        5,
        "BUK7M27-80EX BUK7M33-60EX BUK7M42-60EX BUK7M45-40EX BUK7M67-60EX BUK9M120-100EX
         BUK9M156-100EX BUK9M42-60EX BUK9M43-100EX BUK9M52-40EX BUK9M53-60EX BUK9M85-60EX",
    ),
    (5, 10, "BUK9M34-100EX BUK9M35-80EX"),
    (
        10,
        10,
        "BUK7M15-60EX BUK7M17-80EX BUK7M19-60EX BUK7M21-40EX BUK7M22-80EX BUK9M15-60EX
         BUK9M17-30EX BUK9M19-60EX BUK9M23-80EX BUK9M24-40EX BUK9M24-60EX BUK9M28-80EX",
    ),
    (
        15,
        15,
        "BUK7M10-40EX BUK7M12-40EX BUK7M12-60EX BUK7M9R9-60EX BUK9M10-30EX BUK9M11-40EX
         BUK9M12-60EX BUK9M14-40EX",
    ),
    (
        20,
        20,
        "BUK7M6R3-40EX BUK7M8R0-40EX BUK9M6R6-30EX BUK9M7R2-40EX BUK9M9R1-40EX",
    ),
    (25, 10, "BUK9M5R2-30EX"),
];

pub(super) fn contains(name: &str) -> bool {
    name.starts_with("BUK")
        && PARTS
            .iter()
            .any(|(_, _, parts)| parts.split_ascii_whitespace().any(|part| part == name))
}

// The shared gate pin is 2.54 mm long, so the path first runs to x = 0.
pub(super) fn valid_gate(line: &[Point], lead: Point, inner: i32) -> bool {
    matches!(*line, [start, elbow, corner, bend, gate]
        if start == lead
            && lead[0] < 0
            && elbow == [0, lead[1]]
            && corner == [0, inner]
            && bend[0] > 0
            && bend[1] == inner
            && gate[0] == bend[0]
            && gate[1].signum() == -inner.signum()
            && (1_460_000..inner.abs()).contains(&gate[1].abs()))
}

#[test]
fn lfpak33_gate_requires_the_lead_extension() {
    let lead = [-2_540_000, 0];
    let inner = -2_540_000;
    let path = [
        lead,
        [0, 0],
        [0, inner],
        [508_000, inner],
        [508_000, 1_650_000],
    ];
    assert!(valid_gate(&path, lead, inner));
    assert!(!valid_gate(&path[1..], [0, 0], inner));
    let mut wrong_end = path;
    wrong_end[4][1] = -1_650_000;
    assert!(!valid_gate(&wrong_end, lead, inner));
}

#[test]
fn lfpak33_parts_keep_package_and_rating_conditions() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_FET.kicad_sym");
    let items = files::load(&path, None)?;
    let mut names = std::collections::BTreeSet::new();
    for &(ron_id, charge_id, parts) in PARTS {
        for name in parts.split_ascii_whitespace() {
            assert!(names.insert(name), "{name}");
            let part = items
                .iter()
                .find(|item| item.name == name)
                .ok_or_else(|| name.to_owned())?;
            let Asset::Symbol(component) = &part.asset else {
                panic!("{name}")
            };
            assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
            assert_eq!(
                component.field("Footprint"),
                "Package_TO_SOT_SMD:LFPAK33",
                "{name}"
            );
            assert_eq!(component.field("ki_fp_filters"), "LFPAK33*", "{name}");
            assert!(
                component
                    .field("Datasheet")
                    .starts_with("https://assets.nexperia.com/"),
                "{name}"
            );
            assert!(
                component
                    .field("ki_keywords")
                    .split_ascii_whitespace()
                    .any(|keyword| keyword == "avalanche"),
                "{name}"
            );
            check_ratings(name, component.field("Description"), ron_id, charge_id)?;
        }
    }
    assert_eq!(names.len(), 40);
    Ok(())
}

// The part number gives the maximum Rds(on) at the rated drive and Vds.
// Gate charge is specified at that same drive and 80% of rated Vds.
fn check_ratings(name: &str, description: &str, ron_id: u32, charge_id: u32) -> Result<(), String> {
    let invalid = || format!("{name}: {description}");
    let (drive, level, code) = if let Some(code) = name.strip_prefix("BUK9M") {
        (5, "Logic Level ", code)
    } else {
        (10, "", name.strip_prefix("BUK7M").ok_or_else(invalid)?)
    };
    let (ron_code, vds) = code
        .strip_suffix("EX")
        .and_then(|code| code.split_once('-'))
        .ok_or_else(invalid)?;
    let decimal = ron_code.replace('R', ".");
    let ron = decimal.strip_suffix(".0").unwrap_or(&decimal);
    let vds = vds.parse::<u32>().map_err(|error| error.to_string())?;
    let charge_vds = vds * 4 / 5;

    let rating = format!(
        "A Id (Vgs={drive}V, Tmb=25°C), {vds}V Vds, {level}N-Channel TrenchMOS MOSFET, \
         {ron}mOhm Rds(on) max at Vgs={drive}V"
    );
    let ron_conditions = format!(" (Id={ron_id}A, Tj=25°C), Qg ");
    let charge_conditions = format!(
        "nC typ at Vgs={drive}V, Vds={charge_vds}V, Id={charge_id}A, -55 to 175°C, LFPAK33"
    );
    let (drain, rest) = description
        .split_once(rating.as_str())
        .ok_or_else(invalid)?;
    let (second_limit, rest) = rest
        .split_once(ron_conditions.as_str())
        .ok_or_else(invalid)?;
    let charge = rest
        .strip_suffix(charge_conditions.as_str())
        .ok_or_else(invalid)?;
    positive(drain)?;
    positive(charge)?;

    if drive == 5 {
        let limit = second_limit
            .strip_prefix(" and ")
            .and_then(|text| text.strip_suffix("mOhm max at Vgs=10V"))
            .ok_or_else(invalid)?;
        assert!(positive(limit)? <= positive(ron)?, "{name} 10 V Rds(on)");
    } else {
        assert!(second_limit.is_empty(), "{name} has one Rds(on) limit");
    }
    Ok(())
}

fn positive(text: &str) -> Result<f64, String> {
    let value = text
        .parse::<f64>()
        .map_err(|error| format!("{text}: {error}"))?;
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(format!("{text} is not positive"))
    }
}
