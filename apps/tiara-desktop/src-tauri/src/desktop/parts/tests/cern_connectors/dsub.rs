// CERN D-sub signal contacts, mounting pads and IEC artwork.
use super::super::dsub::check_outline;
use super::{
    DEPTH, Fixture, HALF_HEIGHT, Item, Kind, LEAD, LENGTH, PIN_DASH, PITCH, RADIUS, SOCKET_DASH,
    find, joins, library, points, verify_wired_styles,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Fill, Geometry};

const MOUNT_RADIUS: i32 = 317_500;
mod stacked;

const NAMES: &[&str] = &[
    "Connector D-sub 100 Female",
    "Connector D-sub 100 Female [alt]",
    "Connector D-sub 100 Male",
    "Connector D-sub 100 Male [alt]",
    "Connector D-sub 15 Female",
    "Connector D-sub 15 Female NoGND",
    "Connector D-sub 15 Female NoGND [alt]",
    "Connector D-sub 15 Female [alt]",
    "Connector D-sub 15 Male",
    "Connector D-sub 15 Male NoGND",
    "Connector D-sub 15 Male NoGND [alt]",
    "Connector D-sub 15 Male [alt]",
    "Connector D-sub 25 Female",
    "Connector D-sub 25 Female NoGND",
    "Connector D-sub 25 Female NoGND [alt]",
    "Connector D-sub 25 Female [alt]",
    "Connector D-sub 25 Male",
    "Connector D-sub 25 Male NoGND",
    "Connector D-sub 25 Male NoGND [alt]",
    "Connector D-sub 25 Male [alt]",
    "Connector D-sub 26 Female",
    "Connector D-sub 26 Female [alt]",
    "Connector D-sub 26 Male",
    "Connector D-sub 26 Male [alt]",
    "Connector D-sub 37 Female",
    "Connector D-sub 37 Female NoGND",
    "Connector D-sub 37 Female NoGND [alt]",
    "Connector D-sub 37 Female [alt]",
    "Connector D-sub 37 Male",
    "Connector D-sub 37 Male NoGND",
    "Connector D-sub 37 Male NoGND [alt]",
    "Connector D-sub 37 Male [alt]",
    "Connector D-sub 44 Female",
    "Connector D-sub 44 Female [alt]",
    "Connector D-sub 44 Male",
    "Connector D-sub 44 Male [alt]",
    "Connector D-sub 50 Female",
    "Connector D-sub 50 Female [alt]",
    "Connector D-sub 50 Male",
    "Connector D-sub 50 Male [alt]",
    "Connector D-sub 51 Female",
    "Connector D-sub 51 Female [alt]",
    "Connector D-sub 51 Male",
    "Connector D-sub 51 Male [alt]",
    "Connector D-sub 62 Female",
    "Connector D-sub 62 Female [alt]",
    "Connector D-sub 62 Male",
    "Connector D-sub 62 Male [alt]",
    "Connector D-sub 68 Female",
    "Connector D-sub 68 Female [alt]",
    "Connector D-sub 78 Female",
    "Connector D-sub 78 Female [alt]",
    "Connector D-sub 78 Male",
    "Connector D-sub 78 Male [alt]",
    "Connector D-sub 8 Male Power",
    "Connector D-sub 8 Male Power [alt]",
    "Connector D-sub 9 Female",
    "Connector D-sub 9 Female NoGND",
    "Connector D-sub 9 Female NoGND [alt]",
    "Connector D-sub 9 Female [alt]",
    "Connector D-sub 9 Male",
    "Connector D-sub 9 Male NoGND",
    "Connector D-sub 9 Male NoGND [alt]",
    "Connector D-sub 9 Male [alt]",
    "Connector HD-sub 15 Female",
    "Connector HD-sub 15 Female [alt]",
    "Connector HD-sub 15 Male",
    "Connector HD-sub 15 Male [alt]",
    "Connector HD-sub 26 Female",
    "Connector HD-sub 26 Female [alt]",
    "Connector HD-sub 26 Male",
    "Connector HD-sub 26 Male [alt]",
];

#[derive(Clone, Copy)]
struct Contact {
    tip: [i32; 2],
    inward: i32,
}

impl Contact {
    const fn at(self, offset: i32) -> [i32; 2] {
        [self.tip[0] + self.inward * offset, self.tip[1]]
    }
}

