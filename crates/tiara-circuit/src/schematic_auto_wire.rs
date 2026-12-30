//! Automatic drawing is a local edit. Prefer a detour to moving anything.
//! A final escape for a boxed-in pin can shift one electrically isolated
//! component a grid square or two. Never cascade shifts across the sheet.
use super::{BTreeMap, Document, Id, Point, Sheet, Wire, WireKind};
use crate::{
    netlist,
    wire_routing::{Body, clear_path},
};

type Path = Vec<(Point, Point)>;

fn shift(b: Body, dx: i32, dy: i32) -> Option<Body> {
    Some(Body {
        left: b.left.checked_add(dx)?,
        right: b.right.checked_add(dx)?,
        top: b.top.checked_add(dy)?,
        bottom: b.bottom.checked_add(dy)?,
    })
}

struct Drawing<'a> {
    doc: &'a Document,
    bounds: &'a BTreeMap<Id, Body>,
    from: Point,
    to: Point,
    kind: WireKind,
}

impl Drawing<'_> {
    fn path(&self, moved: Option<(Id, Body)>) -> Result<Path, String> {
        let mut bodies = Vec::with_capacity(self.bounds.len());
        for part in self.doc.parts().iter().filter(|p| !p.hidden) {
            let Some(&original) = self.bounds.get(&part.id) else {
                return Err("Missing component bounds for Auto Wire.".into());
            };
            let b = moved
                .filter(|(id, _)| *id == part.id)
                .map_or(original, |(_, b)| b);
            for end in [self.from, self.to] {
                if b.contains(end) && (b != original || !part.joins().contains(&end)) {
                    return Err("Choose a pin or an empty grid point outside the component.".into());
                }
            }
            bodies.push(b);
        }
        clear_path(self.from, self.to, self.kind, &bodies, self.doc.wires())
    }

    fn nudge(
        &self,
        permitted: impl Fn(&Document, Id, i32, i32) -> bool,
    ) -> Option<(usize, Point, Path)> {
        if self.kind != WireKind::Wire || self.bounds.len() > 1024 || self.doc.wires.len() > 4096 {
            return None;
        }
        let is_pin = |p| {
            self.doc
                .parts
                .iter()
                .any(|part| !part.hidden && part.joins().contains(&p))
        };
        if !is_pin(self.from) || !is_pin(self.to) {
            return None;
        }
        let nets = netlist::nets(self.doc);
        let mut candidates = Vec::new();
        for (index, part) in self.doc.parts.iter().enumerate() {
            if part.locked || part.hidden || part.pins.is_empty() {
                continue;
            }
            let b = *self.bounds.get(&part.id)?;
            let near = |p: Point| {
                p.x >= b.left.saturating_sub(2)
                    && p.x <= b.right.saturating_add(2)
                    && p.y >= b.top.saturating_sub(2)
                    && p.y <= b.bottom.saturating_add(2)
            };
            if !(near(self.from) || near(self.to))
                || self
                    .doc
                    .groups()
                    .iter()
                    .any(|group| group.members.contains(&part.id))
                || self.doc.active_group().is_some()
                || part
                    .joins()
                    .iter()
                    .any(|p| *p == self.from || *p == self.to)
                || nets.iter().any(|net| net.parts.contains(&part.id))
                || self.doc.virtual_labels.iter().any(|l| l.end.id == part.id)
                || self.doc.wires.iter().any(|w| b.intersects(w.from, w.to))
            {
                continue;
            }
            candidates.push((index, part, b));
            if candidates.len() == 4 {
                break;
            }
        }
        for step in [1, 2] {
            for &(index, part, old) in &candidates {
                for (dx, dy) in [(0, -step), (0, step), (-step, 0), (step, 0)] {
                    let Some(b) = shift(old, dx, dy) else {
                        continue;
                    };
                    if self
                        .bounds
                        .iter()
                        .any(|(&id, &other)| id != part.id && b.overlaps(other))
                        || self.doc.wires.iter().any(|w| b.intersects(w.from, w.to))
                        || !permitted(self.doc, part.id, dx, dy)
                    {
                        continue;
                    }
                    if let Ok(path) = self.path(Some((part.id, b))) {
                        return Some((index, part.at.moved(dx, dy), path));
                    }
                }
            }
        }
        None
    }
}

impl Sheet {
    /// Draw on the schematic grid with absolute bounds for all visible parts.
    /// # Errors
    /// Leaves the document untouched if no simple, clear path can be found.
    pub fn draw_clear_wire(
        &mut self,
        from: Point,
        to: Point,
        kind: WireKind,
        bounds: &BTreeMap<Id, Body>,
        permitted: impl Fn(&Document, Id, i32, i32) -> bool,
    ) -> Result<(), String> {
        if from == to {
            return Ok(());
        }
        let drawing = Drawing {
            doc: &self.document,
            bounds,
            from,
            to,
            kind,
        };
        match drawing.path(None) {
            Ok(path) => {
                // Retain the editor's one-undo-per-leg convention for normal wires.
                for (a, b) in path {
                    self.draw_wire(a, b, kind);
                }
            }
            Err(why) => {
                let (index, at, path) = drawing.nudge(permitted).ok_or(why)?;
                self.remember();
                self.document.parts[index].at = at;
                for (from, to) in path {
                    let id = self.document.take_id();
                    self.document.wires.push(Wire {
                        id,
                        from,
                        to,
                        kind,
                        identifier: None,
                    });
                }
            }
        }
        Ok(())
    }
}
