// CERN connector symbols: contact count, numbering, placement and IEC artwork.
mod dsub;
mod keyed;

use super::{
    Asset, Fixture, Item,
    cern::{find, library},
    files,
    wiring::verify_wired_styles,
};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Fill, Geometry};

const PITCH: i32 = 2_540_000;
const LENGTH: i32 = 5_080_000;
const BODY: i32 = 7_620_000;
const LEAD: i32 = 2_286_000;
const RADIUS: i32 = 889_000;
const DEPTH: i32 = 889_000;
const HALF_HEIGHT: i32 = 190_500;
const SOCKET_DASH: i32 = 762_000;
const PIN_DASH: i32 = 2_730_500;
const SPLIT_TOTAL: usize = 160;

#[derive(Clone, Copy)]
enum Kind {
    Male,
    Female,
}

#[derive(Clone, Copy, Debug)]
enum Side {
    Left,
    Right,
}

impl Side {
    // X of a point `offset` inward from this side's terminal tip.
    const fn at(self, offset: i32) -> i32 {
        match self {
            Self::Left => offset,
            Self::Right => BODY - offset,
        }
    }
}

const fn side_of(x: i32, angle: i32) -> Option<Side> {
    if x == -LENGTH && angle == 0 {
        Some(Side::Left)
    } else if x == BODY + LENGTH && angle == 180 {
        Some(Side::Right)
    } else {
        None
    }
}

fn parse(name: &str) -> Option<(usize, Kind)> {
    let rest = name.strip_prefix("Connector ")?;
    let rest = rest.strip_suffix(" [alt]").unwrap_or(rest);
    let (digits, gender) = rest.split_once(' ')?;
    let kind = match gender {
        "Male" => Kind::Male,
        "Female" => Kind::Female,
        _ => return None,
    };
    let canonical = !digits.starts_with('0') && digits.bytes().all(|b| b.is_ascii_digit());
    if !canonical {
        return None;
    }
    digits.parse().ok().map(|count| (count, kind))
}

fn contact_count(sides: &[(Side, Vec<i32>)]) -> usize {
    sides.iter().map(|(_, ys)| ys.len()).sum()
}

const fn points(geometry: &Geometry) -> Option<&[[i32; 2]]> {
    match geometry {
        Geometry::Polyline { points } => Some(points.as_slice()),
        _ => None,
    }
}

fn joins(points: &[[i32; 2]], from: [i32; 2], to: [i32; 2]) -> bool {
    points == [from, to] || points == [to, from]
}

// Pin numbers survive even when CERN lays out the same family differently.
fn check_pad_order(name: &str, unit: u16, total: usize, body: &Drawing) -> Result<(), String> {
    let alternate = name.ends_with(" [alt]");
    let banked = name.ends_with(ALTIUM);
    let facing = banked
        || name == "Connector 13 Female [alt]"
        || matches!(total, 168 | 170)
        || (alternate
            && (total.is_multiple_of(2) || matches!(total, 11 | 23 | 27 | 33 | 37 | 41 | 51)));
    for pin in &body.pins {
        let [x, y] = pin.position_nm;
        let row = if total == 1 { 0 } else { (-y / PITCH) - 1 };
        let row = usize::try_from(row).map_err(|e| e.to_string())?;
        let right = x == BODY + LENGTH;
        assert!(!right || facing, "{name}");
        let pad = match (total, alternate) {
            (160, false) => 2 * row + usize::from(unit),
            (160, true) => 80 * usize::from(unit - 1) + 2 * row + 1 + usize::from(right),
            (168 | 170, true) => {
                if right {
                    total - row
                } else {
                    row + 1
                }
            }
            _ if banked => row + 1 + usize::from(right) * (total / 2),
            _ if split_mech(name) => row + 1 + usize::from(unit - 1) * (total / 2),
            _ if facing => 2 * row + 1 + usize::from(right),
            _ => row + 1,
        };
        assert_eq!(pin.number, pad.to_string(), "{name} unit {unit} row {row}");
    }
    Ok(())
}

