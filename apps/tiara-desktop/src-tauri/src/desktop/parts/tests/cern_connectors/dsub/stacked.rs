use super::{
    Contact, Drawing, Fixture, Geometry, Kind, LENGTH, PITCH, check_artwork, find, library,
    verify_wired_styles,
};

// Stacked D-subs: unit 1 is the upper connector (U pads and mounts), unit 2 the lower (L pads).
struct Stack {
    name: &'static str,
    signals: i32,
    first_mount: i32,
    kinds: [Kind; 2],
}

impl Stack {
    const fn new(name: &'static str, signals: i32, first_mount: i32, kinds: [Kind; 2]) -> Self {
        Self {
            name,
            signals,
            first_mount,
            kinds,
        }
    }

    // The mixed stack numbers its upper plug in reverse contact order.
    const fn descends(&self, kind: Kind) -> bool {
        matches!(kind, Kind::Male) && matches!(self.kinds[1], Kind::Female)
    }

    // Pads from the top row down, followed by the mounts from left to right.
    fn pad_order(&self, upper: bool, kind: Kind) -> Vec<String> {
        let prefix = if upper { 'U' } else { 'L' };
        let mut pads: Vec<_> = (1..=self.signals)
            .map(|row| {
                let first = if row % 2 == 1 { 0 } else { self.signals / 2 };
                format!("{prefix}{}", first + row / 2 + 1)
            })
            .collect();
        if self.descends(kind) {
            pads.reverse();
        }
        if upper {
            pads.extend([self.first_mount, self.first_mount + 1].map(|pad| pad.to_string()));
        }
        pads
    }
}

const STACKS: [Stack; 8] = [
    Stack::new(
        "Connector D-sub 15 Female + 15 Male",
        15,
        16,
        [Kind::Male, Kind::Female],
    ),
    Stack::new("Connector D-sub 2x15 Female", 15, 16, [Kind::Female; 2]),
    Stack::new("Connector D-sub 2x25 Female", 25, 51, [Kind::Female; 2]),
    Stack::new("Connector D-sub 2x25 Male", 25, 51, [Kind::Male; 2]),
    Stack::new("Connector D-sub 2x37 Female", 37, 75, [Kind::Female; 2]),
    Stack::new("Connector D-sub 2x37 Male", 37, 75, [Kind::Male; 2]),
    Stack::new("Connector D-sub 2x9 Female", 9, 10, [Kind::Female; 2]),
    Stack::new("Connector D-sub 2x9 Male", 9, 10, [Kind::Male; 2]),
];

fn check_caption(body: &Drawing, signals: i32, upper: bool, at: &str) {
    let caption = if upper {
        "Upper Connector"
    } else {
        "Lower Connector"
    };
    let position = [12_700_000, -(signals + 1) * PITCH / 2];
    let captions = body
        .artwork
        .graphics
        .iter()
        .filter(|g| {
            matches!(&g.geometry, Geometry::Text { label }
                if label.value == caption
                    && label.at == position
                    // KiCad files may give symbol text angles in tenths of a degree.
                    && matches!(label.angle, 90 | 900))
        })
        .count();
    assert_eq!(captions, 1, "{at} caption");
}

fn check_stacked_unit(body: &Drawing, stack: &Stack, unit: u16, kind: Kind) {
    let at = format!("{} unit {unit}", stack.name);
    let upper = unit == 1;
    let mut ordered: Vec<_> = body.pins.iter().collect();
    ordered.sort_by_key(|pin| {
        let [x, y] = pin.position_nm;
        (pin.angle == 90, -y, x)
    });
    let pads: Vec<_> = ordered.iter().map(|pin| pin.number.clone()).collect();
    assert_eq!(pads, stack.pad_order(upper, kind), "{at} pad order");

    let (mut contacts, mut mounts) = (Vec::new(), Vec::new());
    for pin in ordered {
        let pad = &pin.number;
        assert_eq!(pin.shape, "line", "{at} pad {pad}");
        assert_eq!(pin.name, pin.number, "{at} pad {pad}");
        assert_eq!(pin.electrical, "passive", "{at} pad {pad}");
        let [x, y] = pin.position_nm;
        if pin.angle == 90 {
            assert!(pin.length_nm > 0, "{at} pad {pad} length");
            mounts.push([x, y + pin.length_nm]);
        } else {
            assert_eq!(pin.angle, 0, "{at} pad {pad} angle");
            assert_eq!(pin.length_nm, LENGTH, "{at} pad {pad} length");
            contacts.push(Contact {
                tip: [x + LENGTH, y],
                inward: 1,
            });
        }
    }
    assert_eq!(mounts.len(), if upper { 2 } else { 0 }, "{at} mounts");
    check_caption(body, stack.signals, upper, &at);
    check_artwork(
        body,
        &contacts,
        &mounts,
        kind,
        &at,
        Some(if upper { 'U' } else { 'L' }),
    );
}

#[test]
fn cern_stacked_dsubs_keep_both_connectors() -> Result<(), String> {
    let items = library("Connectors")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("cern_stacked_dsub.tsm");
    let mut pins = 0;
    for stack in &STACKS {
        let item = find(&items, stack.name)?;
        for (unit, kind) in (1_u16..).zip(stack.kinds) {
            let body = verify_wired_styles(item, unit, &saved)?;
            check_stacked_unit(&body, stack, unit, kind);
            pins += body.pins.len();
        }
    }
    assert_eq!(pins, 360);
    Ok(())
}
