//! Final placement uses the unrounded drawing, even when Auto Wire is off.
//! The router's integral obstacle boxes describe grid lines, not occupied area.
use super::{
    Document, Edit, PartSymbol, Point, routing, schematic_pictures, symbols::Bounds, title_blocks,
};
use std::collections::{BTreeMap, BTreeSet};

type Boxes = BTreeMap<u32, Bounds>;

pub(super) mod paste;

impl Edit {
    pub(super) const fn changes_placement(&self) -> bool {
        matches!(
            self,
            Self::Place { .. }
                | Self::Paste {}
                | Self::Move { .. }
                | Self::Drag { .. }
                | Self::ComponentPlacement(_)
                | Self::DragPicture { .. }
                | Self::DragTitleBlock { .. }
                | Self::Rotate {}
                | Self::RotateLeft {}
                | Self::Mirror {}
        )
    }
}

impl Bounds {
    fn span(a: Point, b: Point) -> Self {
        Self {
            left: a.x.min(b.x).into(),
            right: a.x.max(b.x).into(),
            top: a.y.min(b.y).into(),
            bottom: a.y.max(b.y).into(),
        }
    }

    fn translated(self, x: i32, y: i32) -> Self {
        self.shifted(f64::from(x), f64::from(y))
    }

    const fn shifted(self, x: f64, y: f64) -> Self {
        Self {
            left: self.left + x,
            top: self.top + y,
            right: self.right + x,
            bottom: self.bottom + y,
        }
    }

    const fn union(self, b: Self) -> Self {
        Self {
            left: self.left.min(b.left),
            top: self.top.min(b.top),
            right: self.right.max(b.right),
            bottom: self.bottom.max(b.bottom),
        }
    }

    fn intersects(self, b: Self) -> bool {
        self.left < b.right && b.left < self.right && self.top < b.bottom && b.top < self.bottom
    }

    // Same padding and heading clearance as GroupFrames in SchematicGroups.tsx.
    fn framed(self) -> Self {
        const PAD: f64 = 14.0 / 12.0;
        Self {
            left: self.left - PAD,
            top: self.top - 44.0 / 12.0,
            right: self.right + PAD,
            bottom: self.bottom + PAD,
        }
    }
}

fn drawing_extents(doc: &Document, parts: &Boxes) -> Boxes {
    let mut extents = parts.clone();
    for wire in doc.wires() {
        extents.insert(wire.id.number(), Bounds::span(wire.from, wire.to));
    }
    for shape in doc.shapes() {
        extents.insert(shape.id.number(), Bounds::span(shape.from, shape.to));
    }
    for note in doc.notes() {
        extents.insert(
            note.id.number(),
            Bounds::span(note.at, note.marker.map_or(note.at, |m| m.reference)),
        );
    }
    for label in doc.virtual_connections().0 {
        extents.insert(label.id.number(), Bounds::span(label.at, label.at));
    }
    for p in schematic_pictures::project(doc) {
        extents.insert(
            p.id,
            Bounds {
                left: p.x,
                top: p.y,
                right: p.x + p.width,
                bottom: p.y + p.height,
            },
        );
    }
    for t in title_blocks::project(doc) {
        extents.insert(
            t.id,
            Bounds {
                left: t.x,
                top: t.y,
                right: t.x + t.width,
                bottom: t.y + t.height,
            },
        );
    }
    extents
}

#[derive(Default)]
pub(super) struct Layout {
    occupied: Boxes,
    members: BTreeMap<u32, BTreeSet<u32>>,
}

impl Layout {
    pub(super) fn project(doc: &Document, symbols: &[PartSymbol]) -> Self {
        let mapped: Boxes = symbols.iter().map(|s| (s.id, s.bounds)).collect();
        let mut layout = Self::default();
        for part in doc.parts().iter().filter(|p| !p.hidden) {
            let id = part.id.number();
            let b = routing::oriented(part, mapped.get(&id).copied());
            layout
                .occupied
                .insert(id, b.translated(part.at.x, part.at.y));
        }
        if !doc.groups().is_empty() {
            let extents = drawing_extents(doc, &layout.occupied);
            for group in doc.group_views() {
                let ids: BTreeSet<_> = group.members.iter().map(|id| id.number()).collect();
                let bounds = ids
                    .iter()
                    .filter_map(|id| extents.get(id).copied())
                    .reduce(Bounds::union);
                if let Some(b) = bounds {
                    layout.occupied.insert(group.id.number(), b.framed());
                    layout.members.insert(group.id.number(), ids);
                }
            }
        }
        layout
    }

    fn related(&self, a: u32, b: u32) -> bool {
        match (self.members.get(&a), self.members.get(&b)) {
            // A drawing item has one direct owner. Only ancestors share descendants.
            (Some(x), Some(y)) => !x.is_disjoint(y),
            (Some(x), None) => x.contains(&b),
            (None, Some(y)) => y.contains(&a),
            (None, None) => false,
        }
    }

    fn collision(&self, id: u32, at: Bounds, old: Option<&Self>) -> Option<u32> {
        self.occupied.iter().find_map(|(&other, &b)| {
            if other == id || !at.intersects(b) || self.related(id, other) {
                return None;
            }
            // Pasting preserves the source's internal layout as one unit.
            if old.is_some_and(|prior| {
                !prior.occupied.contains_key(&id) && !prior.occupied.contains_key(&other)
            }) {
                return None;
            }
            // Imported sheets can already have intersecting symbol bounds.
            // Translating both unchanged as one unit creates no new contact.
            if let Some(previous) = old
                && let (Some(a0), Some(b0)) =
                    (previous.occupied.get(&id), previous.occupied.get(&other))
            {
                let dx = at.left - a0.left;
                let dy = at.top - a0.top;
                if a0.intersects(*b0) && a0.shifted(dx, dy) == at && b0.shifted(dx, dy) == b {
                    return None;
                }
            }
            Some(other)
        })
    }

    pub(super) fn permits_nudge(&self, id: u32, dx: i32, dy: i32) -> bool {
        self.occupied
            .get(&id)
            .is_some_and(|b| self.collision(id, b.translated(dx, dy), None).is_none())
    }
}

pub(super) fn validate(
    before: &Document,
    after: &Document,
    symbols: &[PartSymbol],
) -> Result<(), String> {
    let old = Layout::project(before, symbols);
    let next = Layout::project(after, symbols);
    for (&id, &area) in &next.occupied {
        if old.occupied.get(&id) == Some(&area) {
            continue;
        }
        if let Some(other) = next.collision(id, area, Some(&old)) {
            if after.parts().len() > before.parts().len() {
                return Err("This placement would overlap another component or group. Choose a clear position.".into());
            }
            if next.members.contains_key(&id) || next.members.contains_key(&other) {
                return Err("This move would overlap another group or a component outside the group. Choose a clear position.".into());
            }
            return Err("The moved component would overlap another component.".into());
        }
    }
    Ok(())
}