fn rows(count: usize, single: bool) -> Result<Vec<i32>, String> {
    if single {
        return Ok(vec![-PITCH / 2]);
    }
    let count = i32::try_from(count).map_err(|e| e.to_string())?;
    Ok((1..=count).rev().map(|row| -PITCH * row).collect())
}

fn terminals(body: &Drawing, label: &str) -> Result<Vec<(Side, Vec<i32>)>, String> {
    let mut left = Vec::new();
    let mut right = Vec::new();
    for pin in &body.pins {
        let at = format!("{label} pad {}", pin.number);
        assert_eq!(pin.name, pin.number, "{at}");
        assert_eq!(pin.electrical, "bidirectional", "{at}");
        assert_eq!(pin.length_nm, LENGTH, "{at}");
        let [x, y] = pin.position_nm;
        let angle = i32::from(pin.angle);
        match side_of(x, angle) {
            Some(Side::Left) => left.push(y),
            Some(Side::Right) => right.push(y),
            None => return Err(format!("{at} at x {x} angle {angle}")),
        }
    }
    let single = body.pins.len() == 1 && !label.starts_with("Connector 1 Male [alt] ");
    let mut sides = Vec::new();
    for (side, mut ys) in [(Side::Left, left), (Side::Right, right)] {
        if ys.is_empty() {
            continue;
        }
        ys.sort_unstable();
        assert_eq!(ys, rows(ys.len(), single)?, "{label} {side:?} rows");
        sides.push((side, ys));
    }
    Ok(sides)
}

fn sockets(body: &Drawing, sides: &[(Side, Vec<i32>)], label: &str) {
    let arcs: Vec<_> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Arc { start, mid, end } => Some((*start, *mid, *end)),
            _ => None,
        })
        .collect();
    assert_eq!(arcs.len(), contact_count(sides), "{label} arcs");
    for (side, ys) in sides {
        let apex = side.at(LEAD);
        let centre = side.at(LEAD + RADIUS);
        for &y in ys {
            // Apex at the wire end, both ends on the centre line: opens inward.
            let found = arcs.iter().any(|(start, mid, end)| {
                *mid == [apex, y]
                    && start[0] == centre
                    && end[0] == centre
                    && start[1].min(end[1]) == y - RADIUS
                    && start[1].max(end[1]) == y + RADIUS
            });
            assert!(found, "{label} {side:?} socket at {y}");
        }
    }
}

fn blocks(body: &Drawing, sides: &[(Side, Vec<i32>)], label: &str) {
    let bars: Vec<_> = body
        .artwork
        .graphics
        .iter()
        .filter(|g| g.fill == Fill::Outline)
        .filter_map(|g| match &g.geometry {
            Geometry::Rectangle { start, end } => Some((*start, *end)),
            _ => None,
        })
        .collect();
    assert_eq!(bars.len(), contact_count(sides), "{label} blocks");
    for (side, ys) in sides {
        let near = side.at(LEAD);
        let far = side.at(LEAD + DEPTH);
        let (low, high) = (near.min(far), near.max(far));
        for &y in ys {
            let found = bars.iter().any(|(start, end)| {
                start[0].min(end[0]) == low
                    && start[0].max(end[0]) == high
                    && start[1].min(end[1]) == y - HALF_HEIGHT
                    && start[1].max(end[1]) == y + HALF_HEIGHT
            });
            assert!(found, "{label} {side:?} block at {y}");
        }
    }
}

