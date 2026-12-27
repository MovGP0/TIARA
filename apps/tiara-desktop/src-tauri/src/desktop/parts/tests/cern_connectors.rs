// CERN connector symbols: contact count, numbering, placement and IEC artwork.
use super::{Fixture, Item, cern::library, wiring::verify_wired_styles};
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