fn parse(name: &str) -> Option<(usize, usize, Kind)> {
    let rest = name
        .strip_prefix("Connector D-sub ")
        .or_else(|| name.strip_prefix("Connector HD-sub "))?;
    let mut words = rest.split(' ');
    let signals = words.next()?.parse().ok()?;
    let kind = match words.next()? {
        "Male" => Kind::Male,
        "Female" => Kind::Female,
        _ => return None,
    };
    let mounts = if words.any(|word| word == "NoGND") {
        0
    } else {
        2
    };
    Some((signals, mounts, kind))
}

fn is_mark(geometry: &Geometry, solid: bool, contact: Contact, kind: Kind) -> bool {
    let [near, y] = contact.at(LEAD);
    match (kind, geometry) {
        (Kind::Female, Geometry::Arc { start, mid, end }) => {
            let [centre, _] = contact.at(LEAD + RADIUS);
            !solid
                && *mid == [near, y]
                && joins(&[*start, *end], [centre, y - RADIUS], [centre, y + RADIUS])
        }
        (Kind::Male, Geometry::Rectangle { start, end }) => {
            let [far, _] = contact.at(LEAD + DEPTH);
            let low = [start[0].min(end[0]), start[1].min(end[1])];
            let high = [start[0].max(end[0]), start[1].max(end[1])];
            solid
                && low == [near.min(far), y - HALF_HEIGHT]
                && high == [near.max(far), y + HALF_HEIGHT]
        }
        _ => false,
    }
}

fn check_two_rows(body: &Drawing, count: i32, kind: Kind, at: &str, port: Option<char>) {
    let graphics = &body.artwork.graphics;
    let mid_y = -(count + 1) * 1_270_000;
    let span = (count - 1) * 860_000;
    check_outline(
        body,
        [
            [4_080_000, mid_y + span + 2_550_000],
            [10_620_000, mid_y - span - 1_680_000],
        ],
        1_500_000,
        1_090_000,
    );
    let male = matches!(kind, Kind::Male);
    let fill = if male { Fill::Outline } else { Fill::None };
    let mut pad = 0;
    for (x, width) in [(5_750_000, count / 2 + 1), (8_950_000, count / 2)] {
        for index in 0..width {
            pad += 1;
            let number = pad.to_string();
            let position = if at.ends_with("[alt]") {
                pad
            } else {
                let row = 2 * index + 1 + i32::from(width == count / 2);
                if male && (port.is_none() || at.contains('+')) {
                    count + 1 - row
                } else {
                    row
                }
            };
            let terminal = port.map_or_else(|| number.clone(), |p| format!("{p}{pad}"));
            assert_eq!(
                body.terminal(&terminal).map(|p| p.position_nm),
                Some([-LENGTH, -PITCH * position]),
                "{at} terminal {number}"
            );
            let step = 2 * index + 1 - width;
            let y = mid_y + 1_720_000 * if male { step } else { -step };
            assert!(graphics.iter().any(|g| g.fill==fill && matches!(&g.geometry, Geometry::Circle{center,radius_nm:390_000} if *center==[x,y])),"{at} face {number}");
            assert!(graphics.iter().any(|g|matches!(&g.geometry,Geometry::Text{label} if label.value==number && label.at==[x,y+1_150_000])),"{at} label {number}");
        }
    }
}