fn artwork(body: &Drawing, sides: &[(Side, Vec<i32>)], kind: Kind, label: &str) {
    let graphics = &body.artwork.graphics;
    let contacts = contact_count(sides);
    let coupled = sides.iter().filter(|(_, ys)| ys.len() > 1).count();
    // One wire and one contact mark per pad, plus one coupling dash per side.
    assert_eq!(graphics.len(), 2 * contacts + coupled, "{label}");
    let dash_count = graphics
        .iter()
        .filter(|g| g.stroke.pattern == "dash")
        .count();
    assert_eq!(dash_count, coupled, "{label} dashes");
    let dashes: Vec<_> = graphics
        .iter()
        .filter(|g| g.stroke.pattern == "dash")
        .filter_map(|g| points(&g.geometry))
        .collect();
    let wires: Vec<_> = graphics
        .iter()
        .filter(|g| g.stroke.pattern != "dash")
        .filter_map(|g| points(&g.geometry))
        .collect();
    assert_eq!(wires.len(), contacts, "{label} wires");
    let dash_x = match kind {
        Kind::Female => SOCKET_DASH,
        Kind::Male => PIN_DASH,
    };
    for (side, ys) in sides {
        if let [first, .., last] = ys.as_slice() {
            let x = side.at(dash_x);
            let found = dashes.iter().any(|p| joins(p, [x, *first], [x, *last]));
            assert!(found, "{label} {side:?} dash");
        }
        for &y in ys {
            let tip = [side.at(0), y];
            let found = wires.iter().any(|p| joins(p, tip, [side.at(LEAD), y]));
            assert!(found, "{label} {side:?} wire at {y}");
        }
    }
    match kind {
        Kind::Female => sockets(body, sides, label),
        Kind::Male => blocks(body, sides, label),
    }
}

fn check_item(item: &Item, total: usize, kind: Kind, saved: &Path) -> Result<usize, String> {
    let split = total == SPLIT_TOTAL || split_mech(&item.name);
    let per_unit = if split { total / 2 } else { total };
    let last = if split { 2 } else { 1 };
    let mut numbers = Vec::with_capacity(total);
    for unit in 1..=last {
        let body = verify_wired_styles(item, unit, saved)?;
        let label = format!("{} unit {unit}", item.name);
        check_pad_order(&item.name, unit, total, &body)?;
        let sides = terminals(&body, &label)?;
        assert_eq!(contact_count(&sides), per_unit, "{label}");
        artwork(&body, &sides, kind, &label);
        for pin in &body.pins {
            let pad: usize = pin
                .number
                .parse()
                .map_err(|e| format!("{label} pad {}: {e}", pin.number))?;
            assert_eq!(pin.number, pad.to_string(), "{label}");
            numbers.push(pad);
        }
    }
    numbers.sort_unstable();
    let expected: Vec<usize> = (1..=total).collect();
    assert_eq!(numbers, expected, "{}", item.name);
    Ok(usize::from(split) + 1)
}

#[test]
fn cern_connectors_keep_contacts_and_artwork() -> Result<(), String> {
    let items = library("Connectors")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("cern_contacts.tsm");
    let (mut entries, mut units, mut contacts) = (0, 0, 0);
    for item in &items {
        let Some((total, kind)) = parse(&item.name) else {
            continue;
        };

        units += check_item(item, total, kind, &saved)?;
        entries += 1;
        contacts += total;
    }
    assert_eq!((entries, units, contacts), (196, 200, 7846));
    Ok(())
}

// Mounted connectors: contacts on unit 1, MTG anchors on unit 2.
fn parse_mounted(name: &str) -> Option<(usize, Kind, usize)> {
    let core = name.strip_suffix(" [alt]").unwrap_or(name);
    let (base, holes) = core.rsplit_once('+')?;
    let mounts = match holes {
        "2MTG" => 2,
        "4MTG" => 4,
        _ => return None,
    };
    let (total, kind) = parse(base)?;
    Some((total, kind, mounts))
}

