//! The preview and committed edit use the same grid geometry. No PCB layers,
//! copper clearances or external routing jobs are involved.
use super::{Edit, Id, Part, PartSymbol, Rotation, Sheet, WireKind, symbols::Bounds};
use std::collections::BTreeMap;
use tiara_circuit::{draft_symbols, wire_routing::Body};

pub(super) type Bodies = BTreeMap<Id, Body>;

#[cfg(feature = "desktop")]
impl Edit {
    pub(crate) const fn routes_wires(&self) -> bool {
        matches!(
            self,
            Self::Wire { .. }
                | Self::Bus { .. }
                | Self::Drag { .. }
                | Self::Move { .. }
                | Self::ComponentPlacement(_)
        )
    }
}

fn local_bounds(part: &Part, supplied: Option<Bounds>) -> Bounds {
    let mut bounds = supplied
        .or_else(|| {
            let b = draft_symbols::for_part(part)?.bounds;
            Some(Bounds {
                left: f64::from(b.left) / 12.0,
                right: f64::from(b.right) / 12.0,
                top: f64::from(b.top) / 12.0,
                bottom: f64::from(b.bottom) / 12.0,
            })
        })
        .unwrap_or(Bounds {
            left: -3.5,
            right: 3.5,
            top: -3.5,
            bottom: 3.5,
        });
    for pin in &part.pins {
        bounds.left = bounds.left.min(f64::from(pin.offset.x));
        bounds.right = bounds.right.max(f64::from(pin.offset.x));
        bounds.top = bounds.top.min(f64::from(pin.offset.y));
        bounds.bottom = bounds.bottom.max(f64::from(pin.offset.y));
    }
    bounds
}

pub(super) fn oriented(part: &Part, supplied: Option<Bounds>) -> Bounds {
    let mut oriented = local_bounds(part, supplied);
    if part.mirrored {
        (oriented.left, oriented.right) = (-oriented.right, -oriented.left);
    }
    let Bounds {
        left,
        top,
        right,
        bottom,
    } = oriented;
    let (left, right, top, bottom) = match part.rotation {
        Rotation::None => (left, right, top, bottom),
        Rotation::Quarter => (-bottom, -top, left, right),
        Rotation::Half => (-right, -left, -bottom, -top),
        Rotation::ThreeQuarters => (top, bottom, -right, -left),
    };
    Bounds {
        left,
        top,
        right,
        bottom,
    }
}

// A grid line intersects the drawing only if it lies inside the measured extent.
#[allow(clippy::cast_possible_truncation)]
const fn body(part: &Part, bounds: Bounds) -> Body {
    let Bounds {
        left,
        top,
        right,
        bottom,
    } = bounds;
    Body {
        left: part.at.x.saturating_add(left.ceil() as i32),
        right: part.at.x.saturating_add(right.floor() as i32),
        top: part.at.y.saturating_add(top.ceil() as i32),
        bottom: part.at.y.saturating_add(bottom.floor() as i32),
    }
}

fn obstacles(sheet: &Sheet, symbols: &[PartSymbol]) -> Bodies {
    let mapped: BTreeMap<_, _> = symbols.iter().map(|s| (s.id, s.bounds)).collect();
    sheet
        .document()
        .parts()
        .iter()
        .filter(|part| !part.hidden)
        .map(|part| {
            let local = oriented(part, mapped.get(&part.id.number()).copied());
            (part.id, body(part, local))
        })
        .collect()
}

pub(super) fn place(
    sheet: &mut Sheet,
    change: super::ComponentPlacement,
    symbols: Option<&[PartSymbol]>,
) -> Result<(), String> {
    if let Some(data) = symbols {
        let part = super::selected_unlocked_component(sheet.document(), change.id)?;
        if part.rotation != change.from_rotation {
            return Err("The component orientation changed. Refresh its properties.".into());
        }
        if part.rotation == change.rotation {
            return super::drag_part_or_shape(
                sheet,
                change.id,
                change.from,
                change.at,
                &[change.id],
                Some(&obstacles(sheet, data)),
            );
        }
        if sheet.document().move_touches_group() {
            return Err("Ungroup this component before rotating it independently.".into());
        }
    }
    change.apply(sheet)
}

pub(super) fn apply(
    sheet: &mut Sheet,
    edit: &Edit,
    symbols: Option<&[PartSymbol]>,
) -> Result<(), String> {
    let bounds = symbols.map(|data| obstacles(sheet, data));
    match edit {
        Edit::Wire { from, to } | Edit::Bus { from, to } => {
            let kind = if matches!(edit, Edit::Bus { .. }) {
                WireKind::Bus
            } else {
                WireKind::Wire
            };
            if let Some(bounds) = bounds {
                let layout = std::cell::OnceCell::new();
                sheet.draw_clear_wire(*from, *to, kind, &bounds, |before, id, dx, dy| {
                    layout
                        .get_or_init(|| {
                            super::movement::Layout::project(before, symbols.unwrap_or_default())
                        })
                        .permits_nudge(id.number(), dx, dy)
                })?;
            } else {
                sheet.draw_wire(*from, *to, kind);
            }
            Ok(())
        }
        Edit::Drag {
            id,
            from,
            to,
            selected,
        } => super::drag_part_or_shape(sheet, *id, *from, *to, selected, bounds.as_ref()),
        Edit::Move { dx, dy } => super::move_selection(sheet, *dx, *dy, bounds.as_ref()),
        _ => Err("Choose a wire or component move to preview.".into()),
    }
}

#[cfg(feature = "desktop")]
#[derive(serde::Serialize)]
pub struct RoutePreview {
    wires: Vec<super::Wire>,
    moved: Vec<Position>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    groups: Vec<tiara_circuit::schematic_document::GroupView>,
}

#[cfg(feature = "desktop")]
#[derive(serde::Serialize)]
struct Position {
    id: u32,
    at: super::Point,
}

#[cfg(feature = "desktop")]
impl super::Editor {
    pub(super) fn route_preview(
        &self,
        edit: &Edit,
        automatic: bool,
    ) -> Result<RoutePreview, String> {
        if !edit.routes_wires() {
            return Err("Only wiring and movement can be previewed.".into());
        }
        let source = self.sheet.document();
        let mut candidate = Sheet::holding(source.clone());
        let route = automatic || super::groups::needs_routing(source, edit);
        apply(
            &mut candidate,
            edit,
            route.then_some(self.projected_symbols.as_slice()),
        )?;
        super::groups::Policy::for_edit(edit).check(&mut candidate, source)?;
        let document = candidate.document();
        if edit.changes_placement() {
            super::movement::validate(source, document, &self.projected_symbols)?;
        }
        let start = if matches!(edit, Edit::Wire { .. } | Edit::Bus { .. }) {
            source.wires().len()
        } else {
            0
        };
        let moved = document
            .parts()
            .iter()
            .zip(source.parts())
            .filter(|(p, old)| p.at != old.at)
            .map(|(p, _)| Position {
                id: p.id.number(),
                at: p.at,
            })
            .collect();
        Ok(RoutePreview {
            wires: document.wires()[start..].to_vec(),
            moved,
            groups: document.group_views(),
        })
    }
}