fn check_artwork(
    body: &Drawing,
    contacts: &[Contact],
    mounts: &[[i32; 2]],
    kind: Kind,
    at: &str,
    port: Option<char>,
) {
    let graphics = &body.artwork.graphics;
    let line = |dashed: bool, from: [i32; 2], to: [i32; 2]| {
        graphics.iter().any(|g| {
            (g.stroke.pattern == "dash") == dashed
                && points(&g.geometry).is_some_and(|p| joins(p, from, to))
        })
    };
    let mut banks: BTreeMap<(i32, i32), BTreeSet<i32>> = BTreeMap::new();
    for &contact in contacts {
        let [x, y] = contact.tip;
        let fresh = banks.entry((x, contact.inward)).or_default().insert(y);
        assert!(fresh, "{at} overlapping contact at {x}, {y}");
        assert!(
            line(false, contact.tip, contact.at(LEAD)),
            "{at} wire at {x}, {y}"
        );
        let marked = graphics
            .iter()
            .any(|g| is_mark(&g.geometry, g.fill == Fill::Outline, contact, kind));
        assert!(marked, "{at} contact mark at {x}, {y}");
    }
    let offset = match kind {
        Kind::Female => SOCKET_DASH,
        Kind::Male => PIN_DASH,
    };
    assert!(matches!(banks.len(), 1 | 2), "{at} signal banks");
    for ((x, inward), ys) in &banks {
        assert!(ys.len() > 1, "{at} isolated contact");
        for (low, high) in ys.iter().zip(ys.iter().skip(1)) {
            assert!(high - low >= PITCH, "{at} signal pitch");
        }
        if let (Some(&low), Some(&high)) = (ys.first(), ys.last()) {
            let dash = x + inward * offset;
            assert!(line(true, [dash, low], [dash, high]), "{at} dash at {dash}");
        }
    }
    let dashes = graphics
        .iter()
        .filter(|g| g.stroke.pattern == "dash")
        .count();
    assert_eq!(dashes, banks.len(), "{at} dashes");
    if let [a, b] = mounts {
        assert!((a[0] - b[0]).abs() > 2 * MOUNT_RADIUS, "{at} mount spacing");
    }
    for [x, y] in mounts {
        let ringed = graphics.iter().any(|g| match &g.geometry {
            Geometry::Circle { center, radius_nm } => {
                g.fill == Fill::None
                    && *radius_nm == MOUNT_RADIUS
                    && center[0] == *x
                    && center[1] == y + MOUNT_RADIUS
            }
            _ => false,
        });
        assert!(ringed, "{at} mount circle above {x}, {y}");
    }
    let mut expected = 2 * contacts.len() + banks.len() + mounts.len();
    if at.starts_with("Connector D-sub ")
        && let Ok(count @ (9 | 15 | 25 | 37)) = i32::try_from(contacts.len())
    {
        check_two_rows(body, count, kind, at, port);
        expected += usize::from(port.is_some());
        expected += 8 + 2 * contacts.len();
    }
    assert_eq!(graphics.len(), expected, "{at} graphics");
}

fn check_body(body: &Drawing, signals: usize, kind: Kind, at: &str) -> Result<Vec<usize>, String> {
    let (mut pads, mut contacts, mut mounts) = (Vec::new(), Vec::new(), Vec::new());
    for pin in &body.pins {
        let pad = pin.number.parse::<usize>().map_err(|e| e.to_string())?;
        assert_eq!(pin.shape, "line", "{at}");
        assert_eq!(pin.name, pin.number, "{at}");
        assert_eq!(pin.electrical, "passive", "{at} pad {pad}");
        let [x, y] = pin.position_nm;
        let angle = i32::from(pin.angle);
        assert_eq!(angle == 90, pad > signals, "{at} pad {pad} angle");
        if angle == 90 {
            assert!(pin.length_nm > 0, "{at} pad {pad} length");
            mounts.push([x, y + pin.length_nm]);
        } else {
            assert!(matches!(angle, 0 | 180), "{at} pad {pad} angle {angle}");
            assert_eq!(pin.length_nm, LENGTH, "{at} pad {pad} length");
            let inward = if angle == 0 { 1 } else { -1 };
            contacts.push(Contact {
                tip: [x + inward * LENGTH, y],
                inward,
            });
        }
        pads.push(pad);
    }
    check_artwork(body, &contacts, &mounts, kind, at, None);
    Ok(pads)
}

fn check_item(item: &Item, saved: &Path) -> Result<usize, String> {
    let name = &item.name;
    let (signals, mounts, kind) = parse(name).ok_or_else(|| name.clone())?;
    let body = verify_wired_styles(item, 1, saved)?;
    let mut pads = check_body(&body, signals, kind, name)?;
    pads.sort_unstable();
    assert!(
        pads.iter().copied().eq(1..=signals + mounts),
        "{name} pads {pads:?}"
    );
    Ok(pads.len())
}

#[test]
fn cern_dsubs_keep_contacts_mounts_and_artwork() -> Result<(), String> {
    let items = library("Connectors")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("cern_dsub.tsm");
    let mut pins = 0;
    for name in NAMES {
        pins += check_item(find(&items, name)?, &saved)?;
    }
    assert_eq!((NAMES.len(), pins), (72, 2760));
    Ok(())
}