fn check_mounting(
    item: &Item,
    prefix: &str,
    unit: u16,
    mounts: usize,
    saved: &Path,
) -> Result<(), String> {
    let name = &item.name;
    let shared = verify_wired_styles(item, unit, saved)?;
    let (_, standard) = super::wiring::probe_unit(item, unit, 1, &[], saved)?;
    assert_eq!(standard.artwork, shared.artwork, "{name} mounting graphics");
    assert!(!shared.artwork.graphics.is_empty(), "{name}");
    assert_eq!(shared.pins.len(), mounts, "{name} mounting pins");
    for n in 1..=mounts {
        let number = format!("{prefix}{n}");
        let row = i32::try_from(n).map_err(|e| e.to_string())?;
        let pin = shared
            .pins
            .iter()
            .find(|p| p.number == number)
            .ok_or_else(|| format!("{name} lacks {number}"))?;
        assert_eq!(pin.name, number, "{name}");
        assert_eq!(pin.length_nm, LENGTH, "{name}");
        assert_eq!(pin.electrical, "passive", "{name} {number}");
        assert_eq!(pin.position_nm, [-LENGTH, -PITCH * row], "{name} {number}");
        assert_eq!(i32::from(pin.angle), 0, "{name} {number} angle");
    }
    Ok(())
}

#[test]
fn cern_mounted_connectors_keep_contacts_and_anchors() -> Result<(), String> {
    let items = library("Connectors")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("cern_mounted.tsm");
    let (mut entries, mut units, mut contacts, mut holes) = (0, 0, 0, 0);
    for item in &items {
        let Some((total, kind, mounts)) = parse_mounted(&item.name) else {
            continue;
        };
        assert!(total < SPLIT_TOTAL, "{}", item.name);
        units += check_item(item, total, kind, &saved)? + 1;
        check_mounting(item, "MTG", 2, mounts, &saved)?;
        entries += 1;
        contacts += total;
        holes += mounts;
    }
    assert_eq!((entries, units, contacts, holes), (54, 108, 1576, 120));
    Ok(())
}

const MECH_PINS: usize = 2;
const ALTIUM: &str = " (Altium Display 3)";

fn split_mech(name: &str) -> bool {
    matches!(
        name,
        "Connector 80 Female + 2 MECH" | "Connector 120 Female + 2 MECH"
    )
}

fn parse_mech(name: &str) -> Option<(usize, Kind)> {
    let core = name.strip_suffix(ALTIUM).unwrap_or(name);
    let core = core.strip_suffix(" [alt]").unwrap_or(core);
    parse(core.strip_suffix(" + 2 MECH")?)
}

#[test]
fn cern_mech_connectors_keep_contacts_and_anchors() -> Result<(), String> {
    let items = library("Connectors")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("cern_mech.tsm");
    let mut entries = 0;
    let (mut units, mut contacts, mut holes) = (0, 0, 0);
    for item in &items {
        let Some((total, kind)) = parse_mech(&item.name) else {
            continue;
        };
        assert!(total < SPLIT_TOTAL, "{}", item.name);
        let signal = check_item(item, total, kind, &saved)?;
        let unit = u16::try_from(signal + 1).map_err(|e| e.to_string())?;
        check_mounting(item, "MECH", unit, MECH_PINS, &saved)?;
        entries += 1;
        units += signal + 1;
        contacts += total;
        holes += MECH_PINS;
    }
    assert_eq!((entries, units, contacts, holes), (40, 82, 1267, 80));
    Ok(())
}

const MEC_PINS: usize = 2;

// Every MEC entry, its contact count and the symbol formerly assigned to its
// footprint. A generic connector without anchors or a MECH-anchored one.
const MEC_ENTRIES: [(&str, usize, &str); 9] = [
    ("Connector 12 Female + 2 MEC", 12, "Connector 12 Female"),
    (
        "Connector 12 Female + 2 MEC [alt]",
        12,
        "Connector 12 Female [alt]",
    ),
    ("Connector 30 Female + 2 MEC", 30, "Connector 30 Female"),
    (
        "Connector 30 Female + 2 MEC [alt]",
        30,
        "Connector 30 Female [alt]",
    ),
    ("Connector 2 Male + 2 MEC", 2, "Connector 2 Male + 2 MECH"),
    ("Connector 6 Male + 2 MEC", 6, "Connector 6 Male + 2 MECH"),
    (
        "Connector 6 Male + 2 MEC [alt]",
        6,
        "Connector 6 Male + 2 MECH [alt]",
    ),
    (
        "Connector 10 Male + 2 MEC",
        10,
        "Connector 10 Male + 2 MECH",
    ),
    (
        "Connector 10 Male + 2 MEC [alt]",
        10,
        "Connector 10 Male + 2 MECH [alt]",
    ),
];

