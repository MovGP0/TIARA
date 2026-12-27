//! Standalone labels carry the original electrical anchor through the
//! clipboard. Resolve every destination before making the first document edit.
use super::{
    BTreeSet, ConnectionEnd, DetachedLabel, Document, Id, LabelStatus, Point, Sheet, VirtualLabel,
    WireKind,
};

impl DetachedLabel {
    pub(in crate::schematic_document) fn preview(&self) -> LabelStatus {
        LabelStatus {
            id: self.entry.id,
            end: self.entry.end,
            offset: self.entry.offset,
            label: self.entry.label.clone(),
            at: self.anchor.moved(self.entry.offset.x, self.entry.offset.y),
            error: None,
        }
    }
}

impl Document {
    pub(in crate::schematic_document) fn detached_labels(&self) -> Vec<DetachedLabel> {
        self.virtual_labels
            .iter()
            .filter(|v| self.is_selected(v.id) && !self.is_selected(v.end.id))
            .filter_map(|v| {
                Some(DetachedLabel {
                    anchor: v.end.point(self)?,
                    entry: v.clone(),
                })
            })
            .collect()
    }

    fn label_destination(&self, at: Point) -> Result<ConnectionEnd, String> {
        let pins = self
            .parts
            .iter()
            .filter(|part| !part.hidden)
            .flat_map(|part| {
                (1..=part.pins.len())
                    .filter(move |&index| ConnectionEnd::pin_point(part, index) == Some(at))
                    .map(move |index| ConnectionEnd {
                        id: part.id,
                        pin: Some(index),
                    })
            });
        let wires = self
            .wires
            .iter()
            .filter(|wire| {
                wire.kind == WireKind::Wire && crate::netlist::on_segment(at, wire.from, wire.to)
            })
            .map(|wire| ConnectionEnd {
                id: wire.id,
                pin: None,
            });
        let mut matches = pins.chain(wires);
        let end = matches
            .next()
            .ok_or("Paste the label on a pin or scalar wire.")?;
        if matches.next().is_some() {
            return Err("Several terminals meet here. Paste on an unambiguous pin or wire.".into());
        }
        Ok(end)
    }
}

impl Sheet {
    pub(in crate::schematic_document) fn reattach_labels(
        &self,
        labels: &[DetachedLabel],
        delta: Point,
    ) -> Result<Vec<VirtualLabel>, String> {
        let mut seen = BTreeSet::new();
        labels
            .iter()
            .map(|label| {
                let at = label.anchor.moved(delta.x, delta.y);
                let end = self.document.label_destination(at)?;
                let text = &label.entry.label;
                self.check_label(end, text, Id::none())?;
                if !seen.insert((end, text)) {
                    return Err("Pasting would duplicate a label on the same terminal.".into());
                }
                // A wire can be hit anywhere along its length. Its stored anchor
                // remains the start, preserving the text's position under the cursor.
                let origin = end.point(&self.document).ok_or("Missing terminal.")?;
                let shift = |start: i32, offset: i32, anchor: i32| {
                    start
                        .checked_add(offset)
                        .and_then(|n| n.checked_sub(anchor))
                        .ok_or("Label exceeds the sheet coordinate range.")
                };
                let offset = Point::new(
                    shift(at.x, label.entry.offset.x, origin.x)?,
                    shift(at.y, label.entry.offset.y, origin.y)?,
                );
                Ok(VirtualLabel {
                    id: Id::none(),
                    end,
                    offset,
                    label: text.clone(),
                })
            })
            .collect()
    }
}