fn is_mec(name: &str) -> bool {
    name.strip_suffix(" [alt]")
        .unwrap_or(name)
        .ends_with(" + 2 MEC")
}

fn parse_mec(name: &str) -> Option<(usize, Kind)> {
    let core = name.strip_suffix(" [alt]").unwrap_or(name);
    parse(core.strip_suffix(" + 2 MEC")?)
}

fn mec_footprint(fixture: &Fixture, total: usize) -> Result<tiara_parts::Footprint, String> {
    use std::fmt::Write as _;
    let mut body = String::from(r#"(footprint "Package" (layer "F.Cu")"#);
    let numbers = (1..=total)
        .map(|n| n.to_string())
        .chain(["MEC1".into(), "MEC2".into()]);
    for (x, number) in numbers.enumerate() {
        write!(
            body,
            r#"(pad "{number}" smd rect (at {x} 0) (size 0.6 1.5) (layers "F.Cu"))"#
        )
        .map_err(|e| e.to_string())?;
    }
    body.push(')');
    let path = format!("Sockets.pretty/MEC{total}.kicad_mod");
    fixture.write(&path, &body)?;
    let mut items = files::load(&fixture.0.join(&path), None)?;
    let Some(Asset::Footprint(fp)) = items.pop().map(|item| item.asset) else {
        return Err(path);
    };
    Ok(fp)
}

fn check_single_lands(
    item: &Item,
    fp: &tiara_parts::Footprint,
    count: usize,
) -> Result<(), String> {
    let Asset::Symbol(current) = &item.asset else {
        return Err(item.name.clone());
    };
    let check = current.check_pads(fp);
    let mapping = check.mapping.ok_or_else(|| {
        format!(
            "{} missing {:?}, extra {:?}",
            item.name, check.missing, check.extra
        )
    })?;
    assert_eq!(mapping.len(), count);
    for group in mapping {
        let [index] = group.indices.as_slice() else {
            return Err(format!("Expected one land for {}", group.number));
        };
        assert!(!group.reserved);
        assert_eq!(fp.pads[*index].number, group.number);
    }
    Ok(())
}

fn check_mec_package(
    item: &Item,
    previous: &Item,
    fp: &tiara_parts::Footprint,
) -> Result<(), String> {
    let (Asset::Symbol(current), Asset::Symbol(former)) = (&item.asset, &previous.asset) else {
        return Err(item.name.clone());
    };
    check_single_lands(item, fp, fp.pads.len())?;
    for pin in &current.pins {
        let unit = if matches!(pin.number.as_str(), "MEC1" | "MEC2") {
            2
        } else {
            1
        };
        assert_eq!((pin.unit, pin.style), (unit, 0), "{}", pin.number);
    }
    let old = former.check_pads(fp);
    assert!(old.mapping.is_none());
    assert_eq!(old.extra, ["MEC1", "MEC2"]);
    if parse_mech(&previous.name).is_some() {
        assert_eq!(old.missing, ["MECH1", "MECH2"]);
    } else {
        assert!(old.missing.is_empty());
    }
    Ok(())
}

#[test]
fn cern_mec_connectors_keep_signal_and_mechanical_units() -> Result<(), String> {
    let items = library("Connectors")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("cern_mec.tsm");
    let mut found: Vec<&str> = items
        .iter()
        .map(|item| item.name.as_str())
        .filter(|name| is_mec(name))
        .collect();
    found.sort_unstable();
    let mut expected: Vec<&str> = MEC_ENTRIES.iter().map(|&(name, _, _)| name).collect();
    expected.sort_unstable();
    assert_eq!(found, expected, "MEC entries");
    let (mut units, mut contacts, mut holes) = (0, 0, 0);
    for (name, total, former) in MEC_ENTRIES {
        let item = find(&items, name)?;
        let (parsed, kind) = parse_mec(name).ok_or_else(|| format!("Unparsed {name}"))?;
        assert_eq!(parsed, total, "{name} contacts");
        assert!(
            parse(name).is_none() && parse_mech(name).is_none() && parse_mounted(name).is_none(),
            "{name} counted by another family"
        );
        let signal = check_item(item, total, kind, &saved)?;
        assert_eq!(signal, 1, "{name} signal units");
        check_mounting(item, "MEC", 2, MEC_PINS, &saved)?;
        let package = mec_footprint(&fixture, total)?;
        check_mec_package(item, find(&items, former)?, &package)?;
        units += signal + 1;
        contacts += total;
        holes += MEC_PINS;
    }
    assert_eq!((units, contacts, holes), (18, 118, 18));
    Ok(())
}

// CERN lists the number of signal contacts before the auxiliary count.
fn parse_plus(name: &str) -> Option<(usize, Kind, usize)> {
    let core = name.strip_suffix(" [alt]").unwrap_or(name);
    let core = core.strip_suffix(" GND").unwrap_or(core);
    let (base, tail) = core.split_once(" +")?;
    let extras = match tail.strip_prefix(' ').unwrap_or(tail) {
        "2" => 2,
        "4" => 4,
        _ => return None,
    };
    if base.ends_with(" [alt]") {
        return None;
    }
    let (total, kind) = parse(base)?;
    Some((total, kind, extras))
}

fn check_plus(item: &Item, saved: &Path) -> Result<Option<usize>, String> {
    let name = item.name.as_str();
    let base = name.strip_suffix(" [alt]").unwrap_or(name);
    // Plated anchors follow the + 4 grid but stay numbered and passive.
    let through = base
        .strip_suffix(" PTH")
        .filter(|core| core.ends_with(" + 4"));
    let Some((signals, kind, extras)) = parse_plus(through.unwrap_or(name)) else {
        return Ok(None);
    };
    let body = verify_wired_styles(item, 1, saved)?;
    let alternate = name.ends_with(" [alt]");
    let facing = alternate && signals.is_multiple_of(2);
    let columns = if facing { 2 } else { 1 };
    let lettered = matches!(
        base,
        "Connector 40 Male + 4"
            | "Connector 60 Male + 4"
            | "Connector 70 Male + 4"
            | "Connector 80 Male +4"
    );
    let passive = through.is_some()
        || matches!(
            base,
            "Connector 10 Female + 2" | "Connector 100 Male + 4" | "Connector 100 Female + 4"
        );
    let total = signals + extras;
    assert_eq!(body.pins.len(), total, "{name}");
    let mut left = Vec::new();
    let mut right = Vec::new();
    for index in 1..=total {
        let auxiliary = index > signals;
        let (number, electrical) = if auxiliary && lettered {
            (format!("G{}", index - signals), "power_in")
        } else if auxiliary && passive {
            (index.to_string(), "passive")
        } else {
            (index.to_string(), "bidirectional")
        };
        let pin = body
            .pins
            .iter()
            .find(|pin| pin.number == number)
            .ok_or_else(|| format!("{name} lacks pad {number}"))?;
        let label = format!("{name} pad {number}");
        assert_eq!(pin.name, number, "{label}");
        assert_eq!(pin.electrical, electrical, "{label}");
        assert_eq!(pin.length_nm, LENGTH, "{label}");
        // Preserve the gap above 41 and 42 in the original 50-position layout.
        let gap = name == "Connector 50 Female +2 [alt]" && index > 40;
        let row = index.div_ceil(columns) + usize::from(auxiliary) + usize::from(gap);
        let y = -PITCH * i32::try_from(row).map_err(|e| e.to_string())?;
        let (x, angle) = if facing && index.is_multiple_of(2) {
            right.push(y);
            (BODY + LENGTH, 180)
        } else {
            left.push(y);
            (-LENGTH, 0)
        };
        assert_eq!(pin.position_nm, [x, y], "{label}");
        assert_eq!(i32::from(pin.angle), angle, "{label}");
    }
    let mut sides = vec![(Side::Left, left)];
    if facing {
        sides.push((Side::Right, right));
    }
    artwork(&body, &sides, kind, name);
    Ok(Some(total))
}

const PTH_SIGNALS: usize = 80;
const PTH_TOTAL: usize = 84;

// 80 SMD contacts, four plated anchors 81..84 and two unnumbered NPTH pegs.
fn pth_footprint(fixture: &Fixture) -> Result<tiara_parts::Footprint, String> {
    use std::fmt::Write as _;
    let mut body = String::from(r#"(footprint "Package" (layer "F.Cu")"#);
    for n in 1..=PTH_SIGNALS {
        write!(
            body,
            r#"(pad "{n}" smd rect (at {n} 0) (size 0.6 1.5) (layers "F.Cu"))"#
        )
        .map_err(|e| e.to_string())?;
    }
    for n in PTH_SIGNALS + 1..=PTH_TOTAL {
        write!(
            body,
            r#"(pad "{n}" thru_hole circle (at {n} 4) (size 1.7 1.7) (drill 1) (layers "*.Cu" "*.Mask"))"#
        )
        .map_err(|e| e.to_string())?;
    }
    for x in [0, PTH_TOTAL + 1] {
        write!(
            body,
            r#"(pad "" np_thru_hole circle (at {x} 6) (size 1.1 1.1) (drill 1.1) (layers "*.Cu" "*.Mask"))"#
        )
        .map_err(|e| e.to_string())?;
    }
    body.push(')');
    let path = "Sockets.pretty/PTH80.kicad_mod";
    fixture.write(path, &body)?;
    let mut items = files::load(&fixture.0.join(path), None)?;
    let Some(Asset::Footprint(fp)) = items.pop().map(|item| item.asset) else {
        return Err(path.into());
    };
    Ok(fp)
}

fn check_pth_package(
    item: &Item,
    previous: &Item,
    fp: &tiara_parts::Footprint,
    kind: Kind,
) -> Result<(), String> {
    let Asset::Symbol(former) = &previous.asset else {
        return Err(previous.name.clone());
    };
    assert_eq!(fp.pads.len(), PTH_TOTAL + 2);
    check_single_lands(item, fp, PTH_TOTAL)?;
    let kept = match kind {
        Kind::Male => PTH_SIGNALS + 2,
        Kind::Female => PTH_SIGNALS,
    };
    assert_eq!(former.pins.len(), kept, "{}", previous.name);
    let old = former.check_pads(fp);
    let unmatched: Vec<String> = (kept + 1..=PTH_TOTAL).map(|n| n.to_string()).collect();
    assert!(old.mapping.is_none(), "{}", previous.name);
    assert!(old.missing.is_empty(), "{}", previous.name);
    assert_eq!(old.extra, unmatched, "{}", previous.name);
    Ok(())
}

#[test]
fn cern_connectors_with_extra_contacts_keep_layout() -> Result<(), String> {
    let items = library("Connectors")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("cern_plus_contacts.tsm");
    let mut matched = std::collections::BTreeSet::new();
    let mut contacts = 0;
    for item in &items {
        if let Some(count) = check_plus(item, &saved)? {
            assert!(matched.insert(item.name.as_str()), "{} twice", item.name);
            contacts += count;
        }
    }
    assert_eq!((matched.len(), contacts), (68, 3224));
    let package = pth_footprint(&fixture)?;
    for (kind, gender, prior) in [
        (Kind::Male, "Male", "Connector 80 Male +2"),
        (Kind::Female, "Female", "Connector 80 Female"),
    ] {
        for suffix in ["", " [alt]"] {
            let name = format!("Connector 80 {gender} + 4 PTH{suffix}");
            assert!(matched.contains(name.as_str()), "{name} unchecked");
            let previous = find(&items, &format!("{prior}{suffix}"))?;
            check_pth_package(find(&items, &name)?, previous, &package, kind)?;
        }
    }
    Ok(())
}
